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
