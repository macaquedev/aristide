# Where the high D comes from · 17 December 2026

The [BWV 542 excerpt](2026-12-17-release-pitch.md) plays MIDI 74 on
manual I at 1.304 s. Two voices sounding D6 there already differ by
about 7 cents in the supplied audio. This is a property of this pair
of samples. It cannot establish what the physical organ sounded like
at the recording session or explain a listener's preference by itself.

## Why the demo uses F♯

The [GrandOrgue 3.17.2-1 demo package](https://github.com/GrandOrgue/grandorgue/tree/3.17.2-1/packages)
contains only F♯ and G for each sampled octave of Montre8 and Gamba8.
The definition alternates the two sources across neighbouring keys.
A single Montre F♯6 supplies D, E, F♯, G♯, A♯ and C at different speeds.
This keeps the demo small and repeats the same attack and tuning
across multiple keys. The definition also reuses recordings across stops.

- Prestant 4′ uses Stop105 Pipe039, a reference to Stop101 Pipe063,
  Montre8/090-F#.wav (demo.organ lines 1147 and 736–737).
- Plein jeu III uses Rank001 Pipe039, Gamba8/090-F#.wav for one
  component (lines 1305–1307). Other mixture components sound too.
- Both specify −400 cents. In original tuning the two play at the same
  speed ratio of 2^(−4/12), or 0.729212 source frames per output frame
  at 44.1 → 48 kHz. Their frequency ratio survives transposition.

## Measuring the files and both players

Both test directories matched the upstream definition and both compressed
samples byte for byte. Decoded the WavPack files with wvunpack. The WAV
smpl fields describe MIDI 90 plus 4.10 and 11.13 cents respectively.
Measured the audio independently of those tags.

| Stage | Montre → Prestant | Gamba → Plein jeu | Gap |
| --- | ---: | ---: | ---: |
| Distributed F♯ samples | 1483.30 Hz | 1489.49 Hz | 7.21 cents |
| Predicted after −400 cents | 1177.30 Hz | 1182.21 Hz | 7.21 cents |
| Aristide, steady wind | 1177.30 Hz | 1182.21 Hz | 7.21 cents |
| GrandOrgue 3.17.2-1, one take | 1177.75 Hz | 1182.27 Hz | 6.63 cents |

Held key 74 for four seconds, one stop at a time. Used the unmodified
ignored render_repertoire test with stops [12] and [13] separately,
events [[350,1,74,1],[4350,1,74,0]] and duration 10350 ms. Captured
GrandOrgue via MIDI channel 2 into a private 48 kHz stereo null sink.
GrandOrgue's shifts of +0.66 and +0.08 cents are consistent with its
[optional random speaking variation](https://github.com/GrandOrgue/grandorgue/blob/3.17.2-1/src/grandorgue/sound/GOSoundOrganEngine.cpp#L256-L263)
of roughly ±1 cent. One take cannot prove the cause of those small shifts.

For each output take, analyse 0.3–2.8 s after onset, before release.
Multiply both window boundaries by 2^(−4/12) for the source. Apply a
Hann window, zero-pad to 524288 frames, sum stereo spectral power and
interpolate the peak using three log-power bins within ±30 Hz of 1480
or 1175 Hz respectively. Precision indicates agreement over that window.
The frequencies vary slightly over time. Over just 20–185 ms Aristide
also matched the source prediction, approximately 1177.6 and 1182.4 Hz.
These are isolated measurements, not two resolved peaks in the fugue mix.

The demo credits Lars Palo and identifies the builder as GrandOrgue
contributors. The supplied files are edited, looped samples. No session
masters or record of these pipes sounding together was established.
For a follow-up the local Solignac original definition lists a dedicated
02-Prestant4/074-d.wav (sample 381). Verify its actual routing before
comparing that performance. No playback or tuning settings changed.
