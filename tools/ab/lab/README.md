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

## Optional concert programme

Keep performance files and audio local. The study uses these SCPOP archive
files with the original demo playlist above. Save the selected MIDI files
under `reference/Lab/music/` with the short names in the table.

| Input | Archive selection | Player |
| --- | --- | --- |
| piece0.mid | [BWV 542, Fuga, SCPOP 2K](https://www.organosandomenicorieti.it/scpop/JSBach.htm) | R. Diodati |
| piece1.mid | [BWV 565, SCPOP 2K](https://www.organosandomenicorieti.it/scpop/JSBach.htm) | R. Diodati |
| piece2.mid | [BWV 645](https://www.organosandomenicorieti.it/scpop/JSBach.htm) | R. Diodati |
| piece3.mid | [Franck Choral III, first version](https://www.organosandomenicorieti.it/scpop/romantic.htm) | R. Diodati |
| piece5.mid | [Franck Cantabile](https://www.organosandomenicorieti.it/scpop/romantic.htm) | A. Amici |
| piece6.mid | [Widor Toccata](https://www.organosandomenicorieti.it/scpop/romantic.htm) | W. Shattuck, sequenced |

Install Python's mido package in your analysis environment. Run from the
repository root with fresh output filenames. The Rust renderer refuses
to overwrite existing WAVs.

```sh
python3 -B tools/ab/lab/repertoire.py
cargo test --release --locked -p aristide-server --lib render_repertoire -- --ignored --nocapture
```

The script extracts key events and maps channels to the demo manuals.
It exchanges the two hand keyboards for Wachet auf so the chorale uses
the reed. It drops Roland setup messages, out-of-range keys, duplicate
holds and unmatched releases. The tempo map is applied before rounding
to milliseconds. Velocity is fixed at 100. The Toccata in D minor uses
its opening, the others use closing passages. No control changes or
attempt to recreate the original registration. Each excerpt carries
350 ms of lead-in and six seconds after the last release.

Record each numbered MIDI file, e.g. `0.mid`, to the corresponding
`0.raw` in that directory with GrandOrgue using the isolated procedure
above. Use the stop numbers in program.json against the original solo
playlist. Check channel 1 pedal, 2 first manual and 3 second manual
in the private session. Capture 600 ms before and after the MIDI file.
Rebuild report.py and the listening room as above. Omitting the music
directory keeps the diagnostic-only build available.

### Isolating the pitch of the recorded release

The optional **Music · Release pitch** pair uses two steady-wind
Aristide renders from before the synthetic pitch drop was removed.
The historical baseline lowers pitch after key-up when the
source has an embedded release and a measured period. The other leaves
the recorded bend alone. Both retain the playback transpositions of the
demo organ, release alignment, decay compensation and release timing.
Separate external release files use a different path in the engine.

Current playback preserves the recorded pitch movement. To reproduce
both historical sides, use a disposable checkout of `c00c3ae` with its own
target directory. Copy the programme and playlist into that tree and link
the local testsets. Render the baseline there. In the copy only,
set the local `cents` in `arm_release_bend` to `0.0` and restrict the
`render_repertoire` loop to `[Study::Still]`. Run the release test above.
Copy its six `N-Still.wav` files into the original music directory as
`N-Unbent.wav`. Rebuild the report and restart the listening room.
No MIDI or raw GrandOrgue recapture is needed.

If any unbent files are present, the builder requires all six. It checks
that the two recordings agree up to the first key release after compensating
for their different WAV export gains, then verifies that they diverge. The
blind player matches integrated loudness, as for the other comparisons.

### Testing pitch during fast playing

**Music · Pipe tuning** compares steady wind in both versions. Both use
the normal release treatment. The experiment applies the same rule to
all ranks in these six excerpts. It moves each declared pitch offset
75% of the way toward +13 cents relative to that pipe's own nominal
frequency. This centre is specific to the demo (median declared offset
12.92 cents over the sampled note starts). It is not a general tuning
recommendation. Existing octave and mutation relationships still come
from the organ definition.

To reproduce in a disposable copy start with the unchanged engine,
restrict the repertoire loop to Study::Still, and insert these lines
just before `send(start.command())?` in audition.rs.

```rust
let shift = 0.75 * (13.0 - start.spec.home_cents as f64);
start.spec.rate *= aristide_model::units::cents_to_ratio(shift) as f32;
```

Collect the results as `N-Tight.wav` under the local music directory.
For pieces 0 and 6 also render both conditions at half tempo by
doubling every event timestamp in the iterator passed to render_events.
Set the duration to `2 * piece.duration - 6000` ms so the post-roll stays
six seconds. Keep the renderer and sample rates unchanged. Save as
`N-Slow.wav` and `N-SlowTight.wav`. Rebuild as above. The lab requires
all ten files if the tuning comparison is present.

## Release joins

Run `OPENBLAS_NUM_THREADS=1 python3 -B tools/ab/lab/joins.py` with NumPy,
SciPy, wvunpack and the three 44.1 kHz WavPack sets named in `RANKS` under
`testsets/`. This standalone experiment writes `target/release-joins.csv`.
It never opens an audio device.

For each eligible file, compare stereo power in the 10 ms after its cue
with the preceding 10 ms. Repeat that measurement after joining a different
stretch of the same pipe to the tail. A uses a 10 ms smoothstep crossfade.
B adds a shared stereo gain of up to 3 dB to compensate for cancellation.
Both use the same phase search over one period of the strongest partial.
The live engine and the Widor render can estimate phase differently.

Each row averages three absolute errors in dB relative to the original
change. Lower is closer. Held trials start the join 250, 500 and 750 ms
before the original cue. For Norrfjärden's separate layers, try 100, 120
and 140 ms into the main sample for rel00150 and 170, 200 and 230 ms for
rel00500. These durations model playing the passage. They do not specify
how long the player held a key during recording. Exclude generated Piteå
layers and files without a single cue and enough surrounding audio.

The unit is a sample file, including alternate takes and split keys.
A cue marks the sample editor's transition. The measurement cannot tell
whether that point coincided with the physical key lift, whether a file
was edited, or whether the tone and decay sound natural in the room.

## Short-note release experiment

Run from the repository root with NumPy, SciPy, symlink support and the
Bygdsiljum, Jukkasjärvi NC and Piteå MHS sets at the paths in
`release_fit.py`. Choose an unused output directory. Omit the
`--widor` option to run just the isolated notes without the private score.

```sh
lab="$PWD/target/release-study"
python3 tools/ab/lab/release_fit.py "$lab" prepare --widor reference/Lab/music/program.json
ARISTIDE_RELEASE_LAB="$lab" cargo test --locked --release -p aristide-server --lib render_release_pairs -- --ignored --nocapture
python3 tools/ab/lab/release_fit.py "$lab" fit
python3 tools/ab/lab/release_fit.py "$lab" test
```

The ignored renderer uses the organ's own tuning reference and fixed gain.
It renders normal release selection and a second pass with separate releases
removed in memory. Bygdsiljum needs Y/N tremulant flags in a local fixture
copy. The originals stay intact. Training reads only Jukkasjärvi and
Bygdsiljum. Testing reads the frozen model and Piteå.

With the Widor option, A.wav uses dedicated releases, B.wav uses the current
embedded-tail processing and C.wav adds the fitted gain to B per note before
mixing. These three files sum isolated performances, so repeated notes
can have different attack history from a continuous render. The separate
original.wav and longer.wav use continuous engine playback with dedicated
releases. Only key-up timing changes. Files here are at measurement gain.
The local web comparisons match each clip to −23 LUFS.

### Results on 17 December 2026

Each organ played 15 keys at 50, 90 and 130 ms holds. The fit uses the
median level difference near six times after release for each hold,
averaged across the training organs, bounded to ±6 dB and interpolated
in time and hold length. Gain returns to unity at 700 ms. The correction
is applied to the whole registration for one note. It has no access to
individual pipe signals or phase.

Mean absolute level error in 20 ms stereo RMS windows during the first
420 ms after key-up, keeping windows within 45 dB of the last 40 ms
before key-up on the reference. Each note has equal weight.

| Registration | Current | Fitted | Closer with fit |
|---|---:|---:|---:|
| Jukkasjärvi NC, training | 3.715 dB | 2.497 dB | 37/45 |
| Bygdsiljum, training | 2.831 dB | 1.858 dB | 40/45 |
| Piteå, held out | 2.568 dB | 3.386 dB | 8/45 |
| Piteå, Widor notes | 1.917 dB | 3.347 dB | 6/56 |

The gain correction failed to transfer. For example, 300–420 ms after
a 90 ms note, the dedicated take was typically 6.8 dB louder than the
current simulation on Jukkasjärvi and 2.7 dB louder on Bygdsiljum.
On Piteå it was 1.9 dB quieter. Keep the model offline. All three organs
share a producer. These numbers measure envelope similarity to the
engine playing a dedicated take. They cannot establish perceived quality
or fidelity to an independent performance in the building.

The first 40 notes of Widor had a median key-up gap of 69 ms. Holding
each until 23 ms before the next attack, capped at 120 ms total, reduced
that median to 23 ms. In the continuous render, the median level drop
from the final 25 ms of the original hold to the 15 ms before the next
attack fell from 2.43 dB to 0.50 dB. This isolates a possible contributor
to the perceived cutoffs. It does not rule out a release splice problem.

### Uninterrupted recording reference

Run from the repository root with NumPy, libwavpack and the five local
sets listed in `recording_reference.py`. The example opens no audio device.

```sh
cargo build --locked --release -p aristide-server --example recording_reference
python3 tools/ab/lab/recording_reference.py target/recording-reference.csv
```

Start one voice at the recording's native rate and send StopVoice at
the last WAV cue without stagger. Keep source levels. Compare four
renders with the uninterrupted stereo file distributed by the producer.

* **Straight** plays through key-up without a loop. The residual is the
  RMS of the waveform difference relative to the source over the full file.
* **Join** extends the first loop to EOF in memory, exercising the
  embedded release splice without first jumping back in the recording.
  Changing loop extent can also affect period estimation.
* **Loop** uses the first recorded loop. A loop ending after the cue may
  wrap only during the crossfade or never wrap.
* **Padded** repeats Loop with one second of zeros appended in memory,
  then discards the extension. This changes the end-of-file measurement.
  The holds exceed the room charge threshold and playback is at unity
  rate. The probe requires identical pre-release audio between Loop and
  Padded. With the extra decay removed, their first 400 ms of release
  should also agree for these recordings.

For each splice, subtract the source level from the rendered level in
20 ms stereo RMS windows. The CSV gives the signed first window, mean
absolute error over 0–400 ms, and signed mean over 100–400 ms. Negative
values mean quieter playback. A phase change alone can produce a large
waveform residual, so the splice comparison uses levels. It cannot
detect every click or tell whether the timbre is convincing.

#### Baseline before removing extra decay on 18 December 2026

Medians across eight keys per principal rank (4′ at Bygdsiljum, 8′
elsewhere). The last three columns show mean absolute level error in dB.

| Organ | Straight residual (dB) | Join | Loop | Padded |
|---|---:|---:|---:|---:|
| Jukkasjärvi NC | −93.0 | 2.64 | 2.38 | 0.39 |
| Bygdsiljum | −86.0 | 0.11 | 0.23 | 0.23 |
| Norrfjärden | −78.3 | 0.27 | 0.34 | 0.35 |
| Piteå | −71.6 | 1.70 | 1.60 | 0.46 |
| Bureå | −84.3 | 0.65 | 0.58 | 0.48 |

At 100–400 ms, the median signed Loop difference was −2.96 dB at
Jukkasjärvi and −2.04 dB at Piteå. Padding changed these to −0.20
and +0.44 dB. The old engine attenuated some embedded tails well before
EOF. Padding is a diagnostic control. It can leave an audible cut at
the actual end, which this 400 ms measure does not score.

The probe bypasses organ definitions, registration, separate short
releases, streaming and the output device. It cannot establish the
cause of a fast-passage artifact or fidelity to the building.
