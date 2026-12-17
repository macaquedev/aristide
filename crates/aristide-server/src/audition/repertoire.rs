//! Optional fixture renderer for the private, multi-manual listening collection.
use super::*;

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
