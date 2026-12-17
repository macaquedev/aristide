//! Optional fixture renderer for the private, multi-manual listening collection.
use super::*;
mod direct;

#[derive(serde::Deserialize)]
struct Piece {
    id: usize,
    duration: usize,
    stops: Vec<usize>,
    events: Vec<(usize, usize, u16, u8)>,
}

#[test]
#[ignore = "requires demo organ and locally prepared performance MIDI"]
fn render_repertoire() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("reference/Lab/music");
    let program: Vec<Piece> = serde_json::from_slice(&fs::read(dir.join("program.json"))?)?;
    let prefs = config::SamplePrefs {
        streaming: config::Streaming::Off,
        cache: false,
        ..Default::default()
    };
    let mut set = load::prepare_over(
        &[root.join("testsets/grandorgue-demo/demo.organ")],
        &[],
        RATE as f32,
        &prefs,
        None,
        &|_| {},
    )?;
    let bank = Arc::new(set.samples.take().context("missing sample bank")?.0);
    let console = &mut set.console;
    let manuals = ["Pedal", "First Manual", "Second Manual"].map(|name| {
        console
            .manual_states()
            .into_iter()
            .find(|m| m.1 == name)
            .expect("demo manual")
            .0
    });
    // The performance manifest uses the same registration numbers as the solo lab.
    let playlist = fs::read_to_string(dir.join("../original/Listen.m3u8"))?;
    let tracks: Vec<_> = playlist.lines().collect();
    for piece in program {
        ensure!(
            (6000..=120000).contains(&piece.duration),
            "unexpected duration"
        );
        let mut last = 0;
        let mut held = std::collections::BTreeSet::new();
        for &(t, m, k, v) in &piece.events {
            ensure!(
                t >= last && t <= piece.duration - 6000 && m < 3 && v <= 1,
                "bad score event"
            );
            ensure!(
                if v == 1 {
                    held.insert((m, k))
                } else {
                    held.remove(&(m, k))
                },
                "unpaired note"
            );
            last = t;
        }
        ensure!(
            held.is_empty() && last + 6000 == piece.duration,
            "invalid final release"
        );
        let mut drawn = Vec::new();
        for &number in &piece.stops {
            let file = tracks[number - 1];
            let (_, stop) = file
                .trim_end_matches(".wav")
                .rsplit_once(" - ")
                .context("bad track")?;
            let manual = manuals[match number {
                1..=6 => 0,
                8..=14 => 1,
                16..=22 => 2,
                _ => anyhow::bail!("bad stop"),
            }];
            let id = console
                .stop_states()
                .into_iter()
                .find(|&(_, name, _, m, _)| m == manual && name == stop)
                .with_context(|| format!("missing {file}"))?
                .0;
            drawn.push(id);
        }
        for study in [Study::Still, Study::Original, Study::Room, Study::Voicing] {
            console.reset_take();
            for &id in &drawn {
                console.set_drawn(id, true);
            }
            let (mut engine, mut handle) = Engine::new(RATE as f32, bank.clone());
            let wind = if study == Study::Still {
                let mut w = set.wind.unwrap_or_default();
                w.sag_depth = 0.;
                w.flow_noise = 0.;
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
            let events = piece
                .events
                .iter()
                .map(|&(t, m, k, v)| (t, manuals[m], k, v == 1));
            let audio = render_events(
                console,
                &mut engine,
                &mut handle,
                events,
                piece.duration,
                study,
            )?;
            let gain = level(&audio)?.context("silent performance")?;
            let path = dir.join(format!("{}-{study:?}.wav", piece.id));
            wav(&path, &audio, gain)?;
            println!("{}", path.display());
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires Solignac orig and the local BWV 542 performance"]
fn render_solignac() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("reference/Lab/music");
    let program: Vec<Piece> = serde_json::from_slice(&fs::read(dir.join("program.json"))?)?;
    let bach = program
        .iter()
        .find(|p| p.id == 0)
        .context("missing BWV 542")?;
    let mut set = load::prepare_over(
        &[root.join("testsets/avo-solignac/OrganDefinitions/Solignac orig.Organ_Hauptwerk_xml")],
        &[],
        RATE as f32,
        &config::SamplePrefs {
            streaming: config::Streaming::Off,
            cache: false,
            ..Default::default()
        },
        None,
        &|_| {},
    )?;
    let bank = Arc::new(set.samples.take().context("missing sample bank")?.0);
    let console = &mut set.console;
    assert_eq!(
        console.tuning().temperament,
        crate::tuning::Temperament::Original
    );
    println!(
        "Home A: {}",
        console.home().context("missing recorded tuning")?.a4_hz
    );
    let manual = console
        .manual_states()
        .into_iter()
        .find(|m| m.1 == "Hauptwerk")
        .context("missing Hauptwerk")?
        .0;
    // The pedal couples to this same division. Fold all three score tracks
    // onto one keyboard, releasing a key only when its last player lets go.
    let mut held = std::collections::BTreeSet::new();
    let mut events = Vec::new();
    for &(t, m, k, v) in &bach.events {
        ensure!(
            t <= bach.duration && (36..=89).contains(&k) && v <= 1 && m < 3,
            "bad event"
        );
        let down = v == 1;
        if down {
            ensure!(held.insert((k, m)), "duplicate note");
        } else {
            ensure!(held.remove(&(k, m)), "unpaired note");
        }
        if !held.iter().any(|&(key, other)| key == k && other != m) {
            events.push((t, manual, k, down));
        }
    }
    ensure!(
        held.is_empty() && events.is_sorted_by_key(|e| e.0),
        "invalid performance"
    );
    println!("{} attacks", events.len() / 2);
    let mut wind = set.wind.unwrap_or_default();
    wind.sag_depth = 0.;
    wind.flow_noise = 0.;
    for (name, count) in [("Foundations", 2), ("PleinJeu", 4)] {
        console.reset_take();
        for prefix in ["2111", "2112", "2114", "2116"].into_iter().take(count) {
            let stop = console
                .stop_states()
                .into_iter()
                .find(|s| s.3 == manual && s.1.starts_with(prefix))
                .with_context(|| format!("missing stop {prefix}"))?
                .0;
            console.set_drawn(stop, true);
        }
        let (mut engine, mut handle) = Engine::new(RATE as f32, bank.clone());
        configure_engine(
            &mut handle,
            &set.buses,
            Some(wind),
            &set.enclosures,
            set.expression_cc,
            set.tremulants.clone(),
        );
        if let Some((ir, wet)) = &set.reverb {
            engine.set_reverb(Some(ir.clone()), *wet);
        }
        let audio = render_events(
            console,
            &mut engine,
            &mut handle,
            events.iter().copied(),
            bach.duration,
            Study::Still,
        )?;
        let gain = level(&audio)?.context("silent performance")?;
        wav(&dir.join(format!("Solignac-{name}.wav")), &audio, gain)?;
    }
    Ok(())
}

#[derive(serde::Deserialize)]
struct Recital {
    organ: String,
    piece: usize,
    output: String,
    divisions: [(String, Vec<String>); 3],
}

#[test]
#[ignore = "requires local recital instruments and performance manifest"]
fn render_recital() -> Result<()> {
    recital(false, None)
}

#[test]
#[ignore = "requires Bureå, Piteå and the local Widor performance"]
fn render_direct_widor() -> Result<()> {
    recital(true, None)
}

#[test]
#[ignore = "requires local paired release fixtures from tools/ab/lab/release_fit.py"]
fn render_release_pairs() -> Result<()> {
    let dir = PathBuf::from(std::env::var("ARISTIDE_RELEASE_LAB")?);
    recital(false, Some(dir))
}

fn recital(direct: bool, lab: Option<PathBuf>) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let paired = lab.is_some();
    let dir = lab.unwrap_or_else(|| root.join("reference/Lab/music"));
    let manifest = if paired {
        dir.join("recital.json")
    } else {
        root.join("tools/listen/recital.json")
    };
    let program: Vec<Piece> = serde_json::from_slice(&fs::read(dir.join("program.json"))?)?;
    let score: Vec<Recital> = serde_json::from_slice(&fs::read(manifest)?)?;
    let take = if paired { None } else { std::env::var("TAKE").ok() };
    let mut rendered = 0;
    for item in score {
        if direct && item.piece != 6 {
            continue;
        }
        if take.as_ref().is_some_and(|name| name != &item.output) {
            continue;
        }
        println!("Rendering {}", item.output);
        let piece = program
            .iter()
            .find(|p| p.id == item.piece)
            .context("missing piece")?;
        let mut organ = load::load_organ(&root.join("testsets").join(&item.organ))?;
        let mut manuals = Vec::new();
        let mut drawn = Vec::new();
        for (name, stops) in &item.divisions {
            let m = organ
                .manuals
                .iter()
                .position(|d| d.name == *name)
                .with_context(|| format!("missing {name}"))?;
            manuals.push(m);
            for stop in stops {
                let s = organ
                    .stops
                    .iter()
                    .find(|s| s.manual == organ.manuals[m].id && s.name == *stop)
                    .with_context(|| format!("missing {name} {stop}"))?;
                drawn.push(s.id);
            }
        }
        // Limit memory to the named stops for these independent registrations.
        organ.stops.retain(|s| drawn.contains(&s.id));
        let mut ranks: std::collections::HashSet<_> = organ
            .stops
            .iter()
            .flat_map(|s| s.ranks.iter().map(|r| r.rank))
            .collect();
        let mut pending: Vec<_> = ranks.iter().copied().collect();
        while let Some(id) = pending.pop() {
            for pipe in &organ.rank(id).context("missing source rank")?.pipes {
                if let aristide_model::PipeSource::Borrowed(target) = &pipe.source
                    && ranks.insert(target.rank)
                {
                    pending.push(target.rank);
                }
            }
        }
        organ.ranks.retain(|r| ranks.contains(&r.id));
        if paired && item.output.ends_with("-long") {
            // Remove the separate takes only in this in-memory copy.
            for pipe in organ.ranks.iter_mut().flat_map(|r| &mut r.pipes) {
                if let aristide_model::PipeSource::Sampled { releases, .. } = &mut pipe.source {
                    releases.clear();
                }
            }
        }
        let loaded = crate::bank::build(&organ, RATE as f32, 16, None)?;
        ensure!(
            loaded.skipped.is_empty(),
            "skipped {:?}",
            loaded.skipped.first()
        );
        let mut console = Console::new(organ, loaded.specs, drawn.clone(), RATE as f32);
        console.set_attack_options(loaded.attack_options);
        console.set_home(loaded.home.map(Arc::new));
        console.set_noises(false, 0.);
        if direct || paired {
            // The standalone console starts at A440. Install its native
            // reference explicitly for both sides of this comparison.
            let mut tuning = console.tuning();
            let reference = tuning.home_reference(tuning.reference.key);
            println!(
                "Reference {:.4} Hz, previous shift {:.3} cents",
                reference.hz,
                tuning.deviation_cents(reference.key as u16).unwrap()
            );
            tuning.reference = reference;
            ensure!(
                !tuning.corrects_pipes()
                    && tuning.deviation_cents(reference.key as u16).unwrap().abs() < 1e-5,
                "unexpected retuning"
            );
            console.set_tuning(tuning);
        }
        let mut held = std::collections::BTreeSet::new();
        let mut keys = std::collections::BTreeSet::new();
        let mut events = Vec::new();
        for &(t, m, k, v) in &piece.events {
            ensure!(t <= piece.duration && m < 3 && v <= 1, "bad score event");
            let key = (manuals[m], k);
            ensure!(
                if v == 1 {
                    held.insert(key)
                } else {
                    held.remove(&key)
                },
                "unpaired note"
            );
            keys.insert(key);
            events.push((t, manuals[m], k, v == 1));
        }
        ensure!(
            held.is_empty() && events.is_sorted_by_key(|e| e.0),
            "invalid performance"
        );

        for (m, k) in keys {
            ensure!(
                !console.note_on_manual(m, k, 100).0.is_empty(),
                "silent manual {m} key {k}"
            );
            console.note_off_manual(m, k);
        }

        let outputs: &[&str] = if direct {
            &["-Direct", "-Native"]
        } else {
            &[""]
        };
        let bank = Arc::new(loaded.bank);
        for &suffix in outputs {
            console.reset_take();
            for &stop in &drawn {
                console.set_drawn(stop, true);
            }
            let audio = if suffix == "-Direct" {
                direct::render(&mut console, &bank, events.clone(), piece.duration)?
            } else {
                let (mut engine, mut handle) = Engine::new(RATE as f32, bank.clone());
                let wind = aristide_engine::wind::WindParams {
                    sag_depth: 0.,
                    flow_noise: 0.,
                    ..Default::default()
                };
                configure_engine(&mut handle, &[], Some(wind), &[], 0, Vec::new());
                render_events(
                    &mut console,
                    &mut engine,
                    &mut handle,
                    events.iter().copied(),
                    piece.duration,
                    Study::Still,
                )?
            };

            // Preserve the relative level of the paired recordings.
            let gain = if paired {
                ensure!(audio.iter().all(|x| x.abs() < 1.), "clipped release probe");
                1.
            } else {
                level(&audio)?.context("silent performance")?
            };
            wav(
                &dir.join(format!("{}{suffix}.wav", item.output)),
                &audio,
                gain,
            )?;
        }
        rendered += 1;
    }
    ensure!(rendered > 0, "no matching recital take");
    Ok(())
}
