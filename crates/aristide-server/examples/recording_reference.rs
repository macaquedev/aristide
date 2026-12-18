//! Native-rate single-voice probe for tools/ab/lab/recording_reference.py.
//! Emits a JSON header followed by five equal-length stereo f32le tracks.
use anyhow::{Context, Result, ensure};
use aristide_engine::bank::{Sample, SampleBank};
use aristide_engine::enclosure::{ENCLOSURE_NONE, MAX_VOICE_ENCLOSURES};
use aristide_engine::{Command, Engine};
use aristide_formats::wav;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::Arc;

fn render(sample: Sample, cue: usize) -> Result<Vec<f32>> {
    let rate = sample.sample_rate_hz();
    let mut audio = vec![0.; sample.frames() as usize * 2];
    let mut bank = SampleBank::default();
    bank.push(sample);
    let (mut engine, mut handle) = Engine::new(rate, Arc::new(bank));
    engine.set_release_stagger(0.);
    // Fixed headroom for the limiter. Undo only this known scale.
    ensure!(handle.send(Command::SetMasterGain { linear: 0.25 }));
    ensure!(handle.send(Command::StartVoice {
        handle: 1,
        sample: 0,
        rate: 1.,
        gain: 1.,
        group: 0,
        wind_weight: 0.,
        brightness: 0.,
        voicing_tilt: 1.,
        enclosures: [ENCLOSURE_NONE; MAX_VOICE_ENCLOSURES],
        bus: 0,
        delay_frames: 0,
        end_frames: 0,
        nominal_hz: 0.,
    }));
    let (held, released) = audio.split_at_mut(cue * 2);
    engine.process(held, 2);
    ensure!(handle.send(Command::StopVoice { handle: 1 }));
    engine.process(released, 2);
    for v in &mut audio {
        *v *= 4.;
    }
    Ok(audio)
}

fn main() -> Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .context("expected one WAV path")?;
    let file = wav::read(Path::new(&path))?;
    let info = file.info;
    ensure!(info.channels == 2, "expected stereo");
    let cue = *info.cue_points.iter().max().context("no release marker")?;
    let lp = info.loops.first().context("no sustain loop")?;
    let end = lp.end + 1;
    let rate = info.sample_rate;
    ensure!(
        lp.start < end && lp.start < cue && cue + u64::from(rate) / 2 <= info.frames,
        "need a loop starting before key-up and at least half a second of decay"
    );
    // WAV pitch metadata seeds period estimation only. Never retune the pipe.
    let note = info.midi_unity_note.context("missing WAV pitch")? as f64
        + info.pitch_fraction.unwrap_or_default() as f64 / 4294967296.;
    let hz = aristide_model::units::equal_ladder_hz(note);
    let mut out = BufWriter::new(std::io::stdout().lock());
    writeln!(
        out,
        "{}",
        serde_json::json!({"rate":rate, "frames":info.frames,
        "cue":cue, "loop_end":end})
    )?;
    let mut write_track = |track: &[f32]| -> Result<()> {
        for value in track {
            out.write_all(&value.to_le_bytes())?;
        }
        Ok(())
    };
    write_track(&file.samples)?;
    // No loop plays straight through StopVoice. Extending the first loop to
    // EOF enables the real join without wrapping before/during the crossfade.
    // Finally restore the recorded loop and repeat at the same wall time.
    for region in [None, Some((lp.start, info.frames)), Some((lp.start, end))] {
        let mut sample = Sample::new(file.samples.clone(), 2, rate as f32, region, cue)
            .map_err(anyhow::Error::msg)?;
        if region.is_some() {
            sample.align_release(hz as f32);
            ensure!(
                sample.measured_period().is_some(),
                "period measurement failed"
            );
        }
        write_track(&render(sample, cue as usize)?)?;
    }
    // Control for the EOF safeguard. A second of zeros after the file
    // changes what the engine sees at EOF, keeping the original waveform,
    // loop analysis and release timestamp intact. Discard the padding.
    let mut padded = file.samples;
    padded.resize(padded.len() + rate as usize * 2, 0.);
    let mut sample = Sample::new(padded, 2, rate as f32, Some((lp.start, end)), cue)
        .map_err(anyhow::Error::msg)?;
    sample.align_release(hz as f32);
    write_track(&render(sample, cue as usize)?[..info.frames as usize * 2])?;
    out.flush()?;
    Ok(())
}
