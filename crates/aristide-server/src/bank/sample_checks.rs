//! Offline GrandOrgue sample checks. No audio device or network required.
use super::*;
use anyhow::{Context, ensure};
use std::path::Path;

/// Reference: GrandOrgue 25a2934, GOSoundProviderWave.cpp:50-135,151-175,
/// 297-310,448-462 and GOWave::LoadCueChunk. Check source coordinates before
/// pitch, streaming or quantisation. Keep one recording per worker in memory.
#[test]
#[ignore = "set ARISTIDE_AUDIT_ODF to a list of local .organ paths"]
fn audit_grandorgue_samples() -> Result<()> {
    let paths = std::env::var_os("ARISTIDE_AUDIT_ODF").context("missing ARISTIDE_AUDIT_ODF")?;
    let mut failures = 0;
    for path in std::env::split_paths(&paths) {
        let organ = aristide_formats::grandorgue::load(&path)?.organ;
        check_shared_windows(&organ)?;
        let jobs = collect_decode_jobs(&organ);
        ensure!(!jobs.is_empty(), "no recordings in {}", path.display());
        let attacks = jobs
            .iter()
            .filter(|j| matches!(j, Job::Attack { .. }))
            .count();
        let tails = jobs.len() - attacks;
        let mut marked = 0;
        let before = failures;
        // Bound memory even on machines with many cores.
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        std::thread::scope(|scope| {
            let threads: Vec<_> = jobs
                .chunks(jobs.len().div_ceil(workers))
                .map(|chunk| {
                    let base = &organ.base_path;
                    scope.spawn(move || {
                        let mut counts = (0, 0);
                        for job in chunk {
                            let file = base.join(job.path());
                            let result = match job {
                                Job::Attack { attack, .. } => check_attack(&file, attack),
                                Job::Release { release, .. } => check_release(&file, release)
                                    .map(|used| counts.0 += usize::from(used)),
                            };
                            if let Err(err) = result {
                                counts.1 += 1;
                                eprintln!("{}: {err:#}", file.display());
                            }
                        }
                        counts
                    })
                })
                .collect();
            for worker in threads {
                let (markers, errors) = worker.join().unwrap();
                marked += markers;
                failures += errors;
            }
        });
        println!(
            "{}: {attacks} attacks, {tails} separate releases ({marked} marked lead-ins), {} failures",
            path.display(),
            failures - before
        );
    }
    ensure!(failures == 0, "{failures} sample checks failed");
    Ok(())
}

// The bank shares a decode by path within each role. A later reference
// must not silently disappear from this audit if it asks for a different
// window. Attack and release may legitimately share the same file.
fn check_shared_windows(organ: &Organ) -> Result<()> {
    let mut attacks = HashMap::new();
    let mut releases = HashMap::new();
    for pipe in organ.ranks.iter().flat_map(|rank| &rank.pipes) {
        let Some((sources, tails)) = pipe.samples() else {
            continue;
        };
        for a in sources {
            let window = (
                a.attack_start_frame,
                &a.loops,
                a.cue_point_frame,
                a.release_end_frame,
            );
            if let Some(previous) = attacks.insert(&a.path, window) {
                ensure!(
                    previous == window,
                    "conflicting attack windows for {}",
                    a.path.display()
                );
            }
        }
        for r in tails {
            let window = (r.cue_point_frame, r.release_end_frame);
            if let Some(previous) = releases.insert(&r.path, window) {
                ensure!(
                    previous == window,
                    "conflicting release windows for {}",
                    r.path.display()
                );
            }
        }
    }
    Ok(())
}

fn check_attack(path: &Path, attack: &AttackSample) -> Result<()> {
    let info = wav::read_info(path)?;
    let (sample, _) = decode(path, attack).map_err(anyhow::Error::msg)?;
    let end = attack.release_end_frame.map_or(info.frames, u64::from);
    ensure!(
        end <= info.frames && sample.frames() == end,
        "invalid attack end {end}"
    );
    ensure!(
        sample.attack_start() == u64::from(attack.attack_start_frame),
        "attack start clamped"
    );
    // Both ODF and WAV store inclusive ends. Compare all loops, independent
    // of which loop the player starts with.
    let mut expected: Vec<_> = if attack.loops.is_empty() {
        info.loops.iter().map(|l| (l.start, l.end)).collect()
    } else {
        attack.loops.iter().map(|l| (l.start, l.end)).collect()
    };
    let mut actual: Vec<_> = (0..sample.loop_count())
        .map(|i| {
            let (start, end) = sample.loop_at(i).unwrap();
            (start, end - 1)
        })
        .collect();
    expected.sort_unstable();
    // Repeated identical loop coordinates describe the same boundaries.
    expected.dedup();
    actual.sort_unstable();
    actual.dedup();
    ensure!(
        expected == actual,
        "loop mismatch {expected:?} vs {actual:?}"
    );
    for (start, last) in expected {
        ensure!(
            sample.attack_start() <= start && start < last && last < end,
            "unreachable loop {start}..={last}"
        );
    }
    if sample.sustain_loop().is_some() {
        let cue = attack
            .cue_point_frame
            .map(u64::from)
            .or_else(|| info.cue_points.into_iter().max());
        if let Some(cue) = cue {
            ensure!(
                sample.release_start() == Some(cue),
                "embedded cue {cue} vs {:?}",
                sample.release_start()
            );
        }
    }
    if let Some(split) = sample.canonical_split() {
        ensure!(
            actual.iter().all(|&(_, last)| last < split),
            "streaming cuts into a sustain loop"
        );
    }
    Ok(())
}

fn check_release(path: &Path, release: &aristide_model::ReleaseSample) -> Result<bool> {
    let file = wav::read(path)?;
    let marker = file.info.cue_points.iter().max().copied();
    let first = release
        .cue_point_frame
        .map(u64::from)
        .or(marker)
        .unwrap_or(0);
    let end = release
        .release_end_frame
        .map_or(file.info.frames, u64::from);
    ensure!(
        first < end && end <= file.info.frames,
        "invalid release window {first}..{end}"
    );
    let sample = decode_release(path, release).map_err(anyhow::Error::msg)?;
    ensure!(
        sample.frames() == end - first,
        "expected release {first}..{end}, got {} frames",
        sample.frames()
    );
    let channels = usize::from(file.info.channels);
    for index in [first, (first + end) / 2, end - 1] {
        let frame = &file.samples[index as usize * channels..];
        ensure!(
            sample.read((index - first) as f64) == (frame[0], frame[channels - 1]),
            "release PCM differs at source frame {index}"
        );
    }
    Ok(release.cue_point_frame.is_none() && first > 0)
}

// Two equivalent instruments. The first records a loud attack, a quiet
// decay, then unrelated audio. The second contains only the decay.
// The entire engine output should match, even across a cache reload.
#[test]
fn key_up_does_not_replay_the_attack() -> Result<()> {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aristide-key-up-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let tone = |i: usize| (std::f64::consts::TAU * i as f64 / 100.).sin();
    let attack: Vec<_> = (0..4800).map(|i| (tone(i) * 4000.) as i16).collect();
    let tail: Vec<_> = (0..9600)
        .map(|i| (tone(i) * 4000. * (1. - i as f64 / 9600.)) as i16)
        .collect();
    let burst: Vec<_> = (0..4800).map(|i| (tone(i * 3) * 24000.) as i16).collect();
    write_pcm(&dir.join("pipe.wav"), &attack, None)?;
    write_pcm(&dir.join("trimmed.wav"), &tail, None)?;
    write_pcm(
        &dir.join("marked.wav"),
        &[&burst[..], &tail, &burst].concat(),
        Some(4800),
    )?;
    let render = |release: &str, cache: Option<&Path>| -> Result<Vec<f32>> {
        let odf = format!(
            "[Organ]
ChurchName=Test
HasPedals=N
NumberOfManuals=1
NumberOfWindchestGroups=1
[Manual001]
Name=Manual
NumberOfLogicalKeys=1
FirstAccessibleKeyLogicalKeyNumber=1
FirstAccessibleKeyMIDINoteNumber=60
NumberOfAccessibleKeys=1
NumberOfStops=1
Stop001=1
[Stop001]
Name=Principal
FirstAccessiblePipeLogicalKeyNumber=1
NumberOfAccessiblePipes=1
Pipe001=pipe.wav
Pipe001AttackStart=100
Pipe001LoopCount=1
Pipe001Loop001Start=500
Pipe001Loop001End=4799
Pipe001ReleaseCount=1
Pipe001Release001={release}
"
        );
        let organ = aristide_formats::grandorgue::parse(odf.as_bytes(), dir.clone())?.organ;
        let loaded = build(&organ, 48000., 16, cache)?;
        let spec = loaded.specs[&(organ.ranks[0].id, 0)];
        let pipe = loaded.bank.get(spec.sample).unwrap();
        assert_eq!(pipe.attack_start(), 100);
        assert_eq!(pipe.sustain_loop(), Some((500, 4800)));
        assert_eq!(pipe.release_options().len(), 1);
        let (mut engine, mut handle) =
            aristide_engine::Engine::new(48000., std::sync::Arc::new(loaded.bank));
        engine.set_release_stagger(0.);
        handle.send(crate::console::VoiceStart { handle: 1, spec }.command());
        let mut audio = vec![0.; 480 * 2 * 55];
        for (i, block) in audio.chunks_exact_mut(480 * 2).enumerate() {
            if i == 12 {
                handle.send(aristide_engine::Command::StopVoice { handle: 1 });
            }
            engine.process(block, 2);
        }
        Ok(audio)
    };
    let expected = render("trimmed.wav", None)?;
    // Require audible tail content 80-100 ms after key-up to rule out matching silence.
    assert!(expected[20 * 960..22 * 960].iter().any(|v| v.abs() > 1e-5));
    let cache = dir.join("bank.samples");
    // Force the old behaviour as a negative control and seed the cache
    // with the wrong window for the same path.
    let replay = render("marked.wav\nPipe001Release001CuePoint=0", Some(&cache))?;
    assert_eq!(&expected[..12 * 960], &replay[..12 * 960]);
    assert!(
        replay
            .iter()
            .zip(&expected)
            .any(|(a, b)| (a - b).abs() > 1e-3)
    );
    for _ in 0..2 {
        let actual = render(
            "marked.wav\nPipe001Release001ReleaseEnd=14400",
            Some(&cache),
        )?;
        let difference = actual.iter().zip(&expected).position(|(a, b)| a != b);
        assert_eq!(difference, None, "key-up differs from trimmed recording");
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}

fn write_pcm(path: &Path, samples: &[i16], cue: Option<u32>) -> Result<()> {
    let bytes = (samples.len() * 2) as u32;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + bytes + if cue.is_some() { 36 } else { 0 }).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend(48000u32.to_le_bytes());
    wav.extend(96000u32.to_le_bytes());
    wav.extend(b"\x02\0\x10\0");
    if let Some(start) = cue {
        wav.extend(b"cue \x1c\0\0\0\x01\0\0\0");
        wav.extend([0; 8]);
        wav.extend(b"data");
        wav.extend([0; 8]);
        wav.extend(start.to_le_bytes());
    }
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    wav.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    std::fs::write(path, wav)?;
    Ok(())
}
