//! Offline control for the two Widor registrations. Use the real console
//! and reader, but sum the source recordings without the live voice DSP.
use super::*;
use crate::bank::VoiceSpec;
use aristide_engine::{bank::SampleBank, resample::SincTables};
use std::collections::HashMap;

pub(super) fn render(
    console: &mut Console,
    bank: &SampleBank,
    events: Vec<(usize, usize, u16, bool)>,
    duration: usize,
) -> Result<Vec<f32>> {
    let reader = SincTables::new();
    let mut output = vec![0.; duration * RATE / 1000 * 2];
    let mut held = HashMap::new();
    let origin = Instant::now();
    for (ms, m, k, on) in events {
        console.set_score_time(origin + Duration::from_millis(ms as u64));
        let (stops, starts, later) = if on {
            let (starts, stops) = console.note_on_manual(m, k, 100);
            (stops, starts, Vec::new())
        } else {
            console.note_off_manual(m, k)
        };
        ensure!(later.is_empty(), "deferred releases outside this fixture");
        for id in stops {
            // On re-press the console can repeat a stop for a pending
            // pallet. Direct playback has already released that handle.
            if let Some((start, spec)) = held.remove(&id) {
                mix(&reader, bank, spec, start, ms, &mut output)?;
            }
        }
        for voice in starts {
            ensure!(
                held.insert(voice.handle, (ms, voice.spec)).is_none(),
                "duplicate handle"
            );
        }
    }
    ensure!(held.is_empty(), "unreleased voices");
    Ok(output)
}

fn mix(
    reader: &SincTables,
    bank: &SampleBank,
    spec: VoiceSpec,
    start: usize,
    end: usize,
    output: &mut [f32],
) -> Result<()> {
    ensure!(
        spec.end_frames == 0 && spec.rate > 0.,
        "unexpected timed or invalid voice"
    );
    let first = start * RATE / 1000 + spec.delay_frames as usize;
    let off = end * RATE / 1000;
    if first >= off {
        return Ok(());
    }
    let age = ((off - first) * 1000 / RATE) as u32;
    let source = bank.get(spec.sample).context("missing attack")?;
    let (lo, hi) = source.sustain_loop().context("expected a sustained pipe")?;
    let choice = source
        .release_options()
        .iter()
        .find(|r| r.wave_trem != Some(true) && r.max_hold_ms.is_none_or(|max| age <= max));
    let (tail, offset, fade_ms) = if let Some(r) = choice {
        (
            bank.get(r.sample).context("missing external release")?,
            0,
            r.crossfade_ms,
        )
    } else {
        (
            source,
            source.release_start().context("missing embedded release")?,
            source.release_crossfade_ms(),
        )
    };
    // No phase search or pitch-dependent shaping. Start at the authored
    // marker and crossfade for 10 ms only when no duration was supplied.
    let fade = usize::from(if fade_ms == 0 { 10 } else { fade_ms }) * RATE / 1000;
    let speed = f64::from(spec.rate);
    let tail_speed = speed * f64::from(tail.sample_rate_hz()) / f64::from(source.sample_rate_hz());
    let attack_kernel = reader.select(speed);
    let tail_kernel = reader.select(tail_speed);
    let mut pos = source.attack_start() as f64;
    for (frame, out) in output.chunks_exact_mut(2).enumerate().skip(first) {
        let mut pair = (0., 0.);
        if frame < off + fade {
            pair = reader.read(attack_kernel, source, pos, Some((lo, hi)));
            pos += speed;
            if pos >= hi as f64 {
                pos -= (hi - lo) as f64;
            }
        }
        if frame >= off {
            let elapsed = frame - off;
            let cursor = offset as f64 + elapsed as f64 * tail_speed;
            if cursor >= tail.frames() as f64 {
                break;
            }
            let release = reader.read(tail_kernel, tail, cursor, None);
            let x = (elapsed as f32 / fade as f32).min(1.);
            let weight = x * x * (3. - 2. * x);
            pair.0 += (release.0 - pair.0) * weight;
            pair.1 += (release.1 - pair.1) * weight;
        }
        out[0] += pair.0 * spec.gain;
        out[1] += pair.1 * spec.gain;
    }
    Ok(())
}
