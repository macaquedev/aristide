# Offline reader comparison

These optional probes measure **components**. They bypass the console,
tuning, releases, room, mixer and audio device. Run from the repository
root with both test sets, Python with NumPy/SciPy, FFmpeg, a C++17
compiler and a local GrandOrgue source checkout. The measured checkout
was 25a2934c2f0bbc86140fdde7473084aa40143227 (3.17.2-1). Use the normal
little-endian target directory.

```sh
cargo build --release --locked -p aristide-engine --example probe_reader
g=/path/to/grandorgue/src/grandorgue
g++ -std=c++17 -O3 -I"$g" tools/ab/lab/go_reader.cpp \
    "$g/sound/playing/GOSoundResample.cpp" -o target/go-reader
OPENBLAS_NUM_THREADS=1 python3 -B tools/ab/lab/sweep.py
```

The probes read float32 frames from a pipe. GrandOrgue uses its own
ResamplingPosition and both ResampleBlock implementations. Offset the
polyphase input by three samples so that phase zero lands on the same
frame in every reader. Aristide uses its regular SincTables. Every speed
is source frames per output frame. The optional examples and the scripts
are outside the normal build.

The script replaces two CSVs under ignored `reference/Lab/`.

- `tones.csv` gives total output level relative to input in dB, from a
  quadrature pair of sines at 48 kHz. For intended frequencies above
  Nyquist this measures leakage, including aliases. The folded frequency
  is the ideal first fold, and total energy includes other products. The
  probe does not separately resolve individual sidebands or pitch drift.
- `pipes.csv` gives RMS residual relative to reference in dB (more negative
  means smaller error, reported floor −160). Tests use channel one, with
  up to 33,280 frames per file and guarded edges. All six speeds are
  representable exactly by both phase accumulators. At 1× the reference
  is the input. Otherwise SciPy resample_poly uses a symmetric FIR of
  128 times the decimation denominator plus one taps and Kaiser beta 12.
  The cutoff is the lower Nyquist, so near-band roll-off contributes to
  the residual. At extreme speeds a weak remaining reference can inflate
  relative error. Results pool repeated pitches and release lengths.
  No independence, psychoacoustic weighting or preference is implied.

The 48 kHz tag supplied to the Aristide sample constructor is immaterial
to direct frame-position reads. Real-file tests compare ratios, with no
extra sample-rate conversion. Source WAVs stay local.

## Blind listening collection

This is an optional, fixture-specific study. It needs the two local sample
sets, both reader CSVs, a GrandOrgue installation with isolated recording,
and a listening room under `reference/`. Keep the raw captures local. Run
from the repository root. Use a new directory for each audition.

```sh
cargo build --release --locked -p aristide-server
for study in original repeat still wind action voicing expression room pitch
do
    set -- --study "$study"
    case "$study" in original|repeat) set -- ;; esac
    ./target/release/aristide-server --audition "reference/Lab/$study" \
        testsets/grandorgue-demo/demo.organ \
        'testsets/avo-solignac/OrganDefinitions/Solignac orig.Organ_Hauptwerk_xml' \
        "$@"
done
python3 -B tools/ab/lab/score.py
python3 -B tools/ab/lab/measure.py
```

The score exporter mirrors the events in `audition.rs`. It uses each
take's base key from Tracks.txt. The archive includes registrations,
channels and notes for 32 takes. The original Solignac definition uses
the Hauptwerk sample format. The nine corresponding takes are Aristide
renders. A comparison with the Hauptwerk engine still requires recordings
from an actual installation.

For the GrandOrgue side use the same demo.organ, original tuning, all
shutters open, no couplers, 48 kHz, 16-bit loading, polyphase interpolation
and release scaling. Use the 23 demo files in scores.zip. Cancel, draw
the listed registration, wait for any stop noises to settle, start
capture, wait 600 ms, play the entire file, wait another 600 ms, stop.
Save stereo interleaved little-endian float32 at 48 kHz as `01.raw` through
`23.raw` under `reference/Lab/goRaw/`. Repeat in `reference/Lab/quiet/`.
Route **only to a private virtual sink**, with the monitor recorder on
that sink. Do not use the system playback device. This step is external
to the scripts. The study used GrandOrgue 3.17.2, ALSA MIDI, 128-frame
buffers and a private PulseAudio null sink with 16-bit output. Only the
second pass enters the listening pool. If the original MIDI files exist
in `reference/Lab/midi/`, the exporter also checks them byte for byte.

```sh
python3 -B tools/ab/lab/measure.py goRaw pilot
python3 -B tools/ab/lab/measure.py quiet go
python3 -B tools/ab/lab/report.py
bun tools/listen/build.ts reference --serve
# From a second shell, with desktop's Playwright installed
node tools/ab/lab/check.cjs http://127.0.0.1:8743/
```

Open http://127.0.0.1:8743/Lab/index.html or the generated HTML file
directly. The server uses the generated public.json list of processed
assets. The raw captures, machine paths and local browser history stay
out of that list. Personal results live in browser storage per origin.
Export them before changing browser, host or port. The ABX page hides
assignments in its normal interface. Developer tools can expose them.

### Measurement notes

- One delay per external take maximises correlation of 40 ms changes in
  smoothed log power. Search 400–899 ms in 1 ms steps over the musical
  phrase. This leaves local timing differences intact. The 19 s crop
  gets a closing fade and the audition export's RMS target and peak cap.
- FFmpeg measures integrated LUFS and true peak. Playback attenuates
  the louder take by the difference. The WAVs and residual columns
  precede this adjustment. Differences between live and offline
  performances include phase, timing, precision and tuning. Their
  sample residual is a poor guide to audibility.
- The measurements cache is keyed by WAV hash. Clear the generated
  `reference/Lab/metrics/` cache after changing metric definitions.
  The report verifies WAV hashes, repeat equality, quiet lead-ins
  and absence of digital silence runs of 1 ms or more from 0.3–12.4 s.
  The latter is a limited dropout check.
- controls.csv searches within ±1% of Aristide's strongest spectral
  peak in the 0.6–1.6 s opening for the largest GrandOrgue peak there.
  Frequencies are sampled at 0.1 Hz using a zero-padded Hann window.
  This checks gross pitch alignment of one partial. It cannot establish
  identical temperament. The pilot comparisons use only the chord and
  release windows because the pilot includes stop changes near the start.
