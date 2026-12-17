# Direct sample playback · Widor · 17 December 2026

[The first experiment](http://127.0.0.1:8743/?piece=direct) plays Bureå.
A uses the regular Aristide engine with steady wind. B sums the recordings
directly. Change also offers Piteå and the existing Bureå GrandOrgue
capture against B. The question is whether the twang persists across an
entire change of playback path. The comparison cannot isolate one cause.

Both new paths use the same [registration and performance](2026-12-17-recital.md),
bank, console, authored pitch and gain, attack selection, playback rate and
sinc reader. The direct renderer follows the primary sustain loop, selects
the release by hold duration and starts at its supplied position. It uses
the declared crossfade or a fixed 10 ms smooth blend when unspecified.
That join is an experimental choice and can itself cause interference.
It applies no phase search, random closing delay, wind, pitch bend,
release gain matching, room model, extra decay or effects. This test-only
renderer supports sustained resident pipes in the two registrations.
It does not implement tremulants, timed stop rules or the live mixer.

## Reference pitch correction

The earlier standalone recital set the measured home but left the
reference at 440 Hz. This shifted Bureå Widor by −7.225 cents and Piteå
by −0.031 cents. The new pairs explicitly set the reference from the
selected pipes (441.8402 and 440.0078 Hz respectively), yielding zero
global shift. The existing files and old comparisons remain unchanged.
This correction concerns the offline recital, not desktop playback.

## Checks

- Ran the ignored render_direct_widor test. The four new 48 kHz stereo
  PCM24 files last 50.463 seconds each. All measure −24 dBFS RMS with
  peaks below 0.45 full scale. After fitting a single gain, the largest
  absolute difference between A and B before the first note-off at
  399 ms was below 0.000002 full scale on both organs.
- Replayed just the opening 46 ms D on Principal 8′. Independently decoded
  HVPrincipal8/074-D.wav with wvunpack. Used Bureå's cue at frame 181000
  and Piteå's rel00150/074-D.wav. Resampled with SciPy resample_poly
  (160/147, Kaiser beta 12). Fit one gain on attack frames 100–1999
  and reused it on release frames 700–11599 after the blend. All four
  waveform correlations exceeded 0.99999. This verifies those sources,
  not every pipe or a perceptual preference.
- Using the [same final chord windows](2026-12-17-single-experiment.md),
  Bureå's peak near 2800 Hz went from 2799.3 to 2779.5 Hz in A, stayed
  at 2799.3 in B and stayed at 2800.0 in GrandOrgue. These are peaks
  in a mix. The controls can still differ in articulation and level.
- Re-rendered the legacy Bureå Widor take and verified byte equality.
  Checked links, A/B, looping and the picker in muted Chromium and
  reviewed the desktop and phone layouts. No production engine changes.

With the local fixtures and a fresh output destination, run

```sh
cargo test --release --locked -p aristide-server --lib render_direct_widor -- --ignored --nocapture
bun tools/listen/build.ts reference --serve
```

The test writes -Native.wav and -Direct.wav beside the performance
manifest under reference/Lab/music and refuses to overwrite them.
