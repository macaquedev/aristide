# Blind listening and reader measurements · 17 December 2026

The [local study](../../tools/ab/lab/README.md) covers the GrandOrgue demo
and Solignac orig. The 32 registrations include four division ensembles.
Aristide rendered 288 nineteen-second takes offline. The 32 repeats were
byte-identical. No live engine defaults changed. Recordings stay local.

## What is worth hearing?

- **Releases and space.** Adding the illustrative nave extended the
  measured decay by a median 250 ms across the 32 takes. First-second
  release energy relative to the preceding chord rose by a median
  3.45 dB. The recorded acoustic is already present. Listen for whether
  the extra return obscures inner parts, especially at Solignac.
- **Voicing.** A 3 dB high shelf cut lowered the median chord treble
  ratio by 1.32 dB. The change ranged from 0.04 to 2.46 dB across
  registrations. The same adjustment has quite different consequences.
- **Expression.** Moving the loaded swell boxes changed 20 takes.
  The 12 identical controls are omitted from blind listening. Steady wind,
  greater demand, key timing and finer pitch filtering each changed 32.
- **Pitch filtering.** The fine version left a median relative RMS
  difference of −77.61 dB on the musical passage. A large effect on
  test tones alone is insufficient reason to spend more CPU by default.

## Reader comparison

The reader probes covered 1,887 tone cases and 10,080 real-file cases.
The latter use 1,680 source files across six ratios, including repeats of
the same pipes with different releases. At unity GrandOrgue reproduced the
input exactly. At 1.125× Aristide tracked the long FIR more closely on
1,614 files. At 1.5× that count fell to 1,008. Error includes attenuation
at the top of the band.

For a 16 kHz tone at 2×, a 48 kHz output cannot carry the intended
32 kHz. GrandOrgue polyphase folded the signal back at full level.
Aristide suppressed it by about 93 dB. Conversely, for a 20 kHz tone
at 1× and 1.0001×, Aristide measured −2.88 and −15.47 dB, GrandOrgue
polyphase 0 and −1.51 dB. Investigate how to preserve unison and smooth
the filter boundary without losing alias rejection. Test real registrations
and render cost before making any production change.

## Limits

No Hauptwerk engine ran here. The Solignac recordings use Aristide's
loader for the original [AVO package](https://hauptwerk-augustine.info/Solgnac_sample.php).
The browser links to external performances for context. For a controlled
comparison the MIDI kit includes all registrations and base keys.

GrandOrgue ran with a private virtual display and audio sink. Two passes
used identical MIDI. Only the second plays in blind tests because the
first captured residual stop noise at the opening. One global timing
correction and one level correction per take preserve local variation.
The two engines differ in live versus offline scheduling, sample handling,
output precision and potentially tuning. A peak check on one exposed
note cannot certify an entire temperament. The GrandOrgue log reported
a cache-write issue for Octavin and a buffer underrun between takes.

The browser study follows the spec's flat dark controls and touch targets.
It sits outside desktop Play. Switching versions retains position but may
briefly pause. Moving among Listen, Report and Results preserves playback.
Changing the pair resets playback and assignments. The player asks for
identification and preference separately. Results stay in the browser and
can be exported. No human preference or listening score is inferred.

## Render cost

Three release runs of the existing ignored `render_budget` stress tests
used 1,305 voice starts in each mode per run with the demo organ. Each
16-second simulation had 2,757 blocks of 256 frames at 44.1 kHz. The
available time per block was 5.805 ms.

| Mode | 99th percentile by run, ms | Over budget by run | Worst block |
| --- | --- | --- | --- |
| Full | 5.331 / 4.047 / 4.885 | 26 / 2 / 0 | 12.705 ms |
| Lite | 1.953 / 2.251 / 2.207 | 0 / 0 / 1 | 6.159 ms |

These diagnostics time offline rendering on a shared machine. The first
run overlapped analysis. They include OS scheduling and have no assertion
about the number of misses. Profile the busiest blocks before adding
effects to the default path. Reproduce with
`cargo test --release --locked -p aristide-server --lib render_budget -- --ignored --test-threads=1 --nocapture`.

## Comparing the two engines

Median absolute differences across the 23 registrations are shown below.
These registrations can reuse pipes and are not independent observations.

| Metric | GrandOrgue vs steady Aristide | GrandOrgue vs its first pass |
| --- | ---: | ---: |
| Treble ratio | 0.216 dB | 0.213 dB |
| Side / mid | 0.136 dB | 0.109 dB |
| First second after release | 0.631 dB | 0.475 dB |
| Decay to −20 dB | 100 ms | 50 ms |

Start with the Flûte harmonique 8′ on I. GrandOrgue remained above
the decay threshold 700 ms longer than Aristide. The GrandOrgue repeat
differed by 100 ms. The flute on II also showed a 500 ms difference
with identical threshold times across GrandOrgue passes. Investigate
release selection, matching and gain before changing the whole organ's
treble balance. These comparisons cannot tell us which sound is preferable.

## Validation

All 46 registration screenshots matched the expected stop selections.
A digital silence check caught a 128-frame gap on the second Clairon
take. Re-recorded it and checked again. The longest run in any accepted
active passage was two frames. The opening partial check found differences
of at most 1.32 cents in magnitude. All 23 MIDI files used in capture
matched the exported scores. Verified all 295 served assets, including
byte ranges for audio, and the 32-score archive. Ran the two listening
checks in muted Chromium over loopback and local files. Reviewed desktop
and touch screenshots, playback continuity through report navigation,
blind assignment, seeking, choices, reveal, results persistence and export.
The full set has 235 pairs. The report and listening controls remain
optional tools outside routine builds.
