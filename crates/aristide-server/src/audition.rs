//! Offline listening library. Each take gets its own engine and shares only
//! immutable recordings. Nothing here opens an audio device or adopts a set.
use crate::{config, configure_engine, console::Console, load};
use anyhow::{Context, Result, ensure};
use aristide_engine::{Command, Engine, EngineHandle};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(test)]
mod repertoire;
mod room;

#[derive(Default, Debug, Copy, Clone, PartialEq)]
pub(super) enum Study {
    #[default]
    Original,
    Action,
    Wind,
    Still,
    Voicing,
    Expression,
    Room,
    Pitch,
}

const RATE: usize = 48000;
const END_MS: usize = 19000;

// A written passage in MIDI key numbers. No frequency conversion here.
fn score(root: u16) -> Vec<(usize, bool, u16)> {
    let mut events = Vec::new();
    let mut note = |at: usize, duration: usize, key: u16| {
        events.push((at, true, root + key));
        events.push((at + duration, false, root + key));
    };
    // Exposed pipe, repeated releases, then a connected phrase.
    note(100, 1550, 12);
    for (at, hold) in [(2150, 100), (2390, 190), (2630, 340)] {
        note(at, hold, 12);
    }
    for (i, key) in [7, 12, 14, 15, 19, 17, 15, 14, 12].into_iter().enumerate() {
        note(3300 + i * 300, if i == 8 { 600 } else { 324 }, key);
    }
    // Moving inner parts, then let the room empty.
    for (at, hold, chord) in [
        (6700, 1100, [0, 7, 15, 19]),
        (7850, 1100, [5, 8, 12, 17]),
        (9000, 1100, [7, 11, 14, 17]),
        (10150, 2250, [0, 7, 12, 16]),
    ] {
        for key in chord {
            note(at, hold, key);
        }
    }
    events.sort_unstable(); // key-up before key-down at a shared boundary
    events
}

fn render(
    console: &mut Console,
    engine: &mut Engine,
    handle: &mut EngineHandle,
    manual: usize,
    root: u16,
    study: Study,
) -> Result<Vec<f32>> {
    let mut events = score(root);
    if study == Study::Action {
        // A common pallet moves the ranks on one key together. Make its
        // travel repeatable per key, with a smaller independent spread
        // for individual pipes than the normal random release stagger.
        engine.set_release_stagger(0.001);
        for (ms, on, key) in &mut events {
            let travel = (*key as usize * 13 + manual * 17) % 7;
            *ms += if *on { 2 + travel } else { 3 + travel / 2 };
        }
        events.sort_unstable();
    }
    render_events(
        console,
        engine,
        handle,
        events
            .into_iter()
            .map(|(ms, on, key)| (ms, manual, key, on)),
        END_MS,
        study,
    )
}

fn render_events(
    console: &mut Console,
    engine: &mut Engine,
    handle: &mut EngineHandle,
    events: impl IntoIterator<Item = (usize, usize, u16, bool)>,
    duration_ms: usize,
    study: Study,
) -> Result<Vec<f32>> {
    let channels = if study == Study::Room {
        for bus in 0..(room::CHANNELS / 2) as u8 {
            ensure!(
                handle.send(Command::SetBusOutput {
                    bus,
                    left: bus * 2,
                    right: bus * 2 + 1,
                    gain: 1.
                }),
                "room routing overflow"
            );
        }
        room::CHANNELS
    } else {
        2
    };
    let mut samples = vec![0.; channels * RATE * duration_ms / 1000];
    let origin = Instant::now();
    let mut frame = 0;
    let mut send = |cmd| {
        ensure!(handle.send(cmd), "audition command queue full");
        Ok::<_, anyhow::Error>(())
    };
    send(Command::SetSampleEndFade { enabled: console.sample_end_fade })?;
    for (ms, manual, key, on) in events {
        let next = ms * RATE / 1000;
        for chunk in samples[channels * frame..channels * next].chunks_mut(channels * 256) {
            engine.process(chunk, channels);
        }
        frame = next;
        console.set_score_time(origin + Duration::from_millis(ms as u64));
        if study == Study::Expression && on {
            // Pedal targets line up with the first note of each phrase.
            // Moving an open box to the same target is idempotent on chords.
            let target = match ms {
                100 | 6700 => Some(20),
                2150 | 7850 => Some(65),
                3300 | 9000 => Some(127),
                10150 => Some(32),
                _ => None,
            };
            if let Some(value) = target {
                for (enclosure, position) in console.expression_manual(manual, value) {
                    send(Command::SetEnclosurePosition {
                        enclosure,
                        position,
                    })?;
                }
            }
        }
        let (stops, starts, later) = if on {
            let (starts, stops) = console.note_on_manual(manual, key, 100);
            (stops, starts, Vec::new())
        } else {
            console.note_off_manual(manual, key)
        };
        for handle in stops {
            send(Command::StopVoice { handle })?;
        }
        for mut start in starts {
            if study == Study::Room {
                // Alternating sides by key, rear and front by wind group.
                start.spec.bus = (key % 2) as u8 + 2 * (start.spec.group % 2);
            }
            if study == Study::Voicing {
                // One consistent three-decibel cut on each pipe's own shelf.
                start.spec.voicing_tilt *= 10.0f32.powf(-3.0 / 20.0);
            }
            send(start.command())?;
        }
        for (handle, frames) in later {
            send(Command::StopVoiceIn { handle, frames })?;
        }
    }
    for chunk in samples[channels * frame..].chunks_mut(channels * 256) {
        engine.process(chunk, channels);
    }
    if study == Study::Room {
        samples = room::mix(&samples)?;
    }
    // Avoid a hard cut on organs with unusually long recorded decay.
    for (i, stereo) in samples.rchunks_exact_mut(2).take(RATE / 4).enumerate() {
        for v in stereo {
            *v *= i as f32 / (RATE / 4) as f32;
        }
    }
    Ok(samples)
}

fn level(samples: &[f32]) -> Result<Option<f32>> {
    ensure!(samples.iter().all(|v| v.is_finite()), "non-finite render");
    let peak = samples.iter().fold(0f32, |p, v| p.max(v.abs()));
    if peak < 1e-6 {
        return Ok(None);
    }
    let rms = (samples.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() / samples.len() as f64)
        .sqrt() as f32;
    Ok(Some((10f32.powf(-24. / 20.) / rms).min(0.8 / peak)))
}

fn wav(path: &Path, samples: &[f32], gain: f32) -> Result<()> {
    let mut w = BufWriter::new(File::create_new(path)?);
    let bytes = (samples.len() * 3) as u32;
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + bytes).to_le_bytes())?;
    w.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
    w.write_all(&(RATE as u32).to_le_bytes())?;
    w.write_all(&(RATE as u32 * 6).to_le_bytes())?;
    w.write_all(b"\x06\0\x18\0data")?;
    w.write_all(&bytes.to_le_bytes())?;
    for &x in samples {
        let pcm = (x * gain * 8388607.).round() as i32;
        w.write_all(&pcm.to_le_bytes()[..3])?;
    }
    w.flush()?;
    Ok(())
}

fn label(s: &str) -> String {
    let mut text = String::new();
    for c in s.chars().map(|c| {
        if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
            ' '
        } else {
            c
        }
    }) {
        if text.len() + c.len_utf8() > 70 {
            break;
        }
        text.push(c);
    }
    text.trim().to_owned()
}

pub(super) fn export(
    dir: &Path,
    paths: &[PathBuf],
    filters: &[String],
    study: Study,
) -> Result<()> {
    ensure!(!paths.is_empty(), "--audition needs an organ path");
    fs::create_dir(dir).with_context(|| format!("choose a new folder at {}", dir.display()))?;
    let mut playlist = File::create_new(dir.join("Listen.m3u8"))?;
    let mut notes = File::create_new(dir.join("Tracks.txt"))?;
    writeln!(notes, "Study — {study:?}")?;
    let prefs = config::SamplePrefs {
        streaming: config::Streaming::Off,
        cache: false,
        ..Default::default()
    };
    let mut track = 0;
    for path in paths {
        let mut set = load::prepare_over(
            std::slice::from_ref(path),
            &[],
            RATE as f32,
            &prefs,
            None,
            &|_| {},
        )?;
        let bank = Arc::new(set.samples.take().context("missing sample bank")?.0);
        let console = &mut set.console;
        writeln!(notes, "{} — {}", console.organ_name(), path.display())?;
        for warning in &set.warnings {
            writeln!(notes, "Warning — {warning}")?;
        }
        let before = track;
        for (manual, name) in console
            .manual_states()
            .into_iter()
            .map(|(i, n, ..)| (i, n.to_owned()))
            .collect::<Vec<_>>()
        {
            let stops: Vec<_> = console
                .stop_states()
                .into_iter()
                .filter(|&(id, n, _, m, _)| {
                    m == manual
                        && (console.stop_has_pipes(id) || console.stop_has_rule(id))
                        && (filters.is_empty()
                            || filters.iter().any(|f| n.to_lowercase().contains(f)))
                })
                .map(|(id, n, _, _, _)| (id, n.to_owned()))
                .collect();
            if stops.is_empty() {
                continue;
            }
            let (lo, hi) = console.compass(manual).context("missing manual compass")?;
            let root = if console.manual_pedal(manual) { 36 } else { 48 };
            let default_root = root.max(lo.max(0)).min((hi - 19).max(lo.max(0))) as u16;
            let mut takes: Vec<_> = stops.iter().map(std::slice::from_ref).collect();
            if stops.len() > 1 {
                takes.push(&stops);
            }
            for take in takes {
                console.reset_take();
                for (id, _) in take {
                    console.set_drawn(*id, true);
                }
                // Sparse and treble-only stops may have a wider declared
                // compass than the keys with playable samples. Probe the
                // console, never the device, before choosing a solo range.
                let mut root = default_root;
                if take.len() == 1 {
                    let mut keys = Vec::new();
                    for key in lo.max(0) as u16..=hi.max(0) as u16 {
                        if !console.note_on_manual(manual, key, 100).0.is_empty() {
                            keys.push(key);
                        }
                        console.note_off_manual(manual, key);
                    }
                    if let (Some(&first), Some(&last)) = (keys.first(), keys.last()) {
                        root = root.clamp(first, last.saturating_sub(19).max(first));
                    }
                    console.reset_take();
                    console.set_drawn(take[0].0, true);
                }
                let (mut engine, mut handle) = Engine::new(RATE as f32, bank.clone());
                if study == Study::Pitch {
                    engine.use_fine_resampling();
                }
                let wind = if study == Study::Still {
                    let mut w = set.wind.unwrap_or_default();
                    w.sag_depth = 0.;
                    w.flow_noise = 0.;
                    Some(w)
                } else if study == Study::Wind {
                    // Less damping and a smaller wind supply for the same
                    // demand. Keep the source pitch and voicing exponents.
                    let mut w = set.wind.unwrap_or_default();
                    // This explicit study needs a moving wind supply even
                    // when the instrument normally plays with steady wind.
                    if w.sag_depth == 0.0 {
                        w.sag_depth = aristide_engine::wind::WindParams::default().sag_depth;
                    }
                    w.reference_demand *= 0.6;
                    w.damping = 0.4;
                    w.attack_ms = 70.;
                    w.flow_noise = 0.04;
                    Some(w)
                } else {
                    set.wind
                };
                configure_engine(
                    &mut handle,
                    if study == Study::Room {
                        &[]
                    } else {
                        &set.buses
                    },
                    wind,
                    &set.enclosures,
                    set.expression_cc,
                    set.tremulants.clone(),
                );
                if study != Study::Room
                    && let Some((ir, wet)) = &set.reverb
                {
                    engine.set_reverb(Some(ir.clone()), *wet);
                }
                let audio = render(console, &mut engine, &mut handle, manual, root, study)?;
                let registration = take
                    .iter()
                    .map(|(_, n)| n.as_str())
                    .collect::<Vec<_>>()
                    .join(" + ");
                let Some(gain) = level(&audio)? else {
                    writeln!(notes, "Silent — {name} / {registration}")?;
                    continue;
                };
                track += 1;
                let title = if take.len() == 1 {
                    &registration
                } else {
                    "Ensemble"
                };
                let file = format!(
                    "{track:03} - {} - {} - {}.wav",
                    label(console.organ_name()),
                    label(&name),
                    label(title)
                );
                wav(&dir.join(&file), &audio, gain)?;
                writeln!(playlist, "{file}")?;
                writeln!(
                    notes,
                    "{file} | base key {root} | gain {:+.2} dB | {registration}",
                    20. * gain.log10()
                )?;
                println!("{file}");
            }
        }
        ensure!(
            track > before,
            "no audible matching stops on {}",
            path.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passage_releases_every_key_and_leaves_decay_time() {
        let mut held = std::collections::HashSet::new();
        for (ms, on, key) in score(48) {
            assert!(ms <= END_MS - 3500);
            if on {
                assert!(held.insert(key));
            } else {
                assert!(held.remove(&key));
            }
        }
        assert!(held.is_empty());
        assert!(level(&[0.; 10]).unwrap().is_none());
        assert!(level(&[f32::NAN]).is_err());
        let mut impulse = vec![0.; 10000];
        impulse[0] = 1.;
        assert_eq!(level(&impulse).unwrap(), Some(0.8));
    }
}
