# An offline listening library · 17 December 2026

Use [the audition command](../../README.md#listen-without-playing) to render
an organ without starting device I/O or a server. The score clock drives
attack selection and timed holds. Each take resets voice history. Export
reads one set into memory at a time and needs a new destination. This is
a CLI feature. No desktop controls or imported files changed.

## Choosing sounds

The local listening export contains 28 solo stops and four manual ensembles
from the GrandOrgue demo and original Solignac. Each of the 32 files passed
checks for 19 seconds of stereo audio at 48 kHz, peak headroom, target
level, silent lead-in, fade to zero and sound in all four sections. A
first run missed the beginning of the treble-only Solignac Cornet. Solo
takes now probe the keys that speak. That Cornet starts the score at key
61 and the demo Cornett at 53. Compare colour with that difference in mind.

The one-off local tour alternates the demo with Solignac every four seconds
for Bourdon, Prestant, flute, cornet and contrasting reeds, then compares
principal choruses at 40 and 49 seconds. The tour, portable MP3 copy and
additional playlists live under ignored `reference/`. The CLI generates
the original WAVs, registration notes and a playlist. It does not publish
recordings or generate the curated tour.

## Real organs as references

The [Solignac sample producer](https://hauptwerk-augustine.info/Solgnac_sample.php)
describes wet stereo recordings of a small French-style organ with about
five seconds of room reverberation. Leave added reverb off when assessing
the original room. Compare one second of steady key 60, starting 500 ms
after attack, against each source WAV. With a Hann window, the strongest
spectral bin was within 1 Hz of the source on Bourdon, Prestant, Flûte and
Voix Humaine. The latter's strong component near 2,735 Hz is in the recording.

For a wider comparison, decode stereo to 48 kHz and split into 100 ms windows.
Keep windows within 20 dB of the loudest by mean square. Take the median of
10 log10 of the 2–8 kHz to 100 Hz–2 kHz power ratio, with a Hann window and
both channels' powers summed. Use the complete published excerpts and seconds
6.7–12.4 of the rendered choruses.

| Recording | Upper to lower band |
|---|---:|
| [Gaillac, Saint-Michel, Plein jeu](https://www.gaillac-cavaillecoll.fr/enregistrements.html) | −5.5 dB |
| [Bordeaux, Sainte-Croix, Gustav Leonhardt, tracks 1 and 11](https://classical.music.apple.com/fr/album/1572108335) preview excerpts | −8.7 and −8.1 dB |
| Solignac, Bourdon 8′, Prestant 4′, Doublette 2′ and Plein Jeu | −7.1 dB |
| Demo, Montre 8′, Prestant 4′ and Plein jeu III | −12.9 dB |

Also measured Gaillac's Hautbois/Cromorne dialogue and Bordeaux's track 3
preview at −16.7 and −23.0 dB. The abbeys offer related French registration
and acoustic references. Their instruments, music, microphones, mastering
and listening positions differ. These figures describe specific recordings.
They cannot determine a preference or provide a target EQ curve. Analysis
was silent and no third-party performance audio is included in the exports.

## Engine and validation

- Reserved command capacity for Panic, bounded the callback's queue drain
  and skipped unused trailing voice slots. Tested sounding and delayed
  cancellation and subsequent playback. Ordinary commands can still overflow.
- Extended filtering to 8×. The audit's 4 kHz input at 8× now folds back
  at −92.77 dB instead of −0.18 dB. Above 8× the final filter remains fixed.
  The wider stream overlap invalidates the old generated cache. A deterministic
  audible test pipe replaces a random choice that sometimes failed the tail
  energy assertion even before comparing the two outputs.
- Rendered five registrations in each of the original and four study
  configurations. Verified all study renders differ from the corresponding
  original and meet level and peak checks. The optional fine filter's 20 kHz
  response changed from −0.375 to −0.373 dB across 1× to 1.0001×. Its
  difference on demo tracks was 74–86 dB below the original signal. Use
  `cargo test -p aristide-engine --lib -- fine_filter --ignored --nocapture`
  for that synthetic check. No change to normal unison filtering.
- Action, wind and room are listening experiments. Timing offsets and supply
  parameters are illustrative. The room has four positions, first-order
  reflections and a synthetic diffuse tail. A measured hall, editable
  placement per pipe, live spatial rendering and listening validation remain
  open. No claim of better subjective sound.
- 100 ordinary engine tests passed, plus the opt-in filter check. The
  console, startup and audition checks passed. An experimental stereo SIMD
  change was left out after inconclusive timings under concurrent compilation.
  Final six serial release checks passed with LTO disabled. Coupled tutti
  averaged 53.2% of real time but peaked at 7.00 ms against 5.33 ms. Mass
  release peaked at 1.80 ms and rapid play averaged 46.1%. Hardware latency
  and worst-case live polyphony remain unverified.
