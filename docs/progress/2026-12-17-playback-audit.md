# What Aristide changes during playback

17 December 2026 · Engine and server at `d37ba7e`. This audit changes no playback defaults.

**Aristide makes short notes decay faster when it uses the tail embedded in
the pipe recording.** A separate release recording bypasses this rule.
That difference accounts for most of the apparent reversal on Bygdsiljum.
A “short” release is a recording made for a short key press. Its reverberation
can last just as long as the reverberation of a sustained note.

## What happened in Widor

Time from the last key lift to the end of the last 20 ms interval above
−40 dB relative to the preceding 40 ms of playing, measured separately
for each render. This measures the whole chord and lingering earlier notes.
It is sensitive to the threshold and isn't a room reverberation time.

| Organ | Forced embedded tail | Same with `charge_room` off | Dedicated short-note take |
|---|---:|---:|---:|
| Bygdsiljum | 340 ms | 420 ms | 440 ms |
| Jukkasjärvi NC | 200 ms | 280 ms | 280 ms |

The dedicated renders were identical with the rule on and off. For the
forced comparison, a temporary definition omitted the separate release
entries. The remaining 20 ms on Bygdsiljum is one measurement interval.
At −50 dB the two Bygdsiljum takes with the rule off reach 640 and 620 ms
respectively. There is no evidence here that the author reversed the files.

### Changing one thing at a time

27 offline renders, nine per organ. Each cell gives **change in level in dB
over the whole clip / change 100–500 ms after the last key lift** relative
to ordinary playback. Positive means louder. Levels use stereo RMS at fixed
gain. An equals sign means identical PCM throughout. Rounded zeros can hide
large changes in waveform, especially when moving a splice.

| Change from normal selection | Bureå | Bygdsiljum | Jukkasjärvi NC |
|---|---:|---:|---:|
| No key-up stagger | −0.40 / −0.02 | −0.28 / −0.72 | −0.36 / −0.29 |
| No short-note room adjustment | +0.63 / +3.79 | = | = |
| Unity release gain instead of matching the pipe | +2.60 / +2.28 | +0.06 / −0.20 | +0.24 / +0.05 |
| Start at the cue without phase alignment | +0.16 / +0.63 | −0.03 / +0.41 | −0.07 / −0.51 |
| Fixed 10 ms crossfade | −0.02 / 0.00 | −0.04 / 0.00 | −0.08 / 0.00 |
| No extra decay for loud file endings | +0.04 / +0.28 | = | = |
| Resident float samples instead of 16-bit | = | 0.00 / 0.00 | 0.00 / 0.00 |
| Repeat baseline | = | = | = |

The float change on the two 24-bit sets produced a difference signal about
73.5 dB below the baseline RMS. These measurements establish which paths
changed the sound. They cannot establish listener preference or fidelity
to the building. All three sets come from the same producer.

**Method.** Temporary builds of the server recital harness, 48 kHz stereo
24-bit output, fresh engine per take, no loudness matching for the level
table. W. Shattuck's Widor Toccata sequence, recital item 6, manual 1 events
from 8,000 ms inclusive to 16,400 ms exclusive, shifted earlier by 7,800 ms.
56 notes held 46–110 ms, last lift at 8,499 ms, clip length 12,200 ms.
No added wind, enclosure routing, mechanical noises or convolution. These
are offline engine tests. Live device timing and streaming under load remain
untested. The temporary Bygdsiljum definition used Y/N for numeric
`IsTremulant` flags. Original organ files were untouched.

* Bureå Huvudverk and Jukkasjärvi NC Manual I used Principal 8′, Oktava 4′
  and Oktava 2′, including both halves of the split stops.
* Bygdsiljum Huvudverk used Rörflöjt 8′, Principal 4′ and Waldflöjt 2′.

## Playback inventory

Paths below are relative to `crates/aristide-{server,engine,formats}/src`.
The normal path starts with the server's organ configuration. A bare
`Engine::new` in a test can have different wind settings.

| Stage | What happens | Where to check |
|---|---|---|
| Decode | Applies author trims, loop points and requested loop blends. Falls back to WAV loops. Embedded release start uses a valid explicit cue, then WAV cue, then loop end. Separate files have their own boundaries. | server `bank.rs`, `decode` and `decode_release` |
| Storage | Defaults to 16-bit samples, rounded and clamped without dither. Float storage is available. Cache and streaming affect residency. | server `config.rs`, engine `bank.rs` |
| Pitch | Uses the adapter's authored playback offsets or declared destination pitch. The period measured for splice alignment does not tune the pipe. Layer tuning and transposition can change playback speed. | server `pitch.rs`, `resolve` |
| Missing keys | Direct play can borrow a nearby recording for a gap or extension, shifting it by equal semitones. This can change intervals in unequal temperaments. Ordinary coupled routes do not fill gaps by default. | server `console.rs`, `pipe_for` |
| Onset | Coalesces requests for the same pipe and pitch. Attack selection uses tremulant state, velocity and recent release history, with random choice among ties. Author and layer gains, delays, voicing and recorded noises can apply. No universal attack fade. | server `console.rs` |
| Sustain | Sample rate and pitch determine cursor speed. Sinc interpolation normally, linear in reduced processing. Multiple loops can rotate. Tremulants can use recordings or synthesis. | engine `resample.rs`, `voice.rs` |
| Wind | An absent `[wind]` disables chest sag and per-pipe fluctuations. Explicit settings can modulate pitch, level and brightness with pipe-dependent response. Release freezes the held wind factors. The former added release bend is gone. | server `load.rs`, engine `voice.rs`, `follow_chest` |
| Swell | Starts open. Shutter movement, attenuation and treble filtering accompany a separate pressure model. Nested boxes can accumulate pitch shifts even with steady chest wind. | formats `sidecar.rs`, engine `enclosure.rs` |
| Key lift | Adds a pseudorandom delay per voice up to 8 ms × (1 + stopped handles / 64), capped at 25 ms. Age for release selection is taken before the delay. | engine `lib.rs`, `release_stopped_voices` |
| Release selection | Uses a matching separate take by hold duration and tremulant state when available, otherwise the embedded tail. One-shots can play through. A sustained voice without a tail fades out. | engine `voice.rs` |
| Join | Phase alignment moves the read point. A smooth crossfade uses the supplied duration or roughly nine periods bounded to 6–184 ms, with a short-note cap and a fallback when period is unknown. Envelope matching scales separate takes by 0.05–1.1 and embedded ones by 0.2–1.1, with low-level guards. | engine `bank.rs`, `voice.rs` |
| Embedded tails only | Below a hold threshold of 40 ms + 60 ms per second of tail, bounded to 100–350 ms, `charge_room` reduces level and adds up to 22.5 dB/s of decay. Repitching over 1% can change the decay slope by up to ±25 dB/s. Loud endings over 0.3 s can attract up to 60 dB/s of extra attenuation. | engine `voice.rs`, `tail_decay_factor` |
| End and overload | A final 2,048-frame guard prevents abrupt endings. Above 128 concurrent tails/crossfades, up to eight quiet voices per block can enter early fades. The 2,048-voice pool can reclaim outgoing voices. Stream slot exhaustion can shorten tails. | engine `voice.rs`, `lib.rs` |
| Output | Default stereo routing, optional bus levels, delays and convolution. Default master gain 0.178. Linked peak limiting at 0.97 with about 200 ms recovery. Listening-room loudness matching is a separate export step. | engine `routing.rs`, `lib.rs`, server `audio.rs` |

## Separate findings and priorities

1. **Mixed-rate release playback (fixed after the audit).** A synthetic 48 kHz pipe at unity
   speed handed off to a 24 kHz release containing 48 frames per cycle.
   After the crossfade the 500 Hz release played at 1,000 Hz. The external
   cursor inherited the pipe's step in `voice.rs` (`step_phase`). The fix
   uses each file's rate in alignment, interpolation and handoff. Engine
   tests cover both directions, transposition and a separate release
   streamed from disk when the embedded cue precedes the loop end. This bug cannot explain these clips. WavPack headers for all
   nine rank folders showed 184 files at 44.1 kHz on Bureå, 675 at 48 kHz
   on Bygdsiljum and 707 at 48 kHz on Jukkasjärvi.
2. **Separate modelling from playback.** Keep author-selected takes,
   alignment, click protection and output safety. First evaluate making
   short-note room shaping optional on a held-out set from another producer.
   Test release gain separately, particularly on sets with embedded tails.
   The Bureå result alone cannot justify a new universal gain curve.
3. **Expose independent pitch and timing changes.** In the engine swell
   fixture, a 400 Hz pipe at reference box load with chest sag and flow noise
   disabled measured −0.01 cents open and −1.05 cents closed. Setting
   `pressure_rise_pct = 0` under `[enclosures]` removed the shift.
   Test that setting and key-up stagger independently before changing defaults.
   Flag borrowed pitches to the player so missing-key substitutions are visible.

## Release cutoffs fixed after the audit

A repeated stop could replace an in-progress separate release with a short
fade when the pipe lacked an embedded tail. A second stop now leaves the
original key-up time and splice intact.

A short recording could also end while the outgoing pipe was still audible
in the blend. The end guard now fades the blend across the remaining audio,
up to 2,048 source frames. With fewer than 64 playable output frames the
pipe takes the existing fade-out path. This safeguard is independent of
the short-note room model.

The engine tests exercise a repeated stop during a 30 ms crossfade and
check consecutive output samples for jumps across five recording lengths.
The fixed audio reference includes a 1,200-frame take with a 25 ms splice
at 48 kHz. Restoring just the previous end guard reproduced both previous
reference renders byte for byte in normal and reduced processing modes.

Rerendering the three normal Widor takes after both fixes changed zero
24-bit PCM frames on all three organs. These defects are independent of
the measured difference between the forced and dedicated releases above.

## 18 December 2026 · Embedded release endings

The extra decay for loud endings described in the audit above is now
removed. The goal was to prevent a click when a recording stops while
still audible. Estimating a fade from its final level changed the music
from the moment of key-up. The existing guard already brings the last
2,048 source frames down to silence. It still handles short recordings.

This playback change leaves the recordings, definitions and cache format
intact. It preserves release selection, level matching, short-note room
charge and repitch compensation. The [recording reference](../../tools/ab/lab/README.md#uninterrupted-recording-reference)
compares five organs against their own embedded tails. In the Bach BWV 542
listening comparison the listener heard no clear difference on Jukkasjärvi
and tentatively preferred the new playback on Norrfjärden.
