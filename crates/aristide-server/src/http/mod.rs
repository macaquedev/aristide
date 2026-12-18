//! Localhost JSON control API for the headless audio server.
//! The HTTP thread talks to the engine exactly like MIDI: lock the shared
//! control state and send commands; audio never waits on API work.
//!
//! This module holds the server loop, the route table, the shared
//! request helpers (`param`, `unescape`, `json`, `bad_request`) and
//! the state snapshot every handler answers with. One handler module
//! per domain holds the routes themselves:
//!
//! - [`organ`] — loading, saving, library discovery, manuals and enclosures
//! - [`stops`] — drawing, pulling and retiring stops, and voicing
//! - [`build`] — one stop's rule: its events and timestamps
//! - [`couplers`] — engaging, defining and linking couplers
//! - [`tuning`] — every tuning scope, from instrument to rank
//! - [`midi`] — ports, input bindings, learn and control bindings
//! - [`room`] — reverb, noises, tremulants, swell and master gain
//! - [`routing`] — speaker groups and what each source sends to them
//! - [`play`] — performance controls: keys, pistons, cancel, panic

use std::sync::{Arc, Mutex};

use aristide_engine::Command;
use tiny_http::{Header, Method, Response, Server};

use crate::State;

mod build;
mod couplers;
mod midi;
mod organ;
mod play;
mod prefs;
mod room;
mod routing;
mod snapshot;
mod stops;
mod tuning;

/// Every handler answers with one of these: a body plus a status.
type Reply = Response<std::io::Cursor<Vec<u8>>>;

pub fn spawn(state: Arc<Mutex<State>>, port: u16) -> std::io::Result<()> {
    let server = Server::http(("127.0.0.1", port))
        .map_err(|e| std::io::Error::other(format!("http bind: {e}")))?;
    tracing::info!("control API: http://127.0.0.1:{port}/api/state");
    std::thread::Builder::new()
        .name("aristide-http".into())
        .spawn(move || {
            for request in server.incoming_requests() {
                // Log every non-poll request so phantom traffic (e.g. a
                // client sending note-ons nobody asked for) shows up in
                // the server log with a timestamp. /api/state is the client's
                // steady poll and would drown everything else out.
                if request.url() != "/api/state" {
                    tracing::info!("http {} {}", request.method(), request.url());
                }
                // API clients may fetch cross-origin, so every response
                // carries the permissive CORS header. The bind stays
                // localhost-only, which is the actual access control.
                let response = respond(&state, request.method(), request.url())
                    .with_header(
                        Header::from_bytes("Access-Control-Allow-Origin", "*")
                            .expect("valid header"),
                    );
                let _ = request.respond(response);
            }
        })?;
    Ok(())
}

pub(crate) fn respond(
    state: &Mutex<State>,
    method: &Method,
    url: &str,
) -> Response<std::io::Cursor<Vec<u8>>> {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let handler: fn(&Mutex<State>, &str) -> Reply = match (method, path) {
        (Method::Get, "/api/state") => |state, _| json(snapshot::state_json(state)),
        (Method::Post, "/api/stop") => stops::draw,
        (Method::Post, "/api/cancel") => play::cancel,
        (Method::Post, "/api/coupler") => couplers::engage,
        (Method::Post, "/api/sample_end_fade") => room::sample_end_fade,
        (Method::Post, "/api/noises") => room::noises,
        (Method::Post, "/api/bus") => room::bus,
        (Method::Post, "/api/reverb") => room::reverb,
        (Method::Get, "/api/routing") => routing::matrix,
        (Method::Post, "/api/routing") => routing::set,
        (Method::Post, "/api/speakers") => routing::speakers,
        (Method::Get, "/api/rule") => build::get,
        (Method::Post, "/api/organ/rule") => build::set,
        (Method::Get, "/api/tuning") => tuning::scopes,
        (Method::Post, "/api/tuning") => tuning::set,
        (Method::Post, "/api/organ/move") => stops::move_to_manual,
        (Method::Post, "/api/organ/coupler") => couplers::keep,
        (Method::Post, "/api/organ/compass") => organ::compass,
        (Method::Post, "/api/organ/manual/add") => organ::manual_add,
        (Method::Post, "/api/organ/manual/kind") => organ::manual_kind,
        (Method::Post, "/api/organ/manual/hex") => organ::manual_hex,
        (Method::Post, "/api/organ/manual/rename") => organ::manual_rename,
        (Method::Post, "/api/organ/manual/remove") => organ::manual_remove,
        (Method::Post, "/api/organ/manual/order") => organ::manual_order,
        (Method::Post, "/api/organ/source/add") => organ::source_add,
        (Method::Post, "/api/organ/pull") => stops::pull,
        (Method::Post, "/api/organ/unpull") => stops::unpull,
        (Method::Post, "/api/organ/stop/blank") => stops::blank,
        (Method::Post, "/api/organ/stop/rename") => stops::rename,
        (Method::Post, "/api/organ/stop/order") => stops::order,
        (Method::Post, "/api/organ/stop/voice") => stops::voice,
        (Method::Post, "/api/organ/voicing") => stops::voicing,
        (Method::Post, "/api/organ/stop/compass") => stops::compass,
        (Method::Post, "/api/organ/stop/own_pipes") => stops::own_pipes,
        (Method::Post, "/api/organ/coupler/rename") => couplers::rename,
        (Method::Post, "/api/organ/coupler/routes") => couplers::routes,
        (Method::Post, "/api/organ/coupler/add") => couplers::add,
        (Method::Post, "/api/organ/coupler/remove") => couplers::remove,
        (Method::Post, "/api/organ/coupler/link") => couplers::link,
        (Method::Post, "/api/organ/stop/source") => stops::source,
        (Method::Post, "/api/organ/enclosure/add") => organ::enclosure_add,
        (Method::Post, "/api/organ/enclosure/remove") => organ::enclosure_remove,
        (Method::Post, "/api/organ/enclosure/assign") => organ::enclosure_assign,
        (Method::Get, "/api/organ/offerings") => organ::offerings,
        (Method::Post, "/api/organ/load") => organ::load,
        (Method::Post, "/api/organ/new") => organ::create,
        (Method::Post, "/api/organ/rename") => organ::rename,
        (Method::Post, "/api/library/forget") => organ::library_forget,
        (Method::Post, "/api/library/rename") => organ::library_rename,
        (Method::Post, "/api/library/delete") => organ::library_delete,
        (Method::Get, "/api/library") => organ::library_details,
        (Method::Post, "/api/prefs/samples") => prefs::samples,
        (Method::Get, "/api/browse") => organ::browse,
        (Method::Post, "/api/organ/save") => organ::save,
        (Method::Post, "/api/organ/save_as") => organ::save_as,
        (Method::Post, "/api/midi/bind") => midi::bind,
        (Method::Post, "/api/midi/unbind") => midi::unbind,
        (Method::Post, "/api/midi/connections") => midi::connections,
        (Method::Post, "/api/midi/keyboard_count") => midi::keyboard_count,
        (Method::Post, "/api/midi/assign") => midi::assign,
        (Method::Post, "/api/midi/learn") => midi::learn,
        (Method::Post, "/api/key") => midi::key,
        (Method::Post, "/api/action") => midi::action,
        (Method::Post, "/api/control/bind") => midi::control_bind,
        (Method::Post, "/api/control/unbind") => midi::control_unbind,
        (Method::Post, "/api/conflict") => midi::conflict,
        (Method::Post, "/api/control/learn") => midi::control_learn,
        (Method::Post, "/api/couplers") => couplers::repitch,
        (Method::Post, "/api/midi/rescan") => midi::rescan,
        (Method::Post, "/api/note") => play::note,
        (Method::Post, "/api/panic") => play::panic_button,
        (Method::Post, "/api/general") => play::general,
        (Method::Post, "/api/divisional") => play::divisional,
        (Method::Post, "/api/stepper") => play::stepper,
        (Method::Post, "/api/crescendo") => play::crescendo,
        (Method::Post, "/api/setter") => play::setter,
        (Method::Post, "/api/trem") => room::trem,
        (Method::Post, "/api/trem/params") => room::trem_params,
        (Method::Post, "/api/enclosure") => room::enclosure,
        (Method::Post, "/api/gain") => room::gain,
        _ => return Response::from_string("not found").with_status_code(404),
    };
    // A sample set's own organ stays the instrument the set defines:
    // one gate, ahead of every handler, so no change to the instrument
    // itself lands live or in the file until the organ is saved under
    // a different name. The player's own settings (wiring, room,
    // whole-instrument pitch) pass. The organ's state refuses an
    // instrument edit with 409 so clients can save a copy before retrying.
    if *method == Method::Post
        && changes_instrument(path, query)
        && state.lock().expect("state poisoned").setup.adopted
    {
        return adopted_refusal();
    }
    let reply = handler(state, query);
    if *method == Method::Post && crate::loader_running() && await_rebuild(state) {
        return json(snapshot::state_json(state));
    }
    reply
}

/// A structural edit rebuilds the organ from its file. Most rebuilds
/// only swap the console and take milliseconds, so the edit answers
/// with the rebuilt organ rather than a console mid-rebuild; one that
/// must load new samples is left to report its progress. True when a
/// rebuild was queued and has landed.
fn await_rebuild(state: &Mutex<State>) -> bool {
    let rebuilding = |state: &State| state.pending_load.as_ref().is_some_and(|r| r.rebuild) || state.loading.is_some();
    if !state.lock().is_ok_and(|state| state.pending_load.as_ref().is_some_and(|r| r.rebuild)) {
        return false;
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(2));
        if !rebuilding(&state.lock().expect("state poisoned")) {
            return true;
        }
    }
    false
}

/// A key press/release from an API client — same path as a MIDI note, but
/// addressed by manual index rather than channel.
fn apply_note(state: &Mutex<State>, manual: usize, key: u16, on: bool) {
    let mut state = state.lock().expect("state poisoned");
    let State {
        engine, control, ..
    } = &mut *state;
    if let Some(console) = control.organ_mut() {
        if on {
            let (starts, retriggered) = console.note_on_manual(manual, key, 127);
            for handle in retriggered {
                engine.send(Command::StopVoice { handle });
            }
            for start in starts {
                send_start(engine, Some(start));
            }
        } else {
            let (stopped, starts, later) = console.note_off_manual(manual, key);
            for handle in stopped {
                engine.send(Command::StopVoice { handle });
            }
            // A Bass/Melody coupler retargeting onto another held key,
            // or a stop rule's events after key-up.
            for start in starts {
                send_start(engine, Some(start));
            }
            for (handle, frames) in later {
                engine.send(Command::StopVoiceIn { handle, frames });
            }
        }
    }
}

fn apply_stop(state: &Mutex<State>, id: u32, on: bool) {
    let mut state = state.lock().expect("state poisoned");
    let State {
        engine, control, ..
    } = &mut *state;
    if let Some(console) = control.organ_mut() {
        let (stopped, starts) = console.set_drawn(aristide_model::StopId(id), on);
        for handle in stopped {
            engine.send(Command::StopVoice { handle });
        }
        for start in starts {
            send_start(engine, Some(start));
        }
    }
}

/// Start a control-noise one-shot (drawstop thump, coupler clack).
fn send_start(engine: &mut aristide_engine::EngineHandle, noise: Option<crate::console::VoiceStart>) {
    if let Some(start) = noise {
        engine.send(start.command());
    }
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Percent-decoding, for the one parameter that carries free text: a
/// MIDI port name ("Midiplus AKM320 MIDI 1"). Malformed escapes are
/// left as they are rather than dropped — a name that round-trips
/// wrongly is easier to diagnose than one that silently loses a byte.
fn unescape(value: &str) -> String {
    let mut out = Vec::with_capacity(value.len());
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => out.push(b' '),
            b'%' if index + 2 < bytes.len() => {
                match u8::from_str_radix(&value[index + 1..index + 3], 16) {
                    Ok(byte) => {
                        out.push(byte);
                        index += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            byte => out.push(byte),
        }
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
}

/// Every value of a repeated key, in order — `path=a&path=b` is how a
/// multi-set load travels.
fn params<'a>(query: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(move |(k, _)| *k == key)
        .map(|(_, v)| v)
}

fn json(body: String) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body).with_header(
        Header::from_bytes("Content-Type", "application/json").expect("valid header"),
    )
}

fn bad_request(reason: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(reason).with_status_code(400)
}

/// The refusal every instrument-changing route answers while the
/// loaded organ is a sample set's own (`adopted = true` in its file).
pub const ADOPTED_REFUSAL: &str = "this is the sample set's own organ, kept as the set defines \
     it — save it under a different name to change the instrument itself";

fn adopted_refusal() -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(ADOPTED_REFUSAL).with_status_code(409)
}

/// Whether a POST changes the *instrument* — what a sample set's own
/// organ refuses. The line: anything that alters what the set defines
/// (its keyboards, stops, couplers, enclosures, sources, voicing, a
/// tuning of any scope below the whole instrument, the tremulant's
/// shape, the organ's name) is the instrument. Anything about how
/// this player uses it — MIDI wiring and the learns and conflicts
/// that end in a bind, the room, the whole-instrument pitch — is
/// the player's, and lands in the set's own organ file so the set
/// comes back wired and pitched as they left it. Playing (stops,
/// keys, swell, gain, pistons) is no change at all; neither is
/// loading another organ, nor saving this one. Mirrors the
/// `config::write_composite_*` family: extend both together.
fn changes_instrument(path: &str, query: &str) -> bool {
    match path {
        // The cascade below the instrument — a division, a set, a
        // stop, a rank — is voicing; the instrument's own root is the
        // player's concert pitch.
        "/api/tuning" => ["manual", "source", "stop", "rank"]
            .iter()
            .any(|scope| param(query, scope).is_some()),
        "/api/trem/params" => true,
        // Where a division or stop sounds is the instrument's; which
        // channels a speaker group names is this machine's.
        "/api/routing" => true,
        "/api/organ/load" | "/api/organ/new" | "/api/organ/save" | "/api/organ/save_as" => false,
        _ => path.starts_with("/api/organ/"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::snapshot::state_json;
    use crate::Control;
    use std::path::Path;

    fn stop_entry(body: &str, id: aristide_model::StopId) -> serde_json::Value {
        let snapshot: serde_json::Value = serde_json::from_str(body).expect("valid snapshot");
        snapshot["stops"]
            .as_array()
            .expect("stops array")
            .iter()
            .find(|stop| stop["id"] == id.0)
            .expect("stop listed")
            .clone()
    }

    fn demo_state() -> Option<Arc<Mutex<State>>> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        if !path.is_file() {
            eprintln!("skipping: demo set not present");
            return None;
        }
        let organ = aristide_formats::grandorgue::load(&path)
            .expect("demo set loads")
            .organ;
        // What load::prepare records for a set standing as itself:
        // each stop from its own manual, under the wrapper alias the
        // adoption inventory uses.
        let provenance: std::collections::HashMap<
            aristide_model::StopId,
            aristide_formats::instrument::StopProvenance,
        > = organ
            .stops
            .iter()
            .map(|stop| {
                (
                    stop.id,
                    aristide_formats::instrument::StopProvenance {
                        source: "s1".into(),
                        source_manual: organ
                            .manuals
                            .iter()
                            .find(|m| m.id == stop.manual)
                            .map(|m| m.name.clone())
                            .unwrap_or_default(),
                        source_stop: stop.name.clone(),
                        via_division: false,
                        blank: false,
                    },
                )
            })
            .collect();
        let loaded = crate::bank::build(&organ, 48000.0, 16, None).expect("bank builds");
        let mut console =
            crate::console::Console::new(organ, loaded.specs, Vec::new(), 48000.0);
        console.set_home(loaded.home.map(std::sync::Arc::new));
        console.set_stop_sources(
            provenance
                .iter()
                .map(|(id, prov)| (*id, prov.source.clone()))
                .collect(),
        );
        if let Some(home) = console.home() {
            let mut tuning = console.tuning();
            tuning.reference = home.reference(69);
            console.set_tuning(tuning);
        }
        let (_engine, handle) =
            aristide_engine::Engine::new(48000.0, std::sync::Arc::new(loaded.bank));
        let state = Arc::new(Mutex::new(State {
            engine: handle,
            control: Control::Organ(console),
            midi_ports: Vec::new(),
            midi_config: Default::default(),
            // Tests must never touch the user's real assignments.
            config_path: None,
            organ_key: "test organ".into(),
            suggested_channels: vec![Some(3), Some(1), Some(2)],
            learn: None,
            control_learn: None,
            detected: 0,
            pending: None,
            key_bindings: Vec::new(),
            keyboard: Vec::new(),
            held_codes: std::collections::HashMap::new(),
            live_notes: std::collections::HashMap::new(),
            channel_bend: std::collections::HashMap::new(),
            ltn_cache: std::collections::HashMap::new(),
            trems: vec![crate::TremControl {
                name: "Tremulant".into(),
                wave: false,
                groups: vec![0, 1],
                engaged: false,
                params: Default::default(),
            }],
            setter_armed: false,
            stepper_frame: 0,
            crescendo_stage: 0,
            master_gain: 0.178,
            reverb_wet: Some(0.25),
            expression_cc: 11,
            composite_path: None,
            setup: Default::default(),
            provenance,
            stop_voicing: Default::default(),
            pipe_voicing: Default::default(),
            compass_overrides: Vec::new(),
            pending_load: None,
            loading: None,
            load_error: None,
            load_warnings: Vec::new(),
            memory: None,
            routing: Default::default(),
            output_channels: 2,
        }));
        // As the server does once before it opens any device: routing,
        // bindings and the computer keyboard all come from this.
        state.lock().expect("state poisoned").resolve_routes();
        Some(state)
    }

    /// The snapshot names what the demo set was recorded in, and the
    /// tuning API speaks `original`: naming it returns the reference
    /// to the organ's own pitch, `home` for either Hz field does the
    /// same on demand, and a target keeps whatever reference it had.
    #[test]
    fn snapshot_names_the_recorded_tuning_and_original_follows_it() {
        let Some(state) = demo_state() else { return };
        let body = state_json(&state);
        let home_a4 = body
            .split("\"home\":{\"a4_hz\":")
            .nth(1)
            .and_then(|rest| rest.split(',').next())
            .and_then(|hz| hz.parse::<f64>().ok())
            .unwrap_or_else(|| panic!("home in the snapshot: {body}"));
        assert!((400.0..480.0).contains(&home_a4), "a′ = {home_a4}");
        assert!(body.contains("\"offsets_cents\":["), "{body}");
        assert!(body.contains("\"temperament\":\"original\""), "the default: {body}");
        let reference_hz = |body: &str| {
            body.split("\"reference\":{\"key\":69,\"hz\":")
                .nth(1)
                .and_then(|rest| rest.split('}').next())
                .and_then(|hz| hz.parse::<f64>().ok())
                .unwrap_or_else(|| panic!("reference in the snapshot: {body}"))
        };
        assert!(
            (reference_hz(&body) - home_a4).abs() < 0.01,
            "as recorded, the reference is the organ's own a′"
        );

        let ok = respond(&state, &Method::Post, "/api/tuning?temperament=equal&a4=440");
        assert_eq!(ok.status_code().0, 200);
        let body = state_json(&state);
        assert!(body.contains("\"temperament\":\"equal\""), "{body}");
        assert_eq!(reference_hz(&body), 440.0);

        respond(&state, &Method::Post, "/api/tuning?temperament=original");
        let body = state_json(&state);
        assert!(body.contains("\"temperament\":\"original\""), "{body}");
        assert!((reference_hz(&body) - home_a4).abs() < 0.01, "back to as recorded");

        respond(&state, &Method::Post, "/api/tuning?a4=430");
        assert_eq!(reference_hz(&state_json(&state)), 430.0, "pulled by hand");
        respond(&state, &Method::Post, "/api/tuning?reference_hz=home");
        assert!((reference_hz(&state_json(&state)) - home_a4).abs() < 0.01, "and released");
        let bad = respond(&state, &Method::Post, "/api/tuning?reference_hz=loud");
        assert_eq!(bad.status_code().0, 400);

        // Pipes keep their drift unless asked to land exactly.
        assert!(state_json(&state).contains("\"pipes\":\"original\""));
        respond(&state, &Method::Post, "/api/tuning?pipes=exact");
        assert!(state_json(&state).contains("\"pipes\":\"exact\""));
        let bad = respond(&state, &Method::Post, "/api/tuning?pipes=sloppy");
        assert_eq!(bad.status_code().0, 400);
    }

    /// The whole setup story over the API: the snapshot describes how
    /// the instrument was put together, a declared compass takes
    /// effect live and survives in the snapshot, and saving writes a
    /// composite file that loads back to the same structure — with the
    /// MIDI wiring inside, since the file owns it from then on.
    #[test]
    fn organ_setup_compass_and_save_round_trip() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        {
            let mut state = state.lock().expect("state poisoned");
            let names: Vec<String> = state.manual_names();
            state.setup.sources = vec![("Demo".into(), demo.clone())];
            state.setup.pulls = names
                .iter()
                .enumerate()
                .map(|(index, name)| (0, name.clone(), index))
                .collect();
            state.setup.implicit = true;
        }
        let body = state_json(&state);
        assert!(body.contains("\"setup\":{\"implicit\":true,\"file\":null"));
        assert!(body.contains("\"native_low\""));

        // Declare a wider compass on manual 1 and see it live.
        respond(&state, &Method::Post, "/api/organ/compass?manual=1&low=24&high=103");
        let body = state_json(&state);
        assert!(
            body.contains("\"idx\":1,\"low\":24,\"high\":103") && body.contains("\"declared\":true"),
            "declared compass shows: {body}"
        );

        // Save, then load the file back through the instrument layer.
        let path = std::env::temp_dir().join("aristide-organ-save-test.toml");
        let _ = std::fs::remove_file(&path);
        respond(
            &state,
            &Method::Post,
            &format!(
                "/api/organ/save?path={}",
                path.display().to_string().replace('/', "%2F")
            ),
        );
        let body = state_json(&state);
        assert!(body.contains("\"implicit\":false"), "saved: {body}");
        let saved = aristide_formats::instrument::load(&path).expect("saved organ loads");
        // The saved name is the assignments key (== the organ's name
        // in production; the fixture keeps them apart on purpose).
        assert_eq!(saved.organ.name, "test organ");
        let manual = saved.organ.manuals.iter().find(|m| m.first_midi_note == 24);
        assert!(manual.is_some_and(|m| m.key_count == 80), "declared compass survives");
        assert_eq!(
            saved.organ.manuals.len(),
            state_json(&state).matches("\"native_low\"").count()
        );
        assert!(!saved.organ.stops.is_empty());

        // The file now owns the wiring: a binding learned via the API
        // lands in it.
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=0&slot=0&device=Test%20Keys&ch=4",
        );
        let saved = aristide_formats::instrument::load(&path).expect("still loads");
        assert_eq!(saved.midi.inputs.len(), 1);
        assert_eq!(saved.midi.inputs[0].device, "Test Keys");
        assert_eq!(saved.midi.inputs[0].channel, Some(4));

        // A division tuned apart, a coupler taken off, and a stop
        // moved all show live and land in the file.
        respond(
            &state,
            &Method::Post,
            "/api/tuning?manual=1&temperament=meantone&a4=415",
        );
        respond(&state, &Method::Post, "/api/organ/coupler?idx=0&keep=0");
        let (stop, stop_name, target) = {
            let state = state.lock().expect("state poisoned");
            let Some(console) = state.console() else {
                unreachable!()
            };
            let (id, name, _, from, _) = console.stop_states()[0];
            (id.0, name.to_string(), if from == 0 { 1 } else { 0 })
        };
        respond(
            &state,
            &Method::Post,
            &format!("/api/organ/move?stop={stop}&manual={target}"),
        );
        let body = state_json(&state);
        assert!(
            body.contains(
                "\"manual_tuning\":[{\"idx\":1,\"temperament\":\"meantone4\",\"edo\":12,\"reference\":{\"key\":69,\"hz\":415}"
            ),
            "own tuning shows: {body}"
        );
        assert!(body.contains("\"hidden\":true"), "picked-off coupler shows");
        let saved = aristide_formats::instrument::load(&path).expect("reloads");
        assert_eq!(
            saved.manual_tuning,
            [aristide_formats::instrument::ManualTuningDef {
                manual: 1,
                temperament: Some("meantone4".into()),
                edo: None,
                reference_key: Some(aristide_formats::sidecar::KeySpec::Name("A4".into())),
                reference_hz: Some(415.0),
                transpose: Some(0),
                scale: None,
                keymap: None,
                pipes: None,
                temperament_root: None,
                offsets: None,
                offset_cents: None,
                period: None,
                steps: None,
                start_key: None,
            }]
        );
        assert_eq!(saved.sidecar.couplers.drop.len(), 1);
        // Ids renumber on reload; the stop's name is its identity here.
        let _ = stop;
        let moved = saved
            .organ
            .stops
            .iter()
            .find(|s| s.name == stop_name)
            .expect("moved stop reloads");
        assert_eq!(
            moved.manual, saved.organ.manuals[target].id,
            "the move replays from the file"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// Every tuning scope over one endpoint: a set by alias, a stop by
    /// pin or own tuning, a rank within a stop — each live in the
    /// snapshot (the stop reporting what it resolves to) and in the
    /// file, and each undone the same way.
    #[test]
    fn sets_stops_and_ranks_tune_apart_over_the_api() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let (stop, rank, other) = {
            let mut state = state.lock().expect("state poisoned");
            let names: Vec<String> = state.manual_names();
            state.setup.sources = vec![("Demo".into(), demo.clone())];
            state.setup.pulls = names
                .iter()
                .enumerate()
                .map(|(index, name)| (0, name.clone(), index))
                .collect();
            state.setup.implicit = true;
            let Some(console) = state.console() else { unreachable!() };
            let states = console.stop_states();
            let (id, ..) = states[0];
            let (other, ..) = states[1];
            (id, console.stop_ranks(id)[0].0, other)
        };
        let path = std::env::temp_dir().join("aristide-scoped-tuning-api-test.toml");
        let _ = std::fs::remove_file(&path);
        respond(
            &state,
            &Method::Post,
            &format!("/api/organ/save?path={}", path.display().to_string().replace('/', "%2F")),
        );

        // The set: every stop from it follows it.
        let ok = respond(&state, &Method::Post, "/api/tuning?source=s1&temperament=meantone");
        assert_eq!(ok.status_code().0, 200);
        let body = state_json(&state);
        assert!(
            body.contains("\"source_tuning\":[{\"source\":\"s1\",\"temperament\":\"meantone4\""),
            "set tuning shows: {body}"
        );
        assert!(
            stop_entry(&body, stop)["tuning"] == serde_json::json!({"scope": "source", "follow": "auto"}),
            "a stop resolves to its set: {body}"
        );
        let bad = respond(&state, &Method::Post, "/api/tuning?source=nowhere&temperament=equal");
        assert_eq!(bad.status_code().0, 400);

        // A pin past the set, an own tuning, a rank of its own.
        respond(&state, &Method::Post, &format!("/api/tuning?stop={}&follow=organ", stop.0));
        let body = state_json(&state);
        assert!(
            stop_entry(&body, stop)["tuning"] == serde_json::json!({"scope": "organ", "follow": "organ"}),
            "pinned: {body}"
        );
        assert!(
            body.contains(&format!("\"stop_tuning\":[{{\"stop\":{},\"follow\":\"organ\"}}]", stop.0)),
            "the pin is listed: {body}"
        );
        respond(
            &state,
            &Method::Post,
            &format!("/api/tuning?stop={}&follow=own&temperament=pythagorean", stop.0),
        );
        let body = state_json(&state);
        assert!(stop_entry(&body, stop)["tuning"] == serde_json::json!({"scope": "stop", "follow": "own"}), "{body}");
        assert!(
            body.contains(&format!(
                "\"stop_tuning\":[{{\"stop\":{},\"follow\":\"own\",\"temperament\":\"pythagorean\"",
                stop.0
            )),
            "own tuning listed: {body}"
        );
        assert!(
            stop_entry(&body, other)["tuning"]["scope"] == "source",
            "the other stop still follows the set: {body}"
        );
        respond(
            &state,
            &Method::Post,
            &format!("/api/tuning?stop={}&rank={}&temperament=werckmeister", other.0, {
                let state = state.lock().expect("state poisoned");
                let Some(console) = state.console() else { unreachable!() };
                console.stop_ranks(other)[0].0.0
            }),
        );
        let body = state_json(&state);
        assert!(
            body.contains(&format!("\"rank_tuning\":[{{\"stop\":{},\"rank\":", other.0)),
            "rank tuning listed: {body}"
        );
        assert!(body.contains("\"own\":true}"), "the rank is marked: {body}");
        let bad = respond(&state, &Method::Post, &format!("/api/tuning?stop={}&follow=sideways", stop.0));
        assert_eq!(bad.status_code().0, 400);

        // All of it in the file.
        let saved = aristide_formats::instrument::load(&path).expect("reloads");
        assert_eq!(
            saved.source_tuning.get("s1").and_then(|t| t.temperament.as_deref()),
            Some("meantone4")
        );
        assert_eq!(saved.sidecar.tuning.stops.len(), 2, "{:?}", saved.sidecar.tuning.stops);
        assert!(saved.sidecar.tuning.stops.iter().any(|row| row.rank.is_some()));
        let reloaded = crate::load::prepare(std::slice::from_ref(&path), &[], 48_000.0, &|_| {})
            .expect("the scoped file loads");
        assert!(reloaded.console.source_tuning("s1").is_some());
        assert_eq!(reloaded.console.stop_tunings().len(), 1);
        assert_eq!(reloaded.console.rank_tunings().len(), 1);

        // And undone: follow=auto, reset=1 on the rank, follow=organ on
        // the set.
        respond(&state, &Method::Post, &format!("/api/tuning?stop={}&follow=auto", stop.0));
        respond(&state, &Method::Post, &format!("/api/tuning?stop={}&rank={}&reset=1", other.0, rank.0));
        let _ = rank;
        respond(&state, &Method::Post, "/api/tuning?source=s1&follow=organ");
        let body = state_json(&state);
        assert!(!body.contains("\"source_tuning\""), "{body}");
        assert!(!body.contains("\"stop_tuning\""), "{body}");
        assert!(stop_entry(&body, stop)["tuning"] == serde_json::json!({"scope": "organ", "follow": "auto"}));
        let saved = aristide_formats::instrument::load(&path).expect("reloads");
        assert!(saved.source_tuning.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    /// Three settings the console commits without naming a manual.
    /// Instrument-wide tuning always writes through — those are field
    /// commits, not slider drags; reverb wet and noises only write when
    /// asked with `persist=1`, and are otherwise live-only exactly as
    /// before. Reverb also proves the "no [reverb] table, no write"
    /// rule at the endpoint, not just the writer: the demo set's own
    /// sidecar keeps reverb off, so its saved file never grows one.
    #[test]
    fn a_division_owns_its_scale_and_follows_the_pitch() {
        let Some(state) = demo_state() else { return };
        let path = std::env::temp_dir().join("aristide-split-tuning-endpoint-test.toml");
        let _ = std::fs::remove_file(&path);
        {
            let mut state = state.lock().expect("state poisoned");
            let names: Vec<String> = state.manual_names();
            state.setup.sources = vec![(
                "Demo".into(),
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../testsets/grandorgue-demo/demo.organ"),
            )];
            state.setup.pulls = names
                .iter()
                .enumerate()
                .map(|(index, name)| (0, name.clone(), index))
                .collect();
            state.setup.implicit = true;
        }
        respond(
            &state,
            &Method::Post,
            &format!("/api/organ/save?path={}", path.display().to_string().replace('/', "%2F")),
        );
        let scopes = || -> serde_json::Value {
            let response = respond(&state, &Method::Get, "/api/tuning");
            assert_eq!(response.status_code().0, 200);
            let mut body = String::new();
            std::io::Read::read_to_string(&mut response.into_reader(), &mut body).expect("reads");
            serde_json::from_str(&body).expect("json")
        };
        let manual = |scopes: &serde_json::Value| scopes["manuals"][1].clone();
        let own = |view: &serde_json::Value| (view["own"]["anchor"].as_bool().unwrap(), view["own"]["scale"].as_bool().unwrap());
        let saved_manual = || {
            aristide_formats::instrument::load(&path)
                .expect("reloads")
                .manual_tuning
                .into_iter()
                .find(|def| def.manual == 1)
        };

        respond(&state, &Method::Post, "/api/tuning?manual=1&temperament=meantone4&root=D");
        let view = manual(&scopes());
        assert_eq!(own(&view), (false, true), "naming a temperament owns the scale only");
        assert_eq!(view["tuning"]["temperament"], "meantone4");
        assert_eq!(view["tuning"]["root"], 2);
        let def = saved_manual().expect("the division is written");
        assert_eq!(def.temperament.as_deref(), Some("meantone4"));
        assert_eq!(def.temperament_root.as_deref(), Some("D"));
        assert_eq!((def.reference_key.as_ref(), def.reference_hz), (None, None), "the pitch is left to follow");

        respond(&state, &Method::Post, "/api/tuning?reference_hz=415");
        let view = manual(&scopes());
        assert_eq!(view["tuning"]["reference"]["hz"], 415.0, "the division follows the instrument's pitch");
        assert_eq!(view["tuning"]["temperament"], "meantone4");

        respond(&state, &Method::Post, "/api/tuning?manual=1&own=anchor");
        assert_eq!(own(&manual(&scopes())), (true, true));
        assert_eq!(saved_manual().expect("written").reference_hz, Some(415.0));
        respond(&state, &Method::Post, "/api/tuning?reference_hz=440");
        assert_eq!(manual(&scopes())["tuning"]["reference"]["hz"], 415.0, "an owned pitch stays");

        respond(&state, &Method::Post, "/api/tuning?manual=1&follow=anchor");
        let view = manual(&scopes());
        assert_eq!(own(&view), (false, true));
        assert_eq!(view["tuning"]["reference"]["hz"], 440.0);
        respond(&state, &Method::Post, "/api/tuning?manual=1&follow=scale");
        let view = manual(&scopes());
        assert_eq!(own(&view), (false, false), "owning neither half follows the instrument");
        assert!(saved_manual().is_none(), "and leaves nothing in the file");
        let response = respond(&state, &Method::Post, "/api/tuning?manual=1&own=everything");
        assert_eq!(response.status_code().0, 400);

        respond(&state, &Method::Post, "/api/tuning?manual=1&steps=0,137,311&period=none&start_key=69");
        let view = manual(&scopes());
        assert_eq!(view["tuning"]["system"], "steps", "{view}");
        assert!(view["tuning"]["period"].is_null(), "no repetition: {view}");
        respond(&state, &Method::Post, "/api/tuning?manual=1&edo=12&period=1901.955");
        let view = manual(&scopes());
        assert_eq!(view["tuning"]["system"], "equal", "twelve steps to a 3:1 are a division: {view}");
        respond(&state, &Method::Post, "/api/tuning?manual=1&temperament=vallotti");
        let view = manual(&scopes());
        assert_eq!((view["tuning"]["system"].as_str(), view["tuning"]["period"].as_f64()), (Some("temperament"), Some(1200.0)));
        respond(&state, &Method::Post, "/api/tuning?manual=1&follow=scale");

        let stop = scopes()["stops"][0]["id"].as_u64().expect("a stop");
        respond(&state, &Method::Post, &format!("/api/tuning?stop={stop}&offset_cents=5"));
        let view = scopes()["stops"][0].clone();
        assert_eq!(own(&view), (true, false), "a fine offset owns the pitch only");
        assert_eq!(view["scope"], "stop");
        assert_eq!(view["tuning"]["offset_cents"], 5.0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn tuning_reverb_and_noises_persist_when_the_organ_has_a_file() {
        let Some(state) = demo_state() else { return };
        let path = std::env::temp_dir().join("aristide-instrument-settings-endpoint-test.toml");
        let _ = std::fs::remove_file(&path);
        {
            let mut state = state.lock().expect("state poisoned");
            let names: Vec<String> = state.manual_names();
            state.setup.sources = vec![(
                "Demo".into(),
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../testsets/grandorgue-demo/demo.organ"),
            )];
            state.setup.pulls = names
                .iter()
                .enumerate()
                .map(|(index, name)| (0, name.clone(), index))
                .collect();
            state.setup.implicit = true;
        }
        respond(
            &state,
            &Method::Post,
            &format!(
                "/api/organ/save?path={}",
                path.display().to_string().replace('/', "%2F")
            ),
        );

        // Whole-instrument tuning: no persist flag exists for it, and
        // none is needed — every successful commit lands in the file.
        respond(&state, &Method::Post, "/api/tuning?temperament=meantone&a4=415");
        assert!(
            state_json(&state).contains(
                "\"tuning\":{\"temperament\":\"meantone4\",\"edo\":12,\"reference\":{\"key\":69,\"hz\":415}"
            ),
            "live tuning shows: {}",
            state_json(&state)
        );
        let saved = aristide_formats::instrument::load(&path).expect("reloads");
        assert_eq!(saved.sidecar.tuning.temperament, "meantone4");
        assert_eq!(saved.sidecar.tuning.reference_hz, Some(415.0));
        assert_eq!(saved.sidecar.tuning.reference_key.midi_note(), Some(69));

        // The anchor may name any key: middle C at 256 Hz lands live
        // and in the file as the pair it is.
        respond(
            &state,
            &Method::Post,
            "/api/tuning?reference_key=C4&reference_hz=256",
        );
        assert!(
            state_json(&state).contains("\"reference\":{\"key\":60,\"hz\":256}"),
            "{}",
            state_json(&state)
        );
        let saved = aristide_formats::instrument::load(&path).expect("reloads");
        assert_eq!(saved.sidecar.tuning.reference_key.midi_note(), Some(60));
        assert_eq!(saved.sidecar.tuning.reference_hz, Some(256.0));
        let text = std::fs::read_to_string(&path).expect("reads");
        assert!(text.contains("reference_key = \"C4\""), "{text}");
        assert!(!text.contains("a4_hz"), "old spelling must not linger: {text}");
        let response = respond(&state, &Method::Post, "/api/tuning?reference_key=H9");
        assert_eq!(response.status_code().0, 400, "a non-key is refused");

        // Reverb without persist=1 stays live-only.
        respond(&state, &Method::Post, "/api/reverb?wet=0.6");
        assert!(state_json(&state).contains("\"reverb\":0.6"));
        let saved = aristide_formats::instrument::load(&path).expect("reloads");
        assert_eq!(saved.sidecar.reverb.wet, 0.25, "unpersisted, the default stands");

        // With persist=1, the demo set's sidecar declares no [reverb]
        // (it is recorded wet already), so the file grows none either —
        // wet has nothing to mean without an impulse response.
        respond(&state, &Method::Post, "/api/reverb?wet=0.7&persist=1");
        let text = std::fs::read_to_string(&path).expect("reads");
        assert!(!text.contains("[reverb]"), "no ir, so persist writes nothing: {text}");

        // Noises without persist=1 stays live-only; with it, the file
        // gains a [noises] table (there was none before — the demo set
        // is silent on the point, so the loader's defaults applied).
        respond(&state, &Method::Post, "/api/noises?on=0&vol=0.3");
        assert!(state_json(&state).contains("\"noises\":{\"on\":false,\"vol\":0.3}"));
        let saved = aristide_formats::instrument::load(&path).expect("reloads");
        assert!(saved.sidecar.noises.enabled, "unpersisted, the default stands");

        respond(&state, &Method::Post, "/api/noises?on=0&vol=0.3&persist=1");
        let saved = aristide_formats::instrument::load(&path).expect("reloads");
        assert!(!saved.sidecar.noises.enabled);
        // The query parses as f32; persisted as f64, only that much
        // precision survives.
        assert_eq!(saved.sidecar.noises.volume, 0.3_f32 as f64);

        assert!(state_json(&state).contains(r#""sample_end_fade":true"#));
        let invalid = respond(&state, &Method::Post, "/api/sample_end_fade?on=no");
        assert_eq!(invalid.status_code().0, 400);
        respond(&state, &Method::Post, "/api/sample_end_fade?on=0");
        assert!(state_json(&state).contains(r#""sample_end_fade":false"#));
        let saved = aristide_formats::instrument::load(&path).expect("reloads");
        assert_eq!(saved.sidecar.sample_end_fade, Some(false));
        assert!(!saved.sidecar.noises.enabled);
        respond(&state, &Method::Post, "/api/sample_end_fade?on=1");
        let saved = aristide_formats::instrument::load(&path).expect("reloads");
        assert_eq!(saved.sidecar.sample_end_fade, None);
        assert!(state_json(&state).contains(r#""sample_end_fade":true"#));

        // Mid-rebuild, the whole-instrument write refuses rather than
        // race the file the rebuild is about to replace.
        state.lock().expect("state poisoned").loading = Some("rebuilding…".into());
        let response = respond(&state, &Method::Post, "/api/tuning?a4=430");
        assert_eq!(response.status_code().0, 400, "refuses while loading");
        state.lock().expect("state poisoned").loading = None;

        let _ = std::fs::remove_file(&path);
    }

    /// The equal-division, steps and Scala systems are mutually
    /// exclusive, `period=` means different things for each, and a
    /// reference key outside a non-repeating steps collection is
    /// refused.
    #[test]
    fn equal_division_and_steps_systems_via_the_api() {
        let Some(state) = demo_state() else { return };

        // 13 steps to a 3:1 tritave: an arbitrary period, not an
        // octave, and the snapshot reports it as the "equal" system.
        respond(
            &state,
            &Method::Post,
            "/api/tuning?edo=13&period=1901.955&reference_key=C4&reference_hz=256",
        );
        let body = state_json(&state);
        assert!(body.contains("\"system\":\"equal\""), "{body}");
        assert!(body.contains("\"period\":1901.955"), "{body}");
        assert!(body.contains("\"steps\":[0.0"), "the equal ladder is resolved: {body}");

        // An inline steps collection replaces it, and start_key names
        // middle C.
        respond(&state, &Method::Post, "/api/tuning?steps=0,150,350&start_key=C4");
        let body = state_json(&state);
        assert!(body.contains("\"system\":\"steps\""), "{body}");
        assert!(body.contains("\"steps\":[0.0,150.0,350.0]"), "{body}");
        assert!(body.contains("\"start_key\":60"), "{body}");
        assert!(body.contains("\"period\":null"), "no repetition named yet: {body}");

        // A repeat interval names it, and "none" clears it again.
        respond(&state, &Method::Post, "/api/tuning?period=1200");
        assert!(state_json(&state).contains("\"period\":1200.0"));
        respond(&state, &Method::Post, "/api/tuning?period=none");
        assert!(state_json(&state).contains("\"period\":null"));

        // A reference key past the last step of a non-repeating
        // collection is refused outright (the collection has 3
        // steps, keys 60..62; E4 = 64 is past it).
        let response = respond(&state, &Method::Post, "/api/tuning?reference_key=E4");
        assert_eq!(response.status_code().0, 400);

        // Naming a temperament leaves the steps collection.
        respond(&state, &Method::Post, "/api/tuning?temperament=equal");
        let body = state_json(&state);
        assert!(body.contains("\"system\":\"temperament\""), "{body}");
        assert!(!body.contains("\"steps\":["), "{body}");

        // An unknown temperament name 400s instead of being ignored.
        let response = respond(&state, &Method::Post, "/api/tuning?temperament=nonsense");
        assert_eq!(response.status_code().0, 400);
    }

    #[test]
    fn api_toggles_stops_and_tremulant() {
        let Some(state) = demo_state() else { return };

        let body = state_json(&state);
        assert!(body.contains("Montre 8'"), "state lists stops: {body}");
        assert!(body.contains("\"tremulant\":false"));

        // Draw stop 1, verify, retire it again.
        respond(&state, &Method::Post, "/api/stop?id=1&on=1");
        assert_eq!(stop_entry(&state_json(&state), aristide_model::StopId(1))["on"], true);
        respond(&state, &Method::Post, "/api/stop?id=1&on=0");
        assert_eq!(stop_entry(&state_json(&state), aristide_model::StopId(1))["on"], false);

        respond(&state, &Method::Post, "/api/trem?on=1");
        assert!(state_json(&state).contains("\"tremulant\":true"));

        respond(&state, &Method::Post, "/api/gain?v=0.5");
        assert!(state_json(&state).contains("\"gain\":0.5"));
    }

    #[test]
    fn general_cancel_clears_stops_and_couplers() {
        let Some(state) = demo_state() else { return };

        // Registration = the stops and couplers arrays, which come
        // first in the snapshot; "noises" carries its own "on" flag.
        let registration = |body: &str| -> String {
            body[..body.find("\"manuals\"").expect("manuals follow")].to_string()
        };

        respond(&state, &Method::Post, "/api/stop?id=1&on=1");
        respond(&state, &Method::Post, "/api/stop?id=16&on=1");
        respond(&state, &Method::Post, "/api/coupler?idx=0&on=1");
        let drawn = registration(&state_json(&state));
        assert_eq!(drawn.matches("\"on\":true").count(), 3, "two stops + a coupler");

        respond(&state, &Method::Post, "/api/cancel");
        let cancelled = registration(&state_json(&state));
        assert!(
            !cancelled.contains("\"on\":true"),
            "cancel left something drawn: {cancelled}"
        );
    }

    /// The combination action over HTTP, and the shape the piston rail
    /// reads it in: every endpoint is the on-screen twin of a binding
    /// action, and the snapshot says where the stepper and the pedal
    /// stand without the console having to guess.
    #[test]
    fn the_combination_endpoints_move_the_console_and_ride_the_snapshot() {
        let Some(state) = demo_state() else { return };
        let stage = |body: &str, field: &str| -> i64 {
            body.split(&format!("\"{field}\":"))
                .nth(1)
                .and_then(|rest| rest.split(&[',', '}'][..]).next())
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or_else(|| panic!("{field} in the snapshot: {body}"))
        };

        // Set arms; the general press that follows stores and disarms.
        respond(&state, &Method::Post, "/api/stop?id=1&on=1");
        respond(&state, &Method::Post, "/api/setter?on=1");
        assert!(state_json(&state).contains("\"setter\":true"));
        respond(&state, &Method::Post, "/api/general?n=2");
        let body = state_json(&state);
        assert!(body.contains("\"setter\":false"), "storing disarmed: {body}");
        assert!(body.contains("\"generals\":[2]"), "slot 2 has something in it: {body}");

        assert!(body.contains("\"matching_generals\":[2]"));
        respond(&state, &Method::Post, "/api/cancel");
        assert!(state_json(&state).contains("\"matching_generals\":[]"));
        respond(&state, &Method::Post, "/api/general?n=2");
        assert!(state_json(&state).contains("\"matching_generals\":[2]"));
        assert!(
            state_json(&state)[..state_json(&state).find("\"manuals\"").expect("manuals")]
                .contains("\"on\":true"),
            "the general recalled its registration"
        );

        // Play recalls explicitly: an armed MIDI setter must not turn a
        // screen press into an invisible write to the organ file.
        respond(&state, &Method::Post, "/api/cancel");
        respond(&state, &Method::Post, "/api/setter?on=1");
        respond(&state, &Method::Post, "/api/general?n=2&recall=1");
        assert!(state_json(&state).contains("\"matching_generals\":[2]"));
        assert!(state_json(&state).contains("\"setter\":true"));
        respond(&state, &Method::Post, "/api/setter?on=0");

        // The stepper: a frame is stored, walked to and counted.
        respond(&state, &Method::Post, "/api/stepper?store=1");
        respond(&state, &Method::Post, "/api/stepper?insert=1");
        let body = state_json(&state);
        assert_eq!(stage(&body, "frames"), 2, "two frames: {body}");
        assert_eq!(stage(&body, "frame"), 2, "standing on the new one");
        respond(&state, &Method::Post, "/api/stepper?go=prev");
        assert_eq!(stage(&state_json(&state), "frame"), 1);

        // The crescendo: a stage stored, the pedal moved onto it, the
        // overlay visible as `cres` without the hand having drawn it.
        respond(&state, &Method::Post, "/api/cancel");
        respond(&state, &Method::Post, "/api/stop?id=16&on=1");
        respond(&state, &Method::Post, "/api/crescendo?stage=1&store=1");
        respond(&state, &Method::Post, "/api/cancel");
        let body = state_json(&state);
        assert_eq!(stage(&body, "crescendo"), 0, "the pedal starts at the heel");
        assert_eq!(stage(&body, "crescendo_stages"), 32, "GO's own count");
        respond(&state, &Method::Post, "/api/crescendo?stage=1");
        let body = state_json(&state);
        assert!(body.contains("\"cres\":true"), "the overlay rides the stop: {body}");
        assert!(body.contains("\"hand\":false"), "…as the pedal's doing, not the hand's");
        respond(&state, &Method::Post, "/api/crescendo?stage=0");
        let body = state_json(&state);
        assert!(!body.contains("\"cres\":true"), "back to the heel: {body}");
        assert!(!body.contains("\"hand\":false"), "and no stop is out of step");
    }

    #[test]
    fn ui_notes_play_and_state_reports_held_keys() {
        let Some(state) = demo_state() else { return };

        let body = state_json(&state);
        assert!(body.contains("\"manuals\":["), "manuals listed: {body}");
        assert!(body.contains("\"organ\":"), "organ name present: {body}");
        assert!(body.contains("\"first_key\":"), "keyboard compass present");

        // Draw Montre 8' (id 16, First Manual) and press middle C
        // through the API — the state must show the key held.
        respond(&state, &Method::Post, "/api/stop?id=16&on=1");
        respond(&state, &Method::Post, "/api/note?manual=1&key=60&on=1");
        assert!(
            state_json(&state).contains("\"held\":[60]"),
            "pressed key reported held: {}",
            state_json(&state)
        );
        respond(&state, &Method::Post, "/api/note?manual=1&key=60&on=0");
        assert!(!state_json(&state).contains("\"held\":[60]"));

        // Panic silences everything sounding.
        respond(&state, &Method::Post, "/api/note?manual=1&key=62&on=1");
        assert!(state_json(&state).contains("\"held\":[62]"));
        respond(&state, &Method::Post, "/api/panic");
        assert!(!state_json(&state).contains("\"held\":[62]"));

        respond(&state, &Method::Post, "/api/note?manual=9&key=60&on=1");
        assert!(!state_json(&state).contains("\"held\":[60]"), "bad manual ignored");
    }

    #[test]
    fn midi_assignments_survive_the_api() {
        let Some(state) = demo_state() else { return };

        let body = state_json(&state);
        assert!(
            body.contains(
                "\"midi\":{\"ports\":[{\"id\":0,\"name\":\"Computer keyboard\",\"virtual\":true}]"
            ),
            "no MIDI on a test rig, but the computer keyboard is always \
             assignable: {body}"
        );
        // Demo set: First Manual, Second Manual, Pedal — every one of
        // them listed, every one of them empty.
        assert!(
            body.contains("{\"idx\":1,\"name\":\"First Manual\",\"inputs\":[],\"native\":[36,96]}"),
            "manuals listed with nothing assigned: {body}"
        );
        assert!(!body.contains("\"learning\""), "not listening yet");

        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=2&slot=0&device=Test%20Keyboard&ch=4",
        );
        let body = state_json(&state);
        assert!(
            body.contains(
                "{\"slot\":0,\"device\":\"Test Keyboard\",\"channel\":4,\"connected\":false,\"low\":null,\"high\":null,\"transpose\":0,\"bend\":null,\"map\":null}"
            ),
            "assigned by name, honest that it isn't plugged in, and no \
             compass measured yet: {body}"
        );

        // No channel given falls back to what the set suggests for that
        // manual (Second Manual speaks on channel 2 in the demo sidecar).
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=2&slot=0&device=Test%20Keyboard",
        );
        assert!(state_json(&state).contains("\"channel\":2"));
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=2&slot=0&device=Test%20Keyboard&ch=any",
        );
        assert!(state_json(&state).contains("\"channel\":null"));

        // A slot past the end adds an input: two keyboards, one manual.
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=2&slot=9&device=Second%20Keyboard&ch=2",
        );
        assert!(state_json(&state).contains("\"slot\":1,\"device\":\"Second Keyboard\""));

        // A learned keyboard width rides along on the binding.
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=2&slot=0&device=Test%20Keyboard&low=31&high=101",
        );
        assert!(state_json(&state).contains("\"low\":31,\"high\":101"));

        // A keyboard that should sound below what it sends: C2–C7 keys
        // playing G1–G6 is transpose −5, set right on the binding.
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=2&slot=0&device=Test%20Keyboard&transpose=-5",
        );
        let body = state_json(&state);
        assert!(
            body.contains("\"low\":31,\"high\":101,\"transpose\":-5"),
            "the shift is set and the learned compass survives it: {body}"
        );
        // Not sending it keeps it, like low/high; out-of-range clamps
        // to the octave actions' own ±36 bound.
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=2&slot=0&device=Test%20Keyboard&ch=any",
        );
        assert!(state_json(&state).contains("\"transpose\":-5"));
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=2&slot=0&device=Test%20Keyboard&transpose=99",
        );
        assert!(state_json(&state).contains("\"transpose\":36"));
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=2&slot=0&device=Test%20Keyboard&transpose=0",
        );
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=2&slot=0&device=Test%20Keyboard&low=set&high=set",
        );
        assert!(
            state_json(&state).contains("\"low\":null,\"high\":null"),
            "\"set\" gives the manual back the compass its set declares"
        );

        respond(&state, &Method::Post, "/api/midi/unbind?manual=2&slot=0");
        let body = state_json(&state);
        assert!(
            body.contains("{\"slot\":0,\"device\":\"Second Keyboard\",\"channel\":2"),
            "removing the first input renumbers the rest: {body}"
        );
        respond(&state, &Method::Post, "/api/midi/unbind?manual=2&slot=0");
        assert!(state_json(&state).contains("\"name\":\"Second Manual\",\"inputs\":[],\"native\":"));

        // A manual this organ hasn't got is refused, not clamped.
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=9&slot=0&device=Test%20Keyboard",
        );
        respond(&state, &Method::Post, "/api/midi/unbind?manual=9&slot=0");

        // Auto-detect is a mode the snapshot reports, so the dialog can
        // show which row is waiting.
        respond(&state, &Method::Post, "/api/midi/learn?manual=1&slot=0");
        assert!(state_json(&state).contains(
            "\"learning\":{\"manual\":1,\"slot\":0,\"step\":\"low\"}"
        ));
        respond(&state, &Method::Post, "/api/midi/learn");
        assert!(!state_json(&state).contains("\"learning\""), "cancelled");
        respond(&state, &Method::Post, "/api/midi/learn?manual=9&slot=0");
        assert!(!state_json(&state).contains("\"learning\""), "no such manual");
    }

    /// Every field a console reads sits where it says it does, and the
    /// whole thing is valid JSON — the snapshot is hand-written, so
    /// nothing else checks that.
    #[test]
    fn the_snapshot_is_well_formed() {
        let Some(state) = demo_state() else { return };
        respond(&state, &Method::Post, "/api/control/bind?slot=0&action=panic");
        let body = state_json(&state);
        let value: serde_json::Value = serde_json::from_str(&body).expect("valid JSON");
        for field in [
            "stops", "couplers", "manuals", "midi", "controls", "actions",
            "tuning", "enclosures", "noises", "coupler_repitch",
        ] {
            assert!(value.get(field).is_some(), "{field} missing: {body}");
        }
        // The keyboard object appears only once the player assigns it —
        // through the same bind call as any MIDI device.
        assert!(
            value.get("keyboard").is_none(),
            "an unassigned computer keyboard is absent, not defaulted: {body}"
        );
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=1&slot=0&device=Computer%20keyboard",
        );
        let assigned: serde_json::Value =
            serde_json::from_str(&state_json(&state)).expect("valid JSON");
        assert_eq!(assigned["keyboard"]["manual"], 1);
        assert!(value["midi"]["ports"].is_array());
        assert_eq!(value["controls"][0]["action"], "panic");
    }

    #[test]
    fn bindings_survive_the_api() {
        let Some(state) = demo_state() else { return };

        let body = state_json(&state);
        assert!(body.contains("\"controls\":[]"), "nothing bound yet: {body}");
        assert!(
            body.contains("\"actions\":[\"octave-up\""),
            "the vocabulary a UI offers is published: {body}"
        );
        assert!(
            !body.contains("\"keyboard\":{"),
            "the computer keyboard plays nothing until assigned: {body}"
        );

        // Adding a binding, then teaching it what presses it.
        respond(
            &state,
            &Method::Post,
            "/api/control/bind?slot=0&action=octave-up&device=Test%20Keyboard",
        );
        assert!(state_json(&state).contains("\"trigger\":\"\""), "not taught yet");

        respond(&state, &Method::Post, "/api/control/learn?slot=0");
        assert!(state_json(&state).contains("\"control_learning\":0"));
        respond(&state, &Method::Post, "/api/key?code=Equal&on=1");
        let body = state_json(&state);
        assert!(
            body.contains("\"trigger\":\"key:Equal\"")
                && body.contains("\"device\":\"Computer keyboard\""),
            "the key that was pressed became the trigger: {body}"
        );
        assert!(!body.contains("\"control_learning\""), "and the wait ended");

        // Changing the action leaves the taught trigger alone.
        respond(
            &state,
            &Method::Post,
            "/api/control/bind?slot=0&action=stop%3AMontre%208%27",
        );
        let body = state_json(&state);
        assert!(body.contains("\"action\":\"stop:Montre 8'\""), "{body}");
        assert!(body.contains("\"trigger\":\"key:Equal\""), "{body}");

        // And the binding does what it says, from a computer key.
        respond(&state, &Method::Post, "/api/key?code=Equal&on=1");
        let value: serde_json::Value =
            serde_json::from_str(&state_json(&state)).expect("valid JSON");
        let montre = value["stops"]
            .as_array()
            .expect("stops")
            .iter()
            .find(|stop| stop["id"] == 16)
            .expect("stop 16 exists");
        assert_eq!(montre["name"], "Montre 8'");
        assert_eq!(montre["manual"], "First Manual");
        assert_eq!(montre["on"], true, "the bound key drew the stop it names");

        respond(&state, &Method::Post, "/api/control/unbind?slot=0");
        assert!(state_json(&state).contains("\"controls\":[]"));

        respond(&state, &Method::Post, "/api/control/bind?slot=0&action=nonsense");
        assert!(state_json(&state).contains("\"controls\":[]"), "refused");
    }

    /// The tremulant shape edits live and lands in the snapshot in the
    /// file's vocabulary (Hz, cents); a wave tremulant refuses — its
    /// undulation is recorded in the samples.
    #[test]
    fn tremulant_shape_edits_live() {
        let Some(state) = demo_state() else { return };
        let shaped = respond(
            &state,
            &Method::Post,
            "/api/trem/params?rate=3.5&depth=15&ramp=1.2&wobble=6",
        );
        assert_eq!(shaped.status_code().0, 200);
        let body = state_json(&state);
        assert!(
            body.contains("\"rate\":3.5") && body.contains("\"depth\":15.0"),
            "snapshot carries the new shape: {body}"
        );
        {
            let mut state = state.lock().expect("state poisoned");
            assert!(
                (state.trems[0].params.rate_hz - 3.5).abs() < 1e-6,
                "the live control changed"
            );
            state.trems[0].wave = true;
        }
        let refused = respond(&state, &Method::Post, "/api/trem/params?rate=5");
        assert_eq!(refused.status_code().0, 400, "wave tremulants have no shape");
    }

    /// A manual never gets two stops of one name: the organ file finds
    /// stops by manual and name, so removing one would remove both.
    #[test]
    fn a_manual_refuses_a_second_stop_of_one_name() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let dir = std::env::temp_dir().join("aristide-duplicate-name-test");
        let _ = std::fs::remove_dir_all(&dir);
        let organ = aristide_formats::grandorgue::load(&demo).expect("demo parses").organ;
        let canonical = demo.canonicalize().expect("canonicalizes");
        let file = crate::config::create_wrapper_organ(&dir, "Named", &canonical, &organ, None)
            .expect("organ file written");
        state.lock().expect("state").composite_path = Some(file.clone());
        let before = std::fs::read_to_string(&file).expect("reads");

        let pulled = respond(&state, &Method::Post, "/api/organ/pull?from=s1&manual=Pedal&stop=Bourdon%208'&on=Pedal");
        assert_eq!(pulled.status_code().0, 400, "Pedal already has a Bourdon 8'");
        let second = {
            let state = state.lock().expect("state");
            let console = state.console().expect("organ");
            console.stop_states().iter()
                .find(|(_, name, manual, _, _)| *name == "Bourdon 8'" && *manual != "Pedal")
                .map(|(id, ..)| id.0).expect("a Bourdon 8' on a manual")
        };
        let moved = respond(&state, &Method::Post, &format!("/api/organ/move?stop={second}&manual=0"));
        assert_eq!(moved.status_code().0, 400, "nor may one move there");
        assert_eq!(std::fs::read_to_string(&file).expect("reads"), before, "the file is untouched");
    }

    /// A division's stop order is display only: live in the snapshot, kept
    /// in the file, following a rename and a move, and refusing a stale list.
    #[test]
    fn stop_order_is_live_saved_and_follows_edits() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let dir = std::env::temp_dir().join("aristide-stop-order-test");
        let _ = std::fs::remove_dir_all(&dir);
        let organ = aristide_formats::grandorgue::load(&demo).expect("demo parses").organ;
        let canonical = demo.canonicalize().expect("canonicalizes");
        let file = crate::config::create_wrapper_organ(&dir, "Ordered", &canonical, &organ, None)
            .expect("organ file written");
        state.lock().expect("state").composite_path = Some(file.clone());
        let on_manual = |manual: usize| -> Vec<(u32, String)> {
            let body: serde_json::Value = serde_json::from_str(&state_json(&state)).expect("json");
            body["stops"].as_array().expect("stops").iter()
                .filter(|s| s["midx"].as_u64() == Some(manual as u64))
                .map(|s| (s["id"].as_u64().expect("id") as u32, s["name"].as_str().expect("name").to_string()))
                .collect()
        };
        let before = on_manual(1);
        assert!(before.len() > 2);
        let reversed: Vec<String> = before.iter().rev().map(|(id, _)| id.to_string()).collect();
        let reply = respond(&state, &Method::Post, &format!("/api/organ/stop/order?manual=1&stops={}", reversed.join(",")));
        assert_eq!(reply.status_code().0, 200);
        assert!(!state.lock().expect("state").is_loading(), "no rebuild");
        let after = on_manual(1);
        assert_eq!(after, before.iter().rev().cloned().collect::<Vec<_>>());
        let manual_name = state.lock().expect("state").manual_names()[1].clone();
        let saved = aristide_formats::instrument::load(&file).expect("file loads");
        assert_eq!(saved.console_order[&manual_name], after.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>());

        let (top, top_name) = after[0].clone();
        respond(&state, &Method::Post, &format!("/api/organ/stop/rename?stop={top}&name=Renamed"));
        assert_eq!(on_manual(1)[0].1, "Renamed", "a rename keeps its place");

        let partial = respond(&state, &Method::Post, &format!("/api/organ/stop/order?manual=1&stops={top}"));
        assert_eq!(partial.status_code().0, 400, "every stop must be listed");

        let moved = respond(&state, &Method::Post, &format!("/api/organ/move?stop={top}&manual=0"));
        assert_eq!(moved.status_code().0, 200);
        assert!(on_manual(1).iter().all(|(id, _)| *id != top));
        assert!(on_manual(0).iter().any(|(id, _)| *id == top));
        let saved = aristide_formats::instrument::load(&file).expect("file loads");
        assert!(!saved.console_order[&manual_name].iter().any(|n| n == "Renamed" || *n == top_name));
    }

    /// A stop rule lands live and in the organ file, loads back the
    /// same, and resetting it removes the file's row.
    #[test]
    fn stop_rules_are_live_saved_and_reload() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let dir = std::env::temp_dir().join("aristide-rule-test");
        let _ = std::fs::remove_dir_all(&dir);
        let organ = aristide_formats::grandorgue::load(&demo).expect("demo parses").organ;
        let canonical = demo.canonicalize().expect("canonicalizes");
        let file = crate::config::create_wrapper_organ(&dir, "Ruled", &canonical, &organ, None)
            .expect("organ file written");
        state.lock().expect("state").composite_path = Some(file.clone());
        let body_of = |response: Response<std::io::Cursor<Vec<u8>>>| -> serde_json::Value {
            assert_eq!(response.status_code().0, 200);
            let mut body = String::new();
            std::io::Read::read_to_string(&mut response.into_reader(), &mut body).expect("reads");
            serde_json::from_str(&body).expect("json")
        };
        let first = state.lock().expect("state").console().expect("organ").stop_states()[0].0 .0;
        let plain = body_of(respond(&state, &Method::Get, &format!("/api/rule?stop={first}")));
        assert_eq!(plain["custom"], false);
        assert_eq!(plain["events"].as_array().unwrap().len(), 1);
        let other = plain["sources"].as_array().unwrap().iter()
            .find(|s| s["stop"] != first).expect("another stop").clone();

        let rule = serde_json::json!({
            "stamps": [
                { "id": "down", "anchor": "down", "ms": 0.0 },
                { "id": "up", "anchor": "up", "ms": 0.0 },
                { "id": "t1", "anchor": "down", "ms": 50.0 },
            ],
            "events": [
                plain["events"][0],
                { "source": { "stop": other["stop"], "rank": null }, "cents": 1250.0, "level": -3.0, "start": "down", "end": "t1",
                  "played": { "high": 300.0 }, "sounding": { "low": -1200.0, "high": 2400.0 } },
                { "source": { "keyboard": 0 }, "cents": 1200.0, "level": 0.0, "start": "down", "end": null },
            ],
        });
        let encoded: String = url_encode(&rule.to_string());
        let set = body_of(respond(&state, &Method::Post, &format!("/api/organ/rule?stop={first}&rule={encoded}")));
        assert_eq!(set["custom"], true);
        assert_eq!(set["events"][1]["cents"], 1250.0);
        assert_eq!(set["events"][1]["played"], serde_json::json!({ "high": 300.0 }));
        assert_eq!(set["events"][0]["played"], serde_json::Value::Null, "an unlimited event stays unlimited");
        assert_eq!(set["events"][2]["source"], serde_json::json!({ "keyboard": 0 }));
        assert!(!set["keyboards"].as_array().unwrap().is_empty(), "keyboards to press are offered");
        let text = std::fs::read_to_string(&file).expect("reads");
        assert!(text.contains("[[rule]]") && text.contains("[[rule.event]]"), "saved: {text}");

        let prepared = crate::load::prepare_with(&[file.clone()], &[], 48_000.0,
            &crate::config::SamplePrefs::default(), &|_| {}).expect("reloads");
        assert!(prepared.warnings.iter().all(|w| !w.starts_with("rule")), "{:?}", prepared.warnings);
        let name = plain["stop"]["name"].as_str().unwrap().to_string();
        let reloaded = prepared.console.stop_states().iter()
            .find(|(_, n, ..)| *n == name).map(|(id, ..)| *id).expect("same stop");
        assert!(prepared.console.stop_has_rule(reloaded), "the rule came back");
        let event = &prepared.console.stop_rule(reloaded).events[1];
        assert_eq!(event.cents, 1250.0);
        assert_eq!(event.played, Some(aristide_formats::sidecar::PitchWindow { low: None, high: Some(300.0) }));
        assert_eq!(event.sounding, Some(aristide_formats::sidecar::PitchWindow { low: Some(-1200.0), high: Some(2400.0) }));
        let pressed = &prepared.console.stop_rule(reloaded).events[2];
        assert!(matches!(pressed.source, crate::rule::Source::Keyboard(_)), "the keyboard press came back");
        assert_eq!(pressed.cents, 1200.0);

        let bad = respond(&state, &Method::Post, &format!("/api/organ/rule?stop={first}&rule=%7B%7D"));
        assert_eq!(bad.status_code().0, 400);
        let reset = body_of(respond(&state, &Method::Post, &format!("/api/organ/rule?stop={first}&reset=1")));
        assert_eq!(reset["custom"], false);
        let text = std::fs::read_to_string(&file).expect("reads");
        assert!(!text.contains("[[rule]]"), "the row is gone: {text}");
    }

    fn url_encode(text: &str) -> String {
        text.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect()
    }

    /// Route edits land live and in the organ file, stops follow their
    /// division until they own sends, and the file loads back the same.
    #[test]
    fn routing_edits_are_live_saved_and_reload() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let dir = std::env::temp_dir().join("aristide-routing-test");
        let _ = std::fs::remove_dir_all(&dir);
        let organ = aristide_formats::grandorgue::load(&demo).expect("demo parses").organ;
        let canonical = demo.canonicalize().expect("canonicalizes");
        let file = crate::config::create_wrapper_organ(&dir, "Routed", &canonical, &organ, None)
            .expect("organ file written");
        state.lock().expect("state").composite_path = Some(file.clone());

        let routing = |body: String| -> serde_json::Value { serde_json::from_str(&body).expect("json") };
        let body_of = |response: Response<std::io::Cursor<Vec<u8>>>| {
            assert_eq!(response.status_code().0, 200);
            let mut body = String::new();
            std::io::Read::read_to_string(&mut response.into_reader(), &mut body).expect("reads");
            body
        };
        let fresh = respond(&state, &Method::Get, "/api/routing");
        let fresh = routing(body_of(fresh));
        assert_eq!(fresh["speakers"].as_array().unwrap().len(), 1, "Main only");
        assert_eq!(fresh["divisions"][0]["sends"]["Main"], 0.0);
        assert_eq!(fresh["divisions"][0]["own"], false);

        let made = respond(&state, &Method::Post, "/api/speakers?name=Rear&left=3&right=4");
        assert_eq!(made.status_code().0, 200);
        let refused = respond(&state, &Method::Post, "/api/speakers?name=main&left=5&right=6");
        assert_eq!(refused.status_code().0, 400, "Main is fixed");

        let sent = respond(&state, &Method::Post, "/api/routing?manual=0&speakers=Rear&level_db=-6");
        assert_eq!(sent.status_code().0, 200);
        let view = routing(body_of(sent));
        assert_eq!(view["speakers"][1]["name"], "Rear");
        assert_eq!(view["speakers"][1]["available"], false, "a stereo test stream has no 3/4");
        assert_eq!(view["divisions"][0]["own"], true);
        assert_eq!(view["divisions"][0]["sends"]["Main"], 0.0, "the division kept Main");
        assert_eq!(view["divisions"][0]["sends"]["Rear"], -6.0);
        let stop = view["stops"].as_array().unwrap().iter()
            .find(|s| s["midx"] == 0).expect("a stop on the first division").clone();
        assert_eq!(stop["own"], false);
        assert_eq!(stop["sends"]["Rear"], -6.0, "the stop follows its division");

        let id = stop["id"].as_u64().unwrap();
        let off = respond(&state, &Method::Post, &format!("/api/routing?stop={id}&speakers=Main&off=1"));
        let view = routing(body_of(off));
        let owned = view["stops"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap().clone();
        assert_eq!(owned["own"], true);
        assert!(owned["sends"].get("Main").is_none(), "the stop left Main");

        let text = std::fs::read_to_string(&file).expect("reads");
        assert!(text.contains("[[routing.source]]"), "saved: {text}");
        assert!(text.contains("Rear = -6.0"), "with its level: {text}");

        let prepared = crate::load::prepare_with(&[file.clone()], &[], 48_000.0,
            &crate::config::SamplePrefs::default(), &|_| {}).expect("reloads");
        assert_eq!(prepared.routing.divisions[0].as_ref().and_then(|s| s.get("Rear")), Some(&-6.0));
        assert_eq!(prepared.routing.stops.len(), 1, "the stop's own sends came back");
        assert!(prepared.warnings.iter().all(|w| !w.starts_with("routing")), "{:?}", prepared.warnings);

        let replaced = respond(&state, &Method::Post, &format!("/api/routing?stop={id}&sends=Main:-3,Rear:-12"));
        let view = routing(body_of(replaced));
        let exact = view["stops"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap().clone();
        assert_eq!((exact["sends"]["Main"].as_f64(), exact["sends"]["Rear"].as_f64()), (Some(-3.0), Some(-12.0)));
        let nowhere = respond(&state, &Method::Post, &format!("/api/routing?stop={id}&sends="));
        let view = routing(body_of(nowhere));
        let silent = view["stops"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap().clone();
        assert_eq!(silent["sends"], serde_json::json!({}), "routed nowhere");

        let back = respond(&state, &Method::Post, &format!("/api/routing?stop={id}&follow=1"));
        let view = routing(body_of(back));
        let followed = view["stops"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap().clone();
        assert_eq!(followed["own"], false);
        assert_eq!(followed["sends"]["Rear"], -6.0);
        let text = std::fs::read_to_string(&file).expect("reads");
        assert_eq!(text.matches("[[routing.source]]").count(), 1, "the stop's row is gone: {text}");
    }

    /// A sample set's own organ takes the player's settings — wiring,
    /// room, whole-instrument pitch — into its own file, and refuses
    /// every change to the instrument itself with 409: nothing touches
    /// the engine or the file. Saving it under a different name copies
    /// the file, switches to the copy, and from then on instrument
    /// edits land there; the original keeps its mark and its bytes.
    #[test]
    fn an_adopted_organ_takes_settings_and_refuses_instrument_edits() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let dir = std::env::temp_dir().join("aristide-adopted-guard-test");
        let _ = std::fs::remove_dir_all(&dir);
        let organ = aristide_formats::grandorgue::load(&demo).expect("demo parses").organ;
        let canonical = demo.canonicalize().expect("canonicalizes");
        let file = crate::config::create_wrapper_organ(&dir, "Demo", &canonical, &organ, None)
            .expect("inventory written");
        {
            let mut state = state.lock().expect("state");
            state.composite_path = Some(file.clone());
            state.setup.adopted = true;
            state.setup.sources = vec![("Demo".into(), file.clone())];
            state.organ_key = "Demo".into();
        }
        assert!(state_json(&state).contains("\"adopted\":true"));

        // The player's own settings land — live and in the set's file.
        let ok = respond(&state, &Method::Post, "/api/tuning?reference_hz=415");
        assert_eq!(ok.status_code().0, 200, "the whole-instrument pitch is the player's");
        let ok = respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=0&slot=0&device=Computer%20keyboard",
        );
        assert_eq!(ok.status_code().0, 200, "so is the wiring");
        let ok = respond(&state, &Method::Post, "/api/reverb?wet=0.5&persist=1");
        assert_eq!(ok.status_code().0, 200, "and the room");
        let body = state_json(&state);
        assert!(body.contains("\"adopted\":true"), "still the set's own organ: {body}");
        assert!(body.contains("\"hz\":415"), "the pitch changed live: {body}");
        assert!(body.contains("Computer keyboard"), "the binding is live: {body}");
        let text = std::fs::read_to_string(&file).expect("reads");
        assert!(text.contains("415"), "the pitch is written into the set's own file: {text}");
        assert!(text.contains("Computer keyboard"), "so is the binding: {text}");
        assert!(text.contains("0.5"), "and the room: {text}");

        // The instrument itself is refused, whole and untouched.
        let before = text;
        let json_before = state_json(&state);
        let refused = respond(&state, &Method::Post, "/api/tuning?manual=0&reference_hz=430");
        assert_eq!(refused.status_code().0, 409, "a division's own tuning is voicing");
        let refused = respond(&state, &Method::Post, "/api/tuning?stop=0&reference_hz=430");
        assert_eq!(refused.status_code().0, 409, "so is a stop's");
        let refused = respond(&state, &Method::Post, "/api/organ/manual/add?name=Solo");
        assert_eq!(refused.status_code().0, 409, "a structural edit is refused");
        let refused = respond(&state, &Method::Post, "/api/organ/rename?name=Other");
        assert_eq!(refused.status_code().0, 409, "so is renaming the set's own organ");
        let refused = respond(&state, &Method::Post, "/api/trem/params?rate=5");
        assert_eq!(refused.status_code().0, 409, "and reshaping its tremulant");
        let refused =
            respond(&state, &Method::Post, "/api/organ/voicing?stop=16&keys=C2..B2&gain=-4");
        assert_eq!(refused.status_code().0, 409, "voicing a pipe is voicing the set");
        assert_eq!(state_json(&state), json_before, "nothing changed live");
        assert_eq!(std::fs::read_to_string(&file).expect("reads"), before, "nor on disk");
        assert!(state.lock().expect("state").pending_load.is_none(), "no rebuild queued");

        let played = respond(&state, &Method::Post, "/api/stop?id=0&on=1");
        assert_eq!(played.status_code().0, 200, "playing is not a change");
        let live = respond(&state, &Method::Post, "/api/reverb?wet=0.6");
        assert_eq!(live.status_code().0, 200, "a slider mid-drag is not a change either");

        let same = respond(&state, &Method::Post, "/api/organ/save_as?name=Demo");
        assert_eq!(same.status_code().0, 400, "the copy needs a name of its own");
        let saved = respond(&state, &Method::Post, "/api/organ/save_as?name=My%20Demo");
        assert_eq!(saved.status_code().0, 200);
        let body = state_json(&state);
        assert!(body.contains("\"adopted\":false"), "the copy takes edits: {body}");
        assert!(body.contains("\"organ\":\"My Demo\""), "and carries the new name: {body}");
        let copy = state.lock().expect("state").composite_path.clone().expect("a file");
        assert_ne!(copy, file);
        assert_eq!(copy.parent(), file.parent(), "the copy sits beside the original");
        assert_eq!(std::fs::read_to_string(&file).expect("reads"), before, "original untouched");
        {
            let state = state.lock().expect("state");
            assert_eq!(state.organ_key, "My Demo", "wiring is keyed by the new name");
            assert_eq!(state.midi_config.library[0].name, "My Demo", "the library learned it");
            assert_eq!(state.midi_config.last_instrument, vec![copy.clone()],
                "desktop startup must restore the selected copy, not its imported base");
            assert!(!state.setup.adopted);
        }

        let ok = respond(&state, &Method::Post, "/api/tuning?manual=0&reference_hz=430");
        assert_eq!(ok.status_code().0, 200, "instrument edits land on the copy");
        let text = std::fs::read_to_string(&copy).expect("reads");
        assert!(text.contains("430"), "written into the copy: {text}");
        assert_eq!(std::fs::read_to_string(&file).expect("reads"), before, "never the original");
    }

    /// The organ-pane editor endpoints against a real inventory file:
    /// each edit answers 200, writes its line, and queues a rebuild;
    /// bad edits answer 400 with the reason and leave the file alone.
    #[test]
    fn the_editor_endpoints_write_the_file_and_queue_a_reload() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let dir = std::env::temp_dir().join("aristide-editor-endpoints-test");
        let _ = std::fs::remove_dir_all(&dir);
        let organ = aristide_formats::grandorgue::load(&demo).expect("demo parses").organ;
        let canonical = demo.canonicalize().expect("canonicalizes");
        let file =
            crate::config::create_wrapper_organ(&dir, "Editor Test", &canonical, &organ, None)
                .expect("inventory written");
        state.lock().expect("state").composite_path = Some(file.clone());
        // The tests run no main loop; each edit queues a rebuild that
        // must be cleared before the next edit is allowed.
        let settle = |state: &Arc<Mutex<State>>| {
            let mut state = state.lock().expect("state");
            assert!(state.pending_load.is_some(), "a rebuild was queued");
            state.pending_load = None;
            state.loading = None;
        };

        let ok = respond(
            &state,
            &Method::Post,
            "/api/organ/manual/add?name=Solo&low=48&high=84",
        );
        assert_eq!(ok.status_code().0, 200);
        settle(&state);
        let text = std::fs::read_to_string(&file).expect("reads");
        assert!(text.contains("name = \"Solo\""), "the manual was declared: {text}");

        let dup = respond(&state, &Method::Post, "/api/organ/manual/add?name=solo");
        assert_eq!(dup.status_code().0, 400, "duplicate names are refused");

        // A hex layout belongs to microtonal manuals only, and unlike
        // the kind it is a live edit: a reset answers 200 with no
        // rebuild queued — the console redraws from the next snapshot.
        let hex = respond(&state, &Method::Post, "/api/organ/manual/hex?manual=1&right=2");
        assert_eq!(hex.status_code().0, 400, "hand keyboards have no hex field");
        let hex = respond(&state, &Method::Post, "/api/organ/manual/hex?manual=1&reset=1");
        assert_eq!(hex.status_code().0, 200);
        assert!(
            state.lock().expect("state").pending_load.is_none(),
            "a hex edit is live — it must not queue a rebuild"
        );
        let hex = respond(&state, &Method::Post, "/api/organ/manual/hex?manual=99&reset=1");
        assert_eq!(hex.status_code().0, 400, "unknown manuals are refused");

        let renamed = respond(
            &state,
            &Method::Post,
            "/api/organ/manual/rename?manual=1&name=Grand",
        );
        assert_eq!(renamed.status_code().0, 200);
        settle(&state);
        let text = std::fs::read_to_string(&file).expect("reads");
        assert!(text.contains("name = \"Grand\""), "{text}");
        assert!(text.contains("on = \"Grand\""), "its pulls followed: {text}");

        let boxed = respond(&state, &Method::Post, "/api/organ/enclosure/add?name=Box");
        assert_eq!(boxed.status_code().0, 200);
        settle(&state);
        let assigned = respond(
            &state,
            &Method::Post,
            "/api/organ/enclosure/assign?enclosure=Box&stop=16&in=1",
        );
        assert_eq!(assigned.status_code().0, 200);
        settle(&state);
        let text = std::fs::read_to_string(&file).expect("reads");
        assert!(text.contains("[[enclosure]]"), "{text}");
        assert!(text.contains("Montre 8'"), "the stop joined the box by name: {text}");

        let unpulled = respond(&state, &Method::Post, "/api/organ/unpull?stop=16");
        assert_eq!(unpulled.status_code().0, 200);
        settle(&state);
        let def: aristide_formats::instrument::Definition =
            toml::from_str(&std::fs::read_to_string(&file).expect("reads")).expect("parses");
        assert!(
            !def.stops.iter().any(|pull| pull.stop == "Montre 8'"),
            "the pull line is gone: {}",
            std::fs::read_to_string(&file).expect("reads")
        );

        let offerings = respond(&state, &Method::Get, "/api/organ/offerings");
        assert_eq!(offerings.status_code().0, 200);
        use std::io::Read;
        let mut body = String::new();
        offerings
            .into_reader()
            .read_to_string(&mut body)
            .expect("reads");
        assert!(body.contains("\"alias\":\"s1\""), "{body}");
        assert!(
            body.contains("\"name\":\"Montre 8'\",\"pulled\":false"),
            "the unpulled stop is offered again: {body}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Voicing at pipe scope, through the API a voicer (or a curl
    /// line) actually uses: a key span and a single key get rules of
    /// their own, they land live on the pipes already speaking, and
    /// each is one `[[voicing.adjust]]` line under the stop's console
    /// name — separate from the stop's own rule and from each other.
    #[test]
    fn voicing_narrows_to_keys_live_and_in_the_file() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let dir = std::env::temp_dir().join("aristide-pipe-voicing-test");
        let _ = std::fs::remove_dir_all(&dir);
        let organ = aristide_formats::grandorgue::load(&demo).expect("demo parses").organ;
        let canonical = demo.canonicalize().expect("canonicalizes");
        let file = crate::config::create_wrapper_organ(&dir, "Voicing", &canonical, &organ, None)
            .expect("inventory written");
        state.lock().expect("state").composite_path = Some(file.clone());

        // Hold C3 and C4 on the Montre's manual, then voice C3's
        // octave down and C4 alone up.
        assert_eq!(
            respond(&state, &Method::Post, "/api/stop?id=16&on=1").status_code().0,
            200
        );
        for key in [48, 60] {
            assert_eq!(
                respond(&state, &Method::Post, &format!("/api/note?manual=0&key={key}&on=1"))
                    .status_code()
                    .0,
                200
            );
        }

        let ok = respond(
            &state,
            &Method::Post,
            "/api/organ/voicing?stop=16&keys=C3..B3&gain=-6&brightness=-2",
        );
        assert_eq!(ok.status_code().0, 200, "the octave takes a rule");
        assert!(
            state.lock().expect("state").pending_load.is_none(),
            "voicing pipes is live — nothing rebuilds"
        );
        let ok = respond(&state, &Method::Post, "/api/organ/voicing?stop=16&key=C4&gain=3");
        assert_eq!(ok.status_code().0, 200, "and so does one key");
        let ok = respond(&state, &Method::Post, "/api/organ/voicing?stop=16&gain=-1");
        assert_eq!(ok.status_code().0, 200, "no narrowing = the stop's own rule");

        // The snapshot carries all three, the narrowed ones spelled
        // the way the file writes them.
        let value: serde_json::Value =
            serde_json::from_str(&state_json(&state)).expect("valid JSON");
        let montre = value["stops"]
            .as_array()
            .expect("stops")
            .iter()
            .find(|stop| stop["id"] == 16)
            .expect("stop 16")
            .clone();
        assert_eq!(montre["pitch"]["gain"], -1.0, "the stop's own");
        let rules = montre["voicing"].as_array().expect("narrowed rules");
        assert_eq!(rules.len(), 2, "{rules:?}");
        let octave = rules.iter().find(|r| r["label"] == "C3..B3").expect("the octave");
        assert_eq!(octave["gain"], -6.0);
        assert_eq!(octave["brightness"], -2.0);
        assert!(octave["cents"].is_null(), "unsaid, so it follows the stop");
        let one = rules.iter().find(|r| r["label"] == "C4").expect("the key");
        assert_eq!(one["gain"], 3.0);

        let text = std::fs::read_to_string(&file).expect("reads");
        assert_eq!(text.matches("[[voicing.adjust]]").count(), 3, "{text}");
        assert!(text.contains("keys = \"C3..B3\""), "{text}");
        assert!(text.contains("key = \"C4\""), "{text}");
        assert!(text.contains("brightness_db = -2.0"), "{text}");

        // Clearing one leaves the others alone, and a bad span is a
        // 400 with the spelling spelled out.
        assert_eq!(
            respond(&state, &Method::Post, "/api/organ/voicing?stop=16&key=C4&clear=1")
                .status_code()
                .0,
            200
        );
        let text = std::fs::read_to_string(&file).expect("reads");
        assert_eq!(text.matches("[[voicing.adjust]]").count(), 2, "{text}");
        assert!(text.contains("keys = \"C3..B3\""), "the octave survives: {text}");
        let bad = respond(&state, &Method::Post, "/api/organ/voicing?stop=16&keys=H2..Q9");
        assert_eq!(bad.status_code().0, 400);
        let bad = respond(
            &state,
            &Method::Post,
            "/api/organ/voicing?stop=16&keys=C3..B3&rank=Nonexistent",
        );
        assert_eq!(bad.status_code().0, 400, "a rank the stop hasn't got");
    }

    /// The per-stop editors: rename and voicing land live (no rebuild
    /// queued — the label changes now, held keys re-speak now) and in
    /// the file; re-sourcing rewrites the pull and rebuilds. The
    /// snapshot carries provenance and pitch for every stop, which is
    /// what the console's right-click popover shows.
    #[test]
    fn per_stop_endpoints_edit_live_and_structurally() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let dir = std::env::temp_dir().join("aristide-per-stop-endpoints-test");
        let _ = std::fs::remove_dir_all(&dir);
        let organ = aristide_formats::grandorgue::load(&demo).expect("demo parses").organ;
        let canonical = demo.canonicalize().expect("canonicalizes");
        let file =
            crate::config::create_wrapper_organ(&dir, "Stop Editor", &canonical, &organ, None)
                .expect("inventory written");
        state.lock().expect("state").composite_path = Some(file.clone());

        // The snapshot says where every stop came from and how it
        // speaks — Montre 8' is s1's own, an 8' with no trim.
        let value: serde_json::Value =
            serde_json::from_str(&state_json(&state)).expect("valid JSON");
        let montre = value["stops"]
            .as_array()
            .expect("stops")
            .iter()
            .find(|stop| stop["id"] == 16)
            .expect("stop 16 exists")
            .clone();
        assert_eq!(montre["src"]["from"], "s1");
        assert_eq!(montre["src"]["manual"], "First Manual");
        assert_eq!(montre["src"]["stop"], "Montre 8'");
        assert_eq!(montre["pitch"]["own"], false);
        let native = montre["pitch"]["native"].as_f64().expect("a footage");
        assert!((native - 8.0).abs() < 0.5, "an 8' reads as one: {native}");

        // Rename: live — the snapshot changes NOW, nothing rebuilds —
        // and the pull line carries the new label.
        let renamed = respond(
            &state,
            &Method::Post,
            "/api/organ/stop/rename?stop=16&name=Diapason%208",
        );
        assert_eq!(renamed.status_code().0, 200);
        assert!(
            state.lock().expect("state").pending_load.is_none(),
            "a rename is a label — no rebuild"
        );
        assert!(state_json(&state).contains("\"name\":\"Diapason 8\""));
        let text = std::fs::read_to_string(&file).expect("reads");
        assert!(text.contains("rename = \"Diapason 8\""), "{text}");

        // Voicing: live too, echoed in the snapshot, written as the
        // stop's own [[voicing.adjust]] rule under its console name.
        let voiced = respond(
            &state,
            &Method::Post,
            "/api/organ/stop/voice?stop=16&footage=4&cents=2.5&gain=-3",
        );
        assert_eq!(voiced.status_code().0, 200);
        assert!(state.lock().expect("state").pending_load.is_none(), "voicing is live");
        let value: serde_json::Value =
            serde_json::from_str(&state_json(&state)).expect("valid JSON");
        let montre = value["stops"]
            .as_array()
            .expect("stops")
            .iter()
            .find(|stop| stop["id"] == 16)
            .expect("still there")
            .clone();
        assert_eq!(montre["pitch"]["footage"], 4.0);
        assert_eq!(montre["pitch"]["cents"], 2.5);
        assert_eq!(montre["pitch"]["gain"], -3.0);
        assert_eq!(montre["pitch"]["own"], true);
        let text = std::fs::read_to_string(&file).expect("reads");
        assert!(text.contains("[[voicing.adjust]]"), "{text}");
        assert!(text.contains("stops = [\"Diapason 8\"]"), "{text}");
        assert!(text.contains("pitch = 4"), "{text}");

        // A mixture has no single footage to override; cents still do.
        let plein_jeu = value["stops"]
            .as_array()
            .expect("stops")
            .iter()
            .find(|stop| stop["name"] == "Plein jeu III")
            .expect("the mixture")["id"]
            .as_u64()
            .expect("an id");
        assert!(value["stops"]
            .as_array()
            .expect("stops")
            .iter()
            .any(|stop| stop["name"] == "Plein jeu III" && stop["pitch"]["native"].is_null()));
        let refused = respond(
            &state,
            &Method::Post,
            &format!("/api/organ/stop/voice?stop={plein_jeu}&footage=4"),
        );
        assert_eq!(refused.status_code().0, 400, "a mixture refuses footage");
        let ok = respond(
            &state,
            &Method::Post,
            &format!("/api/organ/stop/voice?stop={plein_jeu}&cents=-4"),
        );
        assert_eq!(ok.status_code().0, 200, "cents still tune a mixture");

        // Neutral values take the rule out of the file again.
        let reset = respond(&state, &Method::Post, "/api/organ/stop/voice?stop=16&reset=1");
        assert_eq!(reset.status_code().0, 200);
        let text = std::fs::read_to_string(&file).expect("reads");
        assert!(!text.contains("stops = [\"Diapason 8\"]"), "{text}");

        // Re-sourcing is structural: the pull line now names the other
        // stop, keeps the drawknob's label, and the organ rebuilds.
        let retargeted = respond(
            &state,
            &Method::Post,
            "/api/organ/stop/source?stop=16&from=s1&manual=Second%20Manual&source_stop=Trompette%208%27",
        );
        assert_eq!(retargeted.status_code().0, 200);
        {
            let mut state = state.lock().expect("state");
            assert!(state.pending_load.is_some(), "re-sourcing rebuilds");
            state.pending_load = None;
            state.loading = None;
        }
        let def: aristide_formats::instrument::Definition =
            toml::from_str(&std::fs::read_to_string(&file).expect("reads")).expect("parses");
        let pull = def
            .stops
            .iter()
            .find(|pull| pull.rename.as_deref() == Some("Diapason 8"))
            .expect("the retargeted pull keeps the label");
        assert_eq!(pull.stop, "Trompette 8'");
        assert_eq!(pull.manual.as_deref(), Some("Second Manual"));
        assert!(
            !def.stops.iter().any(|pull| pull.stop == "Montre 8'"),
            "the old pull is gone"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The per-coupler editors: the snapshot carries every coupler's
    /// routes; a rename lands live (the map, since the demo's couplers
    /// are the set's own) with control bindings following; a routes
    /// edit materializes the coupler as this organ's define and
    /// rebuilds; adding defines a new one and duplicate names refuse.
    #[test]
    fn coupler_endpoints_edit_live_and_structurally() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let dir = std::env::temp_dir().join("aristide-coupler-endpoints-test");
        let _ = std::fs::remove_dir_all(&dir);
        let organ = aristide_formats::grandorgue::load(&demo).expect("demo parses").organ;
        let canonical = demo.canonicalize().expect("canonicalizes");
        let file =
            crate::config::create_wrapper_organ(&dir, "Coupler Editor", &canonical, &organ, None)
                .expect("inventory written");
        state.lock().expect("state").composite_path = Some(file.clone());

        // Every coupler's routes ride the snapshot, manuals as indexes.
        let value: serde_json::Value =
            serde_json::from_str(&state_json(&state)).expect("valid JSON");
        let couplers = value["couplers"].as_array().expect("couplers");
        let (idx, ii_i) = couplers
            .iter()
            .enumerate()
            .find(|(_, c)| c["name"] == "II/I")
            .expect("the demo's II/I");
        let route = &ii_i["routes"][0];
        assert_eq!(route["from"], 1, "listens on the first manual's keys");
        assert_eq!(route["to"], 2, "sounds the second manual's stops");
        assert_eq!(route["shift"], 0);

        // A control binding speaks the coupler's name; the rename must
        // carry it along or the button would silently unwire.
        respond(
            &state,
            &Method::Post,
            "/api/control/bind?slot=0&action=coupler%3AII%2FI&device=BCF2000&trigger=cc%2016",
        );
        let renamed = respond(
            &state,
            &Method::Post,
            &format!("/api/organ/coupler/rename?idx={idx}&name=R%C3%A9cit%2FG.O."),
        );
        assert_eq!(renamed.status_code().0, 200);
        assert!(
            state.lock().expect("state").pending_load.is_none(),
            "a coupler rename is a label — no rebuild"
        );
        assert!(state_json(&state).contains("\"name\":\"Récit/G.O.\""));
        // Adoption inventoried the set's couplers as defines, so the
        // rename lands on the define's own name line — no map needed.
        let def: aristide_formats::instrument::Definition =
            toml::from_str(&std::fs::read_to_string(&file).expect("reads")).expect("parses");
        assert!(def.couplers.define.iter().any(|d| d.name == "Récit/G.O."), "renamed in place");
        assert!(def.couplers.rename.is_empty());
        {
            let state = state.lock().expect("state");
            let organ = state.midi_config.organs.get("test organ").expect("wiring");
            assert_eq!(organ.controls[0].action, "coupler:Récit/G.O.");
        }

        // Editing its routes rewrites the define in place — and a
        // rebuild (the materialize path for carried couplers is the
        // config tests' business; an adopted organ's couplers are all
        // defines already).
        let routes = "%5B%7B%22from%22%3A1%2C%22to%22%3A2%2C%22shift%22%3A-12%7D%5D"; // [{"from":1,"to":2,"shift":-12}]
        let edited = respond(
            &state,
            &Method::Post,
            &format!("/api/organ/coupler/routes?idx={idx}&routes={routes}"),
        );
        assert_eq!(edited.status_code().0, 200);
        {
            let mut state = state.lock().expect("state");
            assert!(state.pending_load.is_some(), "a route edit rebuilds");
            state.pending_load = None;
            state.loading = None;
        }
        let def: aristide_formats::instrument::Definition =
            toml::from_str(&std::fs::read_to_string(&file).expect("reads")).expect("parses");
        assert!(def.couplers.drop.is_empty(), "its own define, nothing to drop");
        let own = def
            .couplers
            .define
            .iter()
            .find(|d| d.name == "Récit/G.O.")
            .expect("the edited define");
        assert_eq!(own.routes[0].shift, -12);
        assert_eq!(own.routes.len(), 1);

        // A brand-new coupler appends a define; a taken name refuses.
        let added = respond(
            &state,
            &Method::Post,
            &format!("/api/organ/coupler/add?name=Great%20sub&routes={routes}"),
        );
        assert_eq!(added.status_code().0, 200);
        {
            let mut state = state.lock().expect("state");
            state.pending_load = None;
            state.loading = None;
        }
        let dup = respond(
            &state,
            &Method::Post,
            &format!("/api/organ/coupler/add?name=II%2FP&routes={routes}"),
        );
        assert_eq!(dup.status_code().0, 400, "a console coupler already owns that name");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Coupler links apply live, while deleting a definition reloads the organ.
    #[test]
    fn coupler_links_apply_live_and_removal_reloads() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let dir = std::env::temp_dir().join("aristide-coupler-console-test");
        let _ = std::fs::remove_dir_all(&dir);
        let organ = aristide_formats::grandorgue::load(&demo).expect("demo parses").organ;
        let canonical = demo.canonicalize().expect("canonicalizes");
        let file =
            crate::config::create_wrapper_organ(&dir, "Coupler Console", &canonical, &organ, None)
                .expect("inventory written");
        state.lock().expect("state").composite_path = Some(file.clone());
        let snapshot = || -> serde_json::Value {
            serde_json::from_str(&state_json(&state)).expect("valid JSON")
        };
        let coupler_idx = |value: &serde_json::Value, name: &str| -> u64 {
            value["couplers"]
                .as_array()
                .expect("couplers")
                .iter()
                .find(|c| c["name"] == name)
                .unwrap_or_else(|| panic!("coupler {name}"))["idx"]
                .as_u64()
                .expect("idx")
        };

        let ii_i = coupler_idx(&snapshot(), "II/I");

        // Linking two couplers makes them one action: engaging either
        // engages both, releasing either releases both — live, in the
        // snapshot's `linked`, and in the file's [couplers] link.
        let ii_p = coupler_idx(&snapshot(), "II/P");
        let linked = respond(
            &state,
            &Method::Post,
            &format!("/api/organ/coupler/link?idx={ii_i}&with={ii_p}&on=1"),
        );
        assert_eq!(linked.status_code().0, 200);
        assert!(state.lock().expect("state").pending_load.is_none(), "a link is live");
        let on = |value: &serde_json::Value, idx: u64| -> bool {
            value["couplers"].as_array().expect("couplers")[idx as usize]["on"]
                .as_bool()
                .expect("on")
        };
        respond(&state, &Method::Post, &format!("/api/coupler?idx={ii_i}&on=1"));
        let value = snapshot();
        assert!(on(&value, ii_i) && on(&value, ii_p), "linked couplers move together");
        assert_eq!(value["couplers"].as_array().expect("couplers")[ii_i as usize]["linked"][0], ii_p);
        respond(&state, &Method::Post, &format!("/api/coupler?idx={ii_p}&on=0"));
        let value = snapshot();
        assert!(!on(&value, ii_i) && !on(&value, ii_p), "either rocker releases both");
        let def: aristide_formats::instrument::Definition =
            toml::from_str(&std::fs::read_to_string(&file).expect("reads")).expect("parses");
        assert_eq!(def.couplers.link, [["II/I", "II/P"]]);
        let unlinked = respond(
            &state,
            &Method::Post,
            &format!("/api/organ/coupler/link?idx={ii_i}&with={ii_p}&on=0"),
        );
        assert_eq!(unlinked.status_code().0, 200);
        respond(&state, &Method::Post, &format!("/api/coupler?idx={ii_i}&on=1"));
        let value = snapshot();
        assert!(on(&value, ii_i) && !on(&value, ii_p), "unlinked couplers part ways");

        // Deleting a define rewrites the file — every reference goes
        // with it — and rebuilds.
        let removed = respond(
            &state,
            &Method::Post,
            &format!("/api/organ/coupler/remove?idx={ii_i}"),
        );
        assert_eq!(removed.status_code().0, 200);
        {
            let mut state = state.lock().expect("state");
            assert!(state.pending_load.is_some(), "deleting a define rebuilds");
            state.pending_load = None;
            state.loading = None;
        }
        let def: aristide_formats::instrument::Definition =
            toml::from_str(&std::fs::read_to_string(&file).expect("reads")).expect("parses");
        assert!(!def.couplers.define.iter().any(|d| d.name == "II/I"), "the define is gone");
        assert!(def.console.coupler_keys.is_empty(), "its override went with it");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Couplers reaching for pipes a division hasn't got is off, and
    /// switchable without editing the set.
    #[test]
    fn coupler_repitch_is_off_and_switchable() {
        let Some(state) = demo_state() else { return };
        assert!(state_json(&state).contains("\"coupler_repitch\":false"));
        respond(&state, &Method::Post, "/api/couplers?repitch=1");
        assert!(state_json(&state).contains("\"coupler_repitch\":true"));
        respond(&state, &Method::Post, "/api/couplers");
        assert!(state_json(&state).contains("\"coupler_repitch\":false"));
    }

    /// The computer keyboard is assigned through the same bind and
    /// unbind calls as any MIDI device — there is no separate path.
    #[test]
    fn the_computer_keyboard_binds_like_any_device() {
        let Some(state) = demo_state() else { return };
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=1&slot=0&device=Computer%20keyboard",
        );
        assert!(state_json(&state).contains("\"keyboard\":{\"manual\":1,\"transpose\":0"));

        // The action endpoint shifts it the way a binding would.
        respond(
            &state,
            &Method::Post,
            "/api/action?do=octave-up&device=Computer%20keyboard",
        );
        assert!(
            state_json(&state).contains("\"keyboard\":{\"manual\":1,\"transpose\":12"),
            "the keyboard is shifted, not the division"
        );

        // Picking it in another manual's dropdown is a second job for
        // the same keyboard: nothing moves until the player answers
        // the keep-both / replace / cancel dialog.
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=2&slot=0&device=Computer%20keyboard",
        );
        let body = state_json(&state);
        assert!(
            body.contains("\"conflict\":{\"kind\":\"input\",\"device\":\"Computer keyboard\""),
            "the second manual is asked about, not assumed: {body}"
        );
        assert!(
            body.contains("\"keyboard\":{\"manual\":1,\"transpose\":12"),
            "and until then nothing has changed: {body}"
        );

        // Replace moves it, the shift carried along.
        respond(&state, &Method::Post, "/api/conflict?choice=replace");
        let body = state_json(&state);
        assert!(!body.contains("\"conflict\""), "the question is answered");
        assert!(
            body.contains("\"keyboard\":{\"manual\":2,\"transpose\":12"),
            "replaced means moved, shift and all: {body}"
        );
        assert!(
            body.matches("\"device\":\"Computer keyboard\"").count() == 1,
            "one manual, not two: {body}"
        );

        // Asked again and told to keep both, it plays both manuals.
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=1&slot=0&device=Computer%20keyboard",
        );
        respond(&state, &Method::Post, "/api/conflict?choice=keep");
        let body = state_json(&state);
        assert!(
            body.matches("\"device\":\"Computer keyboard\"").count() == 2,
            "kept means both rows stand: {body}"
        );

        // Removing the rows detaches it, like unplugging any device.
        respond(&state, &Method::Post, "/api/midi/unbind?manual=2&slot=0");
        respond(&state, &Method::Post, "/api/midi/unbind?manual=1&slot=0");
        let body = state_json(&state);
        assert!(
            !body.contains("\"keyboard\":{"),
            "detached, the keyboard plays nothing: {body}"
        );
    }

    #[test]
    fn digital_keyboard_http_learns_and_routes_without_changing_direct_inputs() {
        let Some(state) = demo_state() else { return };
        let post = |url| { respond(&state, &Method::Post, url); };
        let read = || serde_json::from_str::<serde_json::Value>(&state_json(&state)).unwrap();
        post("/api/midi/keyboard_count?count=4");
        assert_eq!(read()["midi"]["keyboard_count"], 4);
        post("/api/midi/learn?keyboard=1&manual=1&detect=1");
        post("/api/key?code=KeyZ&on=1");
        post("/api/key?code=KeyZ&on=0");
        assert_eq!(read()["midi"]["keyboards"]["1"]["device"], crate::COMPUTER_KEYBOARD);
        post("/api/midi/connections?division=Second%20Manual&keys=1%2C2");
        post("/api/key?code=KeyZ&on=1");
        for idx in [1, 2] {
            assert_eq!(read()["manuals"][idx]["held"].as_array().unwrap().len(), 1);
        }
        post("/api/midi/connections?division=Second%20Manual&keys=none");
        post("/api/key?code=KeyZ&on=0");
        post("/api/key?code=KeyX&on=1");
        assert_eq!(read()["manuals"][2]["held"], serde_json::json!([]));
        post("/api/key?code=KeyX&on=0");
        post("/api/midi/connections?division=Second%20Manual&keys=default");
        assert_eq!(read()["midi"]["connections"][2]["keyboards"], serde_json::json!([2]));
        post("/api/midi/assign?keyboard=1&manual=4&device=Computer%20keyboard");
        assert!(read()["midi"]["keyboards"]["1"].is_null());
        assert_eq!(read()["midi"]["manuals"][1]["inputs"], serde_json::json!([]));
    }

    #[test]
    fn detect_assigns_the_keyboard_pressed_and_moves_it() {
        let Some(state) = demo_state() else { return };
        respond(&state, &Method::Post, "/api/midi/learn?manual=1&detect=1");
        assert!(state_json(&state).contains("\"learning\":{\"manual\":1,\"slot\":0,\"step\":\"low\",\"detect\":true}"));
        respond(&state, &Method::Post, "/api/key?code=KeyZ&on=1");
        let body = state_json(&state);
        assert!(!body.contains("\"learning\""), "one press is enough: {body}");
        assert!(body.contains("\"detected\":1"), "{body}");
        assert!(body.contains("\"keyboard\":{\"manual\":1,"), "the letter picked the computer keyboard: {body}");
        {
            let locked = state.lock().expect("state");
            let Control::Organ(console) = &locked.control else { panic!("organ expected") };
            assert!(console.manual_states()[1].4.is_empty(), "the detecting key does not sound");
        }

        respond(&state, &Method::Post, "/api/midi/learn?manual=2&detect=1");
        respond(&state, &Method::Post, "/api/key?code=KeyX&on=1");
        let locked = state.lock().expect("state");
        assert!(locked.manual_inputs(1).is_empty(), "moved away from the first manual");
        assert_eq!(locked.manual_inputs(2)[0].device, crate::COMPUTER_KEYBOARD);
        assert!(locked.pending.is_none(), "and nobody was asked");
        drop(locked);

        // Choosing by hand does the same; none clears.
        respond(&state, &Method::Post, "/api/midi/assign?manual=0&device=Computer%20keyboard");
        assert!(state.lock().expect("state").manual_inputs(2).is_empty());
        respond(&state, &Method::Post, "/api/midi/assign?manual=0&device=");
        assert!(!state_json(&state).contains("\"keyboard\":{"));
    }

    #[test]
    fn port_names_survive_the_query_string() {
        assert_eq!(unescape("Midiplus%20AKM320%20MIDI%201"), "Midiplus AKM320 MIDI 1");
        assert_eq!(unescape("R%C3%A9cit+din"), "Récit din");
        assert_eq!(unescape("100%"), "100%", "a stray percent is kept");
    }

    #[test]
    fn stop_noises_are_hidden_and_fire_on_toggles() {
        let Some(state) = demo_state() else { return };

        // No control noise masquerades as a drawable stop.
        let body = state_json(&state);
        assert!(
            !body.contains("stop noise") && !body.contains("Motor noise"),
            "noise stops leaked into the stop list"
        );
        assert!(body.contains("\"noises\":{\"on\":true"));

        let mut guard = state.lock().expect("state");
        let Control::Organ(console) = &mut guard.control else {
            panic!("organ expected");
        };
        // Drawing Montre 8' produces its drawknob thump (a percussive
        // one-shot at noise volume).
        let montre = console
            .stop_states()
            .iter()
            .find(|(_, name, _, _, _)| *name == "Montre 8'")
            .map(|(id, _, _, _, _)| *id)
            .expect("Montre 8' visible");
        let (stopped, mut noise) = console.set_drawn(montre, true);
        assert!(stopped.is_empty());
        assert_eq!(noise.len(), 1, "drawstop noise mapped and produced");
        let noise = noise.remove(0);
        assert_eq!(noise.spec.wind_weight, 0.0, "noises draw no wind");

        // Redundant draw: no second thump.
        let (_, again) = console.set_drawn(montre, true);
        assert!(again.is_empty());

        // Retiring releases the noise voice (its note-off = the
        // push-in thump).
        let (stopped, on_retire) = console.set_drawn(montre, false);
        assert!(on_retire.is_empty());
        assert!(
            stopped.contains(&noise.handle),
            "retire must note-off the open noise voice"
        );

        // Coupler clack (demo couplers have mapped noises).
        let (_, clacks) = console.set_coupler(0, true);
        assert_eq!(clacks.len(), 1, "coupler noise mapped");
        let (unclack, _) = console.set_coupler(0, false);
        assert_eq!(unclack, vec![clacks[0].handle]);

        // Disabling kills open noise voices and mutes future toggles.
        console.set_drawn(montre, true);
        let kills = console.set_noises(false, 0.7);
        assert!(!kills.is_empty(), "open noise voices killed on disable");
        let (_, silent) = console.set_drawn(montre, false);
        assert!(silent.is_empty());
    }

    /// Removing the frontend must not disable the headless control API.
    #[test]
    fn headless_api_has_no_frontend_or_presentation_routes() {
        let state = tone_state();
        for path in ["/", "/index.html", "/style.css", "/js/main.js", "/fonts/InterVariable.woff2"] {
            assert_eq!(respond(&state, &Method::Get, path).status_code().0, 404, "{path}");
        }
        // Even a protected instrument cannot revive removed UI routes.
        state.lock().expect("state").setup.adopted = true;
        for path in [
            "/api/organ/panel/place?panel=shoes&x=0&y=0",
            "/api/organ/stop/label?stop=1&label=8",
            "/api/organ/coupler/keys?idx=0&mode=always",
            "/api/organ/coupled_keys?on=1",
        ] {
            assert_eq!(respond(&state, &Method::Post, path).status_code().0, 404, "{path}");
        }
        assert_eq!(respond(&state, &Method::Get, "/api/state").status_code().0, 200);
        assert_eq!(respond(&state, &Method::Post, "/api/gain?v=0.1").status_code().0, 200);
        assert_eq!(respond(&state, &Method::Post, "/api/panic").status_code().0, 200);
    }

    fn tone_state() -> Arc<Mutex<State>> {
        let (_engine, handle) =
            aristide_engine::Engine::new(48000.0, std::sync::Arc::new(Default::default()));
        Arc::new(Mutex::new(State {
            engine: handle,
            control: Control::Tone,
            midi_ports: Vec::new(),
            midi_config: Default::default(),
            config_path: None,
            organ_key: String::new(),
            suggested_channels: Vec::new(),
            learn: None,
            control_learn: None,
            detected: 0,
            pending: None,
            key_bindings: Vec::new(),
            keyboard: Vec::new(),
            held_codes: std::collections::HashMap::new(),
            live_notes: std::collections::HashMap::new(),
            channel_bend: std::collections::HashMap::new(),
            ltn_cache: std::collections::HashMap::new(),
            trems: Vec::new(),
            setter_armed: false,
            stepper_frame: 0,
            crescendo_stage: 0,
            master_gain: 0.178,
            reverb_wet: None,
            expression_cc: 11,
            composite_path: None,
            setup: Default::default(),
            provenance: Default::default(),
            stop_voicing: Default::default(),
            pipe_voicing: Default::default(),
            compass_overrides: Vec::new(),
            pending_load: None,
            loading: None,
            load_error: None,
            load_warnings: Vec::new(),
            memory: None,
            routing: Default::default(),
            output_channels: 2,
        }))
    }

    /// Loading over the API only queues: the main thread owns the
    /// stream, so the endpoint hands it the request and the snapshot
    /// says "loading" until it lands.
    #[test]
    fn loading_an_organ_is_queued_for_the_main_thread() {
        let state = tone_state();
        let file = std::env::temp_dir().join("aristide-load-queue-test.organ");
        std::fs::write(&file, "[Organ]").expect("fixture written");
        let other = std::env::temp_dir().join("aristide-load-queue-other.organ");
        std::fs::write(&other, "[Organ]").expect("fixture written");

        let missing = respond(&state, &Method::Post, "/api/organ/load");
        assert_eq!(missing.status_code().0, 400, "a path is required");
        let absent = respond(
            &state,
            &Method::Post,
            "/api/organ/load?path=/no/such/place.organ",
        );
        assert_eq!(absent.status_code().0, 400, "the path must exist");

        let url = format!("/api/organ/load?path={}", file.display());
        let queued = respond(&state, &Method::Post, &url);
        assert_eq!(queued.status_code().0, 200);
        {
            let state = state.lock().expect("state poisoned");
            let pending = state.pending_load.as_ref().expect("request queued");
            assert_eq!(pending.paths, vec![file.clone()]);
            assert!(!pending.initial, "a picker load must not exit on failure");
            assert!(state.loading.is_some(), "snapshot narrates the load");
        }
        assert!(state_json(&state).contains("\"loading\":"));

        // Last pick wins: a second pick replaces the queued one — the
        // player changing their mind mid-load must never be refused
        // into a silent no-op.
        let replaced = respond(
            &state,
            &Method::Post,
            &format!("/api/organ/load?path={}", other.display()),
        );
        assert_eq!(replaced.status_code().0, 200);
        {
            let state = state.lock().expect("state poisoned");
            let pending = state.pending_load.as_ref().expect("request queued");
            assert_eq!(pending.paths, vec![other.clone()]);
        }
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_file(&other);
    }

    /// The blank-organ endpoint needs a real name. (Creation itself is
    /// proven in `config::tests` — here would write into the user's
    /// config; a load already running no longer refuses, it is
    /// replaced — last pick wins, same as `/api/organ/load`.)
    #[test]
    fn a_blank_organ_needs_a_name() {
        let state = tone_state();
        let missing = respond(&state, &Method::Post, "/api/organ/new");
        assert_eq!(missing.status_code().0, 400, "a name is required");
        let blank = respond(&state, &Method::Post, "/api/organ/new?name=%20%20");
        assert_eq!(blank.status_code().0, 400, "whitespace is not a name");
    }

    /// Sample memory is the player's: it reads from and writes to the
    /// user config through /api/prefs, refuses nonsense, and never
    /// touches the organ.
    #[test]
    fn sample_memory_prefs_are_the_players_own() {
        use crate::config::Streaming;
        let state = tone_state();
        let body = state_json(&state);
        assert!(
            body.contains("\"prefs\":{\"samples\":{\"bits\":16,\"cache\":true,\"streaming\":\"auto\"}"),
            "defaults in the snapshot: {body}"
        );
        assert!(!body.contains("\"memory\""), "no organ, no memory report: {body}");

        for bad in [
            "/api/prefs/samples?streaming=sometimes",
            "/api/prefs/samples?bits=24",
            "/api/prefs/samples?ram_budget_mb=lots",
            "/api/prefs/samples?cache=maybe",
        ] {
            assert_eq!(respond(&state, &Method::Post, bad).status_code().0, 400, "{bad}");
        }
        let ok = respond(
            &state,
            &Method::Post,
            "/api/prefs/samples?streaming=on&ram_budget_mb=4096&bits=32&cache=0",
        );
        assert_eq!(ok.status_code().0, 200);
        {
            let prefs = &state.lock().expect("state poisoned").midi_config.samples;
            assert_eq!(prefs.streaming, Streaming::On);
            assert_eq!(prefs.ram_budget_mb, Some(4096));
            assert_eq!(prefs.bits, 32);
            assert!(!prefs.cache);
        }
        let body = state_json(&state);
        assert!(
            body.contains("\"samples\":{\"bits\":32,\"cache\":false,\"streaming\":\"on\",\"ram_budget_mb\":4096}"),
            "{body}"
        );
        // An empty budget returns to the default; untouched fields stay.
        let ok = respond(&state, &Method::Post, "/api/prefs/samples?ram_budget_mb=");
        assert_eq!(ok.status_code().0, 200);
        let prefs = state.lock().expect("state poisoned").midi_config.samples.clone();
        assert_eq!(prefs.ram_budget_mb, None);
        assert_eq!(prefs.streaming, Streaming::On);
        assert_eq!(prefs.bits, 32);
    }

    /// The whole blank-organ story at the file level: a fresh blank
    /// file takes a sample set as a source, and the offerings endpoint
    /// then lists that source's manuals and stops for the drawer.
    #[test]
    fn a_blank_organ_offers_an_added_sources_stops() {
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        if !demo.is_file() {
            eprintln!("skipping: demo set not present");
            return;
        }
        let dir = std::env::temp_dir().join("aristide-blank-offerings-test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = crate::config::create_blank_organ(&dir, "Fresh").expect("blank organ");

        let alias = crate::config::append_composite_source(&path, &demo).expect("source added");
        let body = organ::offerings_json(&path).expect("offerings read");
        assert!(body.contains(&format!("\"alias\":\"{alias}\"")), "offered: {body}");
        assert!(body.contains("\"stops\":[{\"name\":"), "stops listed: {body}");
        assert!(!body.contains("\"error\""), "no source error: {body}");
        assert!(body.contains("Bourdon 8'"), "playable stops offered: {body}");
        assert!(!body.to_lowercase().contains("noise"), "noises are not stops to add: {body}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_snapshot_offers_the_library_and_forget_removes() {
        let dir = std::env::temp_dir().join("aristide-library-forget-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("fixture dir");
        let set = dir.join("demo.organ");
        std::fs::write(&set, "[Organ]").expect("fixture set");
        let state = tone_state();
        state
            .lock()
            .expect("state poisoned")
            .midi_config
            .remember("Demo", &set);
        let body = state_json(&state);
        assert!(
            body.contains(&format!(
                "\"library\":[{{\"name\":\"Demo\",\"path\":{},",
                json_string(&set.display().to_string())
            )),
            "library present: {body}"
        );
        assert!(!body.contains("\"organ\":"), "no organ is loaded");

        respond(
            &state,
            &Method::Post,
            &format!("/api/library/forget?path={}", set.display()),
        );
        assert!(state_json(&state).contains("\"library\":[]"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Library renames an organ that isn't loaded: its file takes
    /// the name, its wiring follows, and a name another organ already
    /// has is refused.
    #[test]
    fn the_library_renames_an_organ_that_is_not_loaded() {
        let dir = std::env::temp_dir().join("aristide-library-rename-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("fixture dir");
        let organ = dir.join("chapel.toml");
        std::fs::write(&organ, "# mine\nname = \"Chapel\"\n").expect("fixture organ");
        let other = dir.join("abbey.organ");
        std::fs::write(&other, "[Organ]").expect("fixture set");
        let state = tone_state();
        {
            let mut state = state.lock().expect("state poisoned");
            state.midi_config.remember("Chapel", &organ);
            state.midi_config.remember("Abbey", &other);
            state.midi_config.organs.insert("Chapel".into(), Default::default());
        }
        let rename = |name: &str| {
            let url = format!("/api/library/rename?path={}&name={name}", organ.display());
            respond(&state, &Method::Post, &url).status_code().0
        };
        assert_eq!(rename("Abbey"), 400, "a taken name is refused");
        assert_eq!(rename("Chapel%20Royal"), 200);
        let text = std::fs::read_to_string(&organ).expect("organ file");
        assert!(
            text.contains("# mine") && text.contains("name = \"Chapel Royal\""),
            "{text}"
        );
        let state = state.lock().expect("state poisoned");
        assert!(state.midi_config.organs.contains_key("Chapel Royal"), "wiring follows");
        assert!(!state.midi_config.organs.contains_key("Chapel"));
        assert_eq!(state.midi_config.library[1].name, "Chapel Royal");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Deleting a sample set from the Library only takes it off the
    /// list: the set is never touched. The playing organ can't go.
    #[test]
    fn deleting_a_set_from_the_library_keeps_its_files() {
        let dir = std::env::temp_dir().join("aristide-library-delete-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("fixture dir");
        let set = dir.join("demo.organ");
        let playing = dir.join("playing.organ");
        std::fs::write(&set, "[Organ]").expect("fixture set");
        std::fs::write(&playing, "[Organ]").expect("fixture set");
        let state = tone_state();
        {
            let mut state = state.lock().expect("state poisoned");
            state.midi_config.remember("Demo", &set);
            state.midi_config.remember("Playing", &playing);
            state.setup.sources = vec![("Playing".into(), playing.clone())];
        }
        let body = state_json(&state);
        assert!(body.contains("\"loaded\":true,\"owned\":false"), "{body}");
        let delete = |path: &Path| {
            let url = format!("/api/library/delete?path={}", path.display());
            respond(&state, &Method::Post, &url).status_code().0
        };
        assert_eq!(delete(&playing), 400, "the playing organ stays");
        assert_eq!(delete(&set), 200);
        assert!(set.exists(), "the sample set is untouched");
        assert!(!state_json(&state).contains("\"name\":\"Demo\""), "gone from the list");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Recent lists only organs whose files exist. A deleted set drops
    /// off the list without being forgotten, so an organ on an
    /// unplugged drive comes back when the drive does.
    #[test]
    fn recent_hides_a_missing_file_until_it_returns() {
        let dir = std::env::temp_dir().join("aristide-library-missing-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("fixture dir");
        let kept = dir.join("kept.organ");
        let gone = dir.join("gone.organ");
        std::fs::write(&kept, "[Organ]").expect("fixture set");
        std::fs::write(&gone, "[Organ]").expect("fixture set");
        let state = tone_state();
        {
            let mut state = state.lock().expect("state poisoned");
            state.midi_config.remember("Kept", &kept);
            state.midi_config.remember("Gone", &gone);
        }
        assert!(state_json(&state).contains("\"name\":\"Gone\""), "listed while present");

        std::fs::remove_file(&gone).expect("delete fixture");
        let body = state_json(&state);
        assert!(!body.contains("\"name\":\"Gone\""), "hidden once deleted: {body}");
        assert!(body.contains("\"name\":\"Kept\""), "the others stay: {body}");
        assert_eq!(
            state.lock().expect("state poisoned").midi_config.library.len(),
            2,
            "hidden, not forgotten"
        );

        std::fs::write(&gone, "[Organ]").expect("restore fixture");
        assert!(
            state_json(&state).contains("\"name\":\"Gone\""),
            "back when the file is"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Renaming a sample-set organ: the name lands in the set's
    /// sidecar (the set itself is untouched), the assignments keyed by
    /// the old name move to the new one, and the library entry keeps
    /// its path while showing the new name.
    #[test]
    fn renaming_a_set_organ_follows_everywhere() {
        let Some(state) = demo_state() else { return };
        let dir = std::env::temp_dir().join("aristide-rename-set-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("fixture dir");
        let set = dir.join("village.organ");
        std::fs::write(&set, "[Organ]").expect("fixture set");
        {
            let mut state = state.lock().expect("state poisoned");
            state.setup.sources = vec![("test organ".into(), set.clone())];
            state.midi_config.remember("test organ", &set);
            state.midi_config.set_input(
                "test organ",
                "First Manual",
                0,
                crate::config::Input {
                    device: "Test Keys".into(),
                    channel: Some(1),
                    low: None,
                    high: None,
                    transpose: 0,
                    bend: None,
                    map: None,
                },
            );
        }

        let missing = respond(&state, &Method::Post, "/api/organ/rename");
        assert_eq!(missing.status_code().0, 400, "a name is required");
        let blank = respond(&state, &Method::Post, "/api/organ/rename?name=%20");
        assert_eq!(blank.status_code().0, 400, "whitespace is not a name");

        let renamed = respond(
            &state,
            &Method::Post,
            "/api/organ/rename?name=Chapel%20Royal",
        );
        assert_eq!(renamed.status_code().0, 200);
        let body = state_json(&state);
        assert!(body.contains("\"organ\":\"Chapel Royal\""), "live: {body}");
        assert!(
            body.contains("{\"name\":\"Chapel Royal\",\"path\":"),
            "library shows the new name: {body}"
        );
        {
            let state = state.lock().expect("state poisoned");
            assert_eq!(state.organ_key, "Chapel Royal");
            assert!(
                state.midi_config.organ("test organ").is_none(),
                "nothing left under the old key"
            );
            assert_eq!(
                state.midi_config.inputs("Chapel Royal", "First Manual")[0].device,
                "Test Keys",
                "the wiring moved with the name"
            );
            assert_eq!(
                state.midi_config.library[0].path, set,
                "the library still points at the same file"
            );
            assert_eq!(state.setup.sources[0].0, "Chapel Royal");
        }
        let sidecar = aristide_formats::sidecar::load_for(&set)
            .expect("sidecar parses")
            .expect("sidecar written");
        assert_eq!(sidecar.name, "Chapel Royal", "the rename is durable");
        assert_eq!(
            std::fs::read_to_string(&set).expect("set readable"),
            "[Organ]",
            "the set itself is never touched"
        );

        // Renaming to the current name is a no-op, not an error.
        let same = respond(
            &state,
            &Method::Post,
            "/api/organ/rename?name=Chapel%20Royal",
        );
        assert_eq!(same.status_code().0, 200);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A combination assembled ad hoc has no file to carry a name, so
    /// renaming it is refused with the way out; and with no organ at
    /// all there is nothing to rename.
    #[test]
    fn renaming_needs_an_organ_that_lives_in_a_file() {
        let state = tone_state();
        let refused = respond(&state, &Method::Post, "/api/organ/rename?name=Ghost");
        assert_eq!(refused.status_code().0, 400, "no organ, no rename");

        let Some(state) = demo_state() else { return };
        {
            let mut state = state.lock().expect("state poisoned");
            state.setup.sources = vec![
                ("A".into(), "/sets/a.organ".into()),
                ("B".into(), "/sets/b.organ".into()),
            ];
            state.setup.implicit = true;
        }
        let implicit = respond(&state, &Method::Post, "/api/organ/rename?name=Duo");
        assert_eq!(implicit.status_code().0, 400);
        assert_eq!(
            state.lock().expect("state poisoned").organ_key,
            "test organ",
            "a refused rename changes nothing"
        );
    }

    /// Renaming a composite organ rewrites the `name` in its own file —
    /// which keeps its path, so the library entry and the wiring the
    /// file owns keep working — and the file loads back under the new
    /// name.
    #[test]
    fn renaming_a_composite_edits_its_file_and_keeps_references() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let path = std::env::temp_dir().join("aristide-rename-composite-test.toml");
        let _ = std::fs::remove_file(&path);
        {
            let mut state = state.lock().expect("state poisoned");
            let names: Vec<String> = state.manual_names();
            state.setup.sources = vec![("Demo".into(), demo.clone())];
            state.setup.pulls = names
                .iter()
                .enumerate()
                .map(|(index, name)| (0, name.clone(), index))
                .collect();
            state.setup.implicit = true;
            state.midi_config.remember("Demo", &demo);
        }
        respond(
            &state,
            &Method::Post,
            &format!(
                "/api/organ/save?path={}",
                path.display().to_string().replace('/', "%2F")
            ),
        );
        // Wiring learned before the rename, stored under the old name.
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=0&slot=0&device=Test%20Keys&ch=4",
        );

        let renamed = respond(
            &state,
            &Method::Post,
            "/api/organ/rename?name=St%20Fictive",
        );
        assert_eq!(renamed.status_code().0, 200);

        let saved = aristide_formats::instrument::load(&path).expect("still loads");
        assert_eq!(saved.organ.name, "St Fictive", "the file carries the new name");
        assert_eq!(
            saved.midi.inputs[0].device, "Test Keys",
            "the wiring the file owns survives the rename"
        );
        {
            let state = state.lock().expect("state poisoned");
            assert_eq!(state.organ_key, "St Fictive");
            let canonical = path.canonicalize().expect("saved file exists");
            let entry = state
                .midi_config
                .library
                .iter()
                .find(|entry| entry.path == canonical)
                .expect("the composite is in the library");
            assert_eq!(entry.name, "St Fictive");
            let demo_entry = state
                .midi_config
                .library
                .iter()
                .find(|entry| entry.path != canonical)
                .expect("the source set stays in the library");
            assert_eq!(demo_entry.name, "Demo", "the source set keeps its name");
            let (_, inputs) = state
                .midi_config
                .assignments("St Fictive")
                .next()
                .expect("the wiring moved with the name");
            assert_eq!(inputs[0].device, "Test Keys");
        }
        // Wiring changed after the rename lands under the new key and
        // in the file.
        respond(
            &state,
            &Method::Post,
            "/api/midi/bind?manual=0&slot=0&device=Test%20Keys&ch=7",
        );
        let saved = aristide_formats::instrument::load(&path).expect("reloads");
        assert_eq!(saved.midi.inputs[0].channel, Some(7));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn browse_lists_directories_and_loadable_files_only() {
        let dir = std::env::temp_dir().join("aristide-browse-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).expect("fixture dir");
        for name in [
            "set.organ",
            "combo.toml",
            "hw.Organ_Hauptwerk_xml",
            "19edo.scl",
            "white.kbm",
            "readme.txt",
            ".hidden.organ",
        ] {
            std::fs::write(dir.join(name), "").expect("fixture file");
        }
        let body = organ::browse_json(&dir, organ::BrowseKind::Organs).expect("browses");
        assert!(body.contains("\"sub\""), "subdirectory listed: {body}");
        assert!(body.contains("set.organ"), "sample set listed");
        assert!(body.contains("combo.toml"), "composite listed");
        assert!(body.contains("hw.Organ_Hauptwerk_xml"), "Hauptwerk listed");
        assert!(!body.contains("19edo.scl"), "the organ listing excludes Scala files");
        assert!(!body.contains("white.kbm"), "the organ listing excludes Scala files");
        assert!(!body.contains("readme.txt"), "other files are noise");
        assert!(!body.contains(".hidden.organ"), "dotfiles skipped");
        assert!(
            body.find("\"sub\"").unwrap() < body.find("combo.toml").unwrap(),
            "directories come first"
        );
        assert!(organ::browse_json(&dir.join("nowhere"), organ::BrowseKind::Organs).is_err());

        let scala = organ::browse_json(&dir, organ::BrowseKind::Scala).expect("browses");
        assert!(scala.contains("\"sub\""), "subdirectory listed: {scala}");
        assert!(scala.contains("19edo.scl"), "Scala scale listed");
        assert!(scala.contains("white.kbm"), "keyboard mapping listed");
        assert!(!scala.contains("set.organ"), "the scala listing excludes organs");
        assert!(!scala.contains("combo.toml"), "the scala listing excludes organs");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every console-editor write against a real inventory leaves the
    /// file loadable — including a stop-move racing a rename's rebuild,
    /// which once wrote the stale manual name into a [[move]] and left
    /// the organ permanently unloadable (hit in the field, 2026-08-21).
    #[test]
    fn every_edit_leaves_the_file_loadable() {
        let Some(state) = demo_state() else { return };
        let demo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testsets/grandorgue-demo/demo.organ");
        let dir = std::env::temp_dir().join("aristide-repro-night-edits");
        let _ = std::fs::remove_dir_all(&dir);
        let organ = aristide_formats::grandorgue::load(&demo).expect("demo parses").organ;
        let canonical = demo.canonicalize().expect("canonicalizes");
        let file = crate::config::create_wrapper_organ(&dir, "Repro", &canonical, &organ, None)
            .expect("inventory written");
        // Existing files may still contain visual metadata; musical edits
        // must preserve their readability even though placement has no API.
        let legacy = format!(
            "{}\n[console.layout]\n\"keyboard:First Manual\" = {{ x = 0.4, y = 0.3 }}\n\"jamb:First Manual\" = {{ x = 0.1, y = 0.3 }}\n",
            std::fs::read_to_string(&file).expect("reads")
        );
        std::fs::write(&file, legacy).expect("legacy panel metadata");
        state.lock().expect("state").composite_path = Some(file.clone());

        let clear = |state: &Mutex<State>| {
            let mut state = state.lock().expect("state");
            state.pending_load = None;
            state.loading = None;
        };
        let check = |step: &str| {
            if let Err(err) = aristide_formats::instrument::load(&file) {
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                panic!("unloadable after {step}: {err}\n---\n{text}");
            }
        };

        let steps: &[(&str, &str)] = &[
            ("move a stop", "/api/organ/move?stop=16&manual=0"),
            ("enclose: add box named like the manual", "/api/organ/enclosure/add?name=First%20Manual"),
            ("enclose: assign a stop", "/api/organ/enclosure/assign?enclosure=First%20Manual&stop=17&in=1"),
            ("rename the manual", "/api/organ/manual/rename?manual=1&name=Grand"),
        ];
        for (step, url) in steps {
            let response = respond(&state, &Method::Post, url);
            assert_eq!(response.status_code().0, 200, "{step} refused");
            clear(&state);
            check(step);
        }

        // The race: the rename above rewrote the file ("Grand") and its
        // rebuild is still in flight — the live console still says
        // "First Manual". A stop-move now must be refused, or it would
        // write the stale name into a [[move]].
        {
            let mut state = state.lock().expect("state");
            state.pending_load = Some(crate::LoadRequest {
                paths: vec![file.clone()],
                stops: Vec::new(),
                initial: false,
                rebuild: false,
            });
        }
        let raced = respond(&state, &Method::Post, "/api/organ/move?stop=18&manual=0");
        assert_eq!(raced.status_code().0, 400, "a mid-rebuild move is refused");
        clear(&state);
        check("move raced against a rename's rebuild");

        // A file that already carries a stale move (written before the
        // guard existed) still loads: the move is skipped with a
        // warning, never a failure.
        let mut text = std::fs::read_to_string(&file).expect("reads");
        text.push_str("\n[[move]]\nstop = \"Montre 8'\"\nfrom = \"First Manual\"\nto = \"Pedal\"\n");
        std::fs::write(&file, text).expect("writes");
        let healed = aristide_formats::instrument::load(&file).expect("a stale move never bricks the organ");
        assert!(
            healed.warnings.iter().any(|w| w.contains("skipped")),
            "the stale move is called out: {:?}",
            healed.warnings
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
