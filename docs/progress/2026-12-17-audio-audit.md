# Audio engine audit · 17 December 2026

Keep the engine. Use GrandOrgue as a compatibility baseline. Judge transparent
playback against the original pipe recordings, and judge musical changes by
blind preference against the current Aristide and, where available, recordings
of the instrument in its room. This audit changed no DSP.

## What holds up

- A single dry Montre 8′ G at recorded pitch reproduced the decoded signal
  with an RMS error 82.4 dB below the signal after undoing the master gain.
  This isolates the renderer from organ voicing, looping and release.
- Phase alignment protected a deliberately difficult release splice. Level
  held at 89% versus 24% with the naive splice in the synthetic test.
  Stereo, hold-time release selection, native decay after repitching,
  no returning notes after release, wind pressure under load, convolution
  impulse response and exact dry bypass passed. These check behaviour.
  They cannot tell us whether a room or a wind supply feels convincing.
- The demo's streamed render matched resident playback with 55.1 MiB
  resident plus 30.7 MiB on disk versus 85.8 MiB resident. The separate
  16-bit memory test passed. Demo stop fundamentals and the Solignac
  recording-to-pipe mapping check passed. The fast-playing demo detector
  flagged zero clicks and zero limiter interventions over 1,379 blocks.

## What can go wrong

**Panic can leave sound running.** Start one pipe, process a block, enqueue
8,192 gain changes without draining, then send AllNotesOff. The send returned
false. After 100 more 256-frame blocks at 44.1 kHz the last block still peaked
at 0.0204. This deliberately overloads the queue. Frequency in normal play
is unknown. In `crates/aristide-server/src/http/play.rs`, panic_button clears
the console and ignores the send result. Give Panic an independent lock-free
signal and define which queued starts it cancels. Test the rendered silence,
including delayed starts, and that a fresh note works afterwards.

**A passing timing test hides late blocks.** Three serial release runs on an
i7-1185G7, 256-frame stereo blocks, shared machine without CPU isolation.

| Workload | Observation |
|---|---|
| Coupled tutti at 48 kHz, about 184 starts per chord | 52.7%, 55.6%, 54.0% of real time. Worst render blocks 7.06, 9.89, 6.04 ms against 5.33 ms available. All passed the average cost assertion. |
| Mass release at 48 kHz | Worst blocks 2.09, 3.33, 2.53 ms. |
| Rapid repeated events at 48 kHz | 48.6%, 52.9%, 78.4% of real time. Two failed the 50% headroom requirement. Peak 0.254 and worst frame step 0.034 each time. |
| Seeded single-manual passage at 44.1 kHz | No late blocks in 3 × 2,757 blocks per mode. Full p99 3.94–4.24 ms, Lite 1.89–2.22 ms against 5.80 ms. 1,305 starts over each run. |

A separate sustained-voice simulation reused one stereo 16-bit sample at
rates 0.8 through 1.2922. After five warm-up blocks, 256 voices missed 0/200
deadlines, 512 missed 64/200 and 1,024 and 2,048 missed all 200 at 48 kHz.
At 128 voices a two-second synthetic convolution increased median cost from
1.20 to 1.39 ms. Shared sample data favours the cache. Slot count alone
cannot predict playable polyphony. These are offline wall times. Device
dropouts and key-to-speaker latency remain unmeasured.

**Pitch changes can change colour or introduce false pitches.**
In `crates/aristide-engine/src/resample.rs`, the sinc filter bank steps by a
quarter octave and ends at 4×. For comparison, the inspected
[GrandOrgue implementation](https://github.com/GrandOrgue/grandorgue/blob/25a2934c2f0bbc86140fdde7473084aa40143227/src/grandorgue/sound/playing/GOSoundResample.cpp#L85-L102)
includes an eight-point Lanczos interpolator. Copying that design would
give us no independent quality target.

- Feed a sine at the target frequency divided by playback rate, measure
  4,800 output samples at 48 kHz. Moving from 1× to 1.0001× changed 18 kHz
  gain from −0.94 to −5.45 dB and 20 kHz from −2.88 to −15.45 dB.
  On the real Montre the 16–20 kHz band started 72 dB below total power.
  This is weak evidence for an audible problem on that pipe.
- At 8×, a 4 kHz input folds back to 16 kHz at −0.18 dB. At 2×, a
  16 kHz input targeting the same out-of-band 32 kHz is suppressed by
  93.24 dB. The extreme case matters for experimental transposition.
- For a musical check, decode `Montre8/067-G.wav` to stereo float at
  44.1 kHz. Start one unlooped voice at unity gain, divide output by 0.178
  and compare to SciPy resample_poly with Kaiser beta 12, or the source at
  unity. Skip 1,000 frames at both ends and stop by frame 66,000.
  RMS difference relative to reference was −82.4, −74.6, −77.2 and
  −36.6 dB at 1×, 1.0001×, 2× and 8×. The residual includes filter and
  phase differences. It is not a direct measurement of audible aliasing.

## Listening comparison and next steps

Used the six-stop registration and 140 events in `tools/ab/passage.py`.
Captured both applications to a virtual sink at 48 kHz stereo. GrandOrgue
3.17.2-1 used MIDI. Aristide used HTTP at velocity 127 and rendered at
44.1 kHz before conversion. Original MIDI velocities, event timing, device
conversion and application settings differ. This compares complete setups.
No listening verdict was made. The local A/B WAVs use the active mono RMS
method in `tools/ab/analyze.py` targeting −24 dBFS. Audio stays out of Git.

1. Listen from the first chord for separation of the mixture from the
   principals. At +13.5 seconds compare short and connected Trompette
   notes for a repeated bump or a hole when lifting the key. At +24 seconds
   follow the bass entry, sustained tuning and final decay.
2. Fix Panic and profile late blocks first. Keep a tiny deterministic
   regression for queue saturation. Keep timing sweeps and long musical
   renders opt-in, outside the normal build.
3. Compare a smoother filter transition and proper filtering above 4×
   against the offline reference, including bright mixtures and glides.
   Measure CPU at the same registration before adopting any change.
4. For the next musical experiment, render identical timed events through
   current Aristide and one candidate at a time. Start with repeated reed
   releases at varied hold lengths, then listen for breathing across a
   coupled chorus and a coherent room decay. Include a second, larger organ.
   Blind-match levels and keep the dry version. Adopt changes only when
   they improve the intended quality without obscuring articulation.

## Validation scope

Release binaries from 105783a, same DSP as c5c74f0. Engine suite with
`--test-threads=1 --nocapture` passed 98 with two ignored. Selected server
tests in `crates/aristide-server/src/bank.rs` covered the fixtures above.
Repeat the three timing filters `mass_release full_organ_coupled spam_stress`
serially in release mode and run `--ignored render_budget` separately.
The one-off Rust probes and recordings are local in `target/audio-audit/`
and disappear with a clean build directory. No full desktop, long-duration
streaming or physical MIDI and audio round-trip test was performed.
