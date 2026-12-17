# Solignac · BWV 542 · 17 December 2026

Open [Music](http://127.0.0.1:8743/?piece=542) in the local listening
room. The two Solignac takes use Aristide, steady wind and the original
definition. A draws Bourdon 8′ and Prestant 4′. B adds Doublette 2′ and
Plein Jeu. The second row compares the earlier Aristide demo render with
B. Registrations, compass, acoustics and tuning differ between instruments.

R. Diodati's excerpt has two manual tracks and a pedal track. Solignac
orig has one manual with pedal coupling. Send all three tracks directly
to that division, including bass notes above the pedal compass. Overlapping
unisons hold until the last release. This leaves 296 distinct attacks.
The passage around 13–17 seconds is useful for comparing quick notes.

The supplied meantone XML lists 392.993 Hz for note 69. Aristide estimates
416.048 Hz from the set's pipe metadata. Kept Original tuning without
loading that separate table or tightening individual pipes. A stereo
Hann spectrum of the high D at 1.324–1.489 seconds gives peaks near
556.5 and 1113.5 Hz in both renders, consistent with the dedicated
Bourdon and Prestant samples. This does not identify an exact temperament.

With the local [lab performance manifest](../../tools/ab/lab/README.md)
and Solignac installed, regenerate from the repository root with

```sh
cargo test --release --locked -p aristide-server --lib render_solignac -- --ignored --nocapture
bun tools/listen/build.ts reference --serve
```

The ignored render passed. Both exports are 40.296 seconds at 48 kHz,
stereo PCM24 with −24 dBFS RMS and peaks below 0.4 full scale. Reviewed
desktop and phone screenshots. Exercised the deep link, playback, seeking
and switching in muted Chromium with tools/listen/check.cjs. Audio stays
local. No production engine changes.
