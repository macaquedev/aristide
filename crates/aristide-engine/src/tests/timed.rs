//! Release timers: a stop rule's finite events end by themselves.

use super::*;

fn start(handle: &mut EngineHandle, id: u64, delay_frames: u32, end_frames: u32) {
    handle.send(Command::StartVoice {
        handle: id,
        sample: 0,
        rate: 1.0,
        gain: 1.0,
        group: 0,
        wind_weight: 0.0,
        brightness: 0.0,
        voicing_tilt: 1.0,
        enclosures: [ENCLOSURE_NONE; MAX_VOICE_ENCLOSURES],
        bus: 0,
        delay_frames,
        end_frames,
        nominal_hz: 0.0,
    });
}

fn silent(block: &[f32]) -> bool {
    block.iter().all(|&v| v == 0.0)
}

#[test]
fn a_finite_voice_releases_itself() {
    let (mut engine, mut handle) = Engine::new(100.0, test_bank());
    engine.set_release_stagger(0.0);
    start(&mut handle, 1, 0, 20);
    let mut heard = false;
    for _ in 0..10 {
        heard |= !silent(&render(&mut engine, 5));
    }
    assert!(heard, "speaks before its ending");
    // The tail is 40 frames; nothing is left well after it.
    render(&mut engine, 100);
    assert!(silent(&render(&mut engine, 50)), "ended without a StopVoice");
    engine.assert_slot_invariants();
}

#[test]
fn a_held_voice_keeps_speaking_until_its_timer() {
    let (mut engine, mut handle) = Engine::new(100.0, test_bank());
    engine.set_release_stagger(0.0);
    start(&mut handle, 1, 0, 0);
    render(&mut engine, 10);
    handle.send(Command::StopVoiceIn { handle: 1, frames: 200 });
    for _ in 0..30 {
        assert!(!silent(&render(&mut engine, 5)), "still held inside the timer");
    }
    render(&mut engine, 250);
    assert!(silent(&render(&mut engine, 50)), "released when the timer ran out");
    engine.assert_slot_invariants();
}

#[test]
fn a_timer_running_out_during_the_onset_never_sounds() {
    let (mut engine, mut handle) = Engine::new(100.0, test_bank());
    engine.set_release_stagger(0.0);
    start(&mut handle, 1, 100, 0);
    handle.send(Command::StopVoiceIn { handle: 1, frames: 20 });
    for _ in 0..40 {
        assert!(silent(&render(&mut engine, 10)), "the pallet never opened");
    }
    engine.assert_slot_invariants();
}

#[test]
fn panic_survives_a_full_queue_and_cancels_delayed_attacks() {
    let (mut engine, mut handle) = Engine::new(100.0, test_bank());
    start(&mut handle, 1, 0, 0);
    assert!(!silent(&render(&mut engine, 10)));
    start(&mut handle, 2, 100, 0);
    while handle.send(Command::SetMasterGain { linear: 0.18 }) {}
    assert!(handle.send(Command::AllNotesOff));
    assert!(handle.send(Command::AllNotesOff));
    render(&mut engine, 10);
    assert!(silent(&render(&mut engine, 150)));
    assert!(handle.send(Command::AllNotesOff));
    start(&mut handle, 3, 0, 0);
    assert!(!silent(&render(&mut engine, 10)));
    engine.assert_slot_invariants();
}

fn constant_pipe_with_release(length: usize) -> (Engine, EngineHandle) {
    let mut pipe = Sample::new(vec![0.2; 4096], 1, 48000.0, Some((100, 4000)), 4096).unwrap();
    let tail = Sample::new(vec![0.2; length], 1, 48000.0, None, 0).unwrap();
    pipe.attach_release(&tail, 1, None, None, 30);
    let mut bank = SampleBank::default();
    bank.push(pipe);
    bank.push(tail);
    let (mut engine, mut handle) = Engine::new(48000.0, Arc::new(bank));
    engine.set_release_stagger(0.0);
    start(&mut handle, 1, 0, 0);
    (engine, handle)
}

#[test]
fn sample_end_fade_is_latched_when_a_voice_starts() {
    let (mut engine, mut handle) = constant_pipe_with_release(4800);
    for id in 1..=3 {
        if id > 1 {
            start(&mut handle, id, 0, 0);
        }
        render(&mut engine, 4800);
        // Changing the setting while a key is held affects the next key.
        handle.send(Command::SetSampleEndFade { enabled: id != 1 });
        handle.send(Command::StopVoice { handle: id });
        let release = render(&mut engine, 5000);
        let middle = release[2 * 2400];
        assert!(middle > 0.01);
        let near_end = release[2 * 4700];
        if id == 2 {
            assert!((near_end - middle).abs() < 0.0001);
        } else {
            assert!(near_end < middle * 0.1);
        }
        assert!(silent(&release[2 * 4800..]));
    }
}

#[test]
fn a_second_stop_cannot_interrupt_a_separate_release() {
    let (mut engine, mut handle) = constant_pipe_with_release(24000);
    render(&mut engine, 4800);
    handle.send(Command::StopVoice { handle: 1 });
    render(&mut engine, 240);
    handle.send(Command::StopVoice { handle: 1 });
    assert!(render(&mut engine, 4800).iter().all(|&v| v > 0.01));
}

#[test]
fn a_short_recording_fades_even_when_the_splice_outlasts_it() {
    for length in [1, 16, 480, 1800, 4800] {
        let (mut engine, mut handle) = constant_pipe_with_release(length);
        let mut audio = render(&mut engine, 4800);
        handle.send(Command::StopVoice { handle: 1 });
        audio.extend(render(&mut engine, 5000));
        assert!(silent(&audio[audio.len() - 100..]));
        let jump = audio.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(jump < 0.001, "{length} frames, jump {jump}");
    }
}
