# Aristide

An open-source virtual pipe organ, built to render sample sets better than anything
that exists — and to be the first VPO designed for contemporary music: microtonality,
per-pipe addressing, delays and live processing, arbitrary MIDI/audio routing.

Named for Aristide Cavaillé-Coll. GPLv3, free forever.

**Status: pre-alpha, under heavy construction.** See [DESIGN.md](DESIGN.md) for the
architecture and roadmap.

The new UI will be built incrementally from Alex's
[UI and flow spec](docs/design/ui-flow-spec.md). It replaces all earlier UI
design guidance. The first new Tauri desktop increment is in `desktop/`;
the full spec is not yet implemented. See the
[implementation status](docs/progress/2026-09-21-tauri-foundation.md).

## Sample sets

Aristide loads GrandOrgue `.organ` sets and unencrypted Hauptwerk sets (the XML
`.Organ_Hauptwerk_xml` definitions free sets ship in) directly, with Aristide-specific
settings stored in sidecar files that never touch the original set. Encrypted Hauptwerk sample sets are not supported and never will
be — we do not and will not circumvent their protection.

## Organs are files

An Aristide organ is a small TOML file pointing at sample sets elsewhere. It can
wrap one set in three lines, or declare its own manuals and pull stops and whole
divisions from any number of sets — cross-set couplers, renames, compasses, its
own tuning and its own MIDI wiring included. Sources are never modified, and only
the ranks actually used are loaded:

```toml
name = "Frankenorgan"

[sources]
anne = "../sets/st-anne/demo.organ"

[[manual]]
name = "Great"

[[stop]]
from = "anne"
stop = "trompette"
on = "Great"
```

Launching with several sets (`aristide-server a.organ b.organ`) combines them
into one instrument, each keeping its own compass and couplers. The control API
can save the combination as an organ file.

## Building and running

The Tauri desktop shell hosts the existing Rust audio runtime on a dedicated
thread. It connects through native commands, without opening a network port.
The standalone server still exposes the localhost JSON control API.

For the desktop app, install Bun and Tauri's platform prerequisites (GTK 3 and
WebKitGTK 4.1 development packages on Linux), then:

```sh
cd desktop
bun install --frozen-lockfile
bun run desktop
```

This runs the audio engine in release mode. `bun run desktop:build` builds the
standalone executable. `bun run dev` is a browser development preview; it needs
the separate server on port 9669. Use Bun for all frontend dependencies and scripts.

Build dependencies: Rust, `libwavpack`, and ALSA development headers on Linux
(`libasound2-dev` on Debian/Ubuntu, `alsa-lib` on Arch).

```sh
cargo build --release
./target/release/aristide-server path/to/set.organ --list-stops
./target/release/aristide-server path/to/set.organ --stops "montre,prestant"
```

`--list-stops` prints the available stops without opening an audio device.
`--stops` draws stops matching the supplied case-insensitive name fragments;
use names from your set. Existing MIDI assignments and organ-file sound settings
still load. With no path, the server starts with its built-in test tone and
accepts organ loads through the API.

The server requires an audio output device for playback. Useful options:
`--buffer 256` requests a 256-frame buffer, `--gain 0.18` sets the master gain,
`--http-port 9669` chooses the API port, and `--record take.wav` records audio.
Stop with Ctrl+C so the recording's WAV header is finalized.

## Listen without playing

Export separate stereo WAVs with no audio device, MIDI input or running app.

```sh
./target/release/aristide-server --audition Listening path/to/set.organ
./target/release/aristide-server --audition Principals first.organ second.organ --stops "montre,prestant"
```

Choose a new output directory. Open `Listen.m3u8` in a music player or take
individual files with you. Each organ loads separately. Each manual gets
one take per matching musical stop and, for multiple matches, one ensemble
of those stops. `Tracks.txt` lists the exact registrations, base keys, level
adjustments, loader warnings and silent skips. The ensemble is a comparison
of the selection. It can include unusual registrations.

Every 19-second take starts with an exposed note. Repeats begin at 2.15 s,
legato at 3.3 s and chords at 6.7 s. Listen to the room after 12.4 s.
Exports use 48 kHz, 24-bit stereo PCM, a whole-track RMS target of −24 dBFS
and an 80% peak cap. Loudness matching changes the relative level of solo
stops. The original balance is preserved within an ensemble. The fixed
MIDI passage may only partly sound on split or short-compass stops.

The offline renderer loads one full organ into RAM at a time with 16-bit
resident samples. Use sets that fit. It reads source and sidecar settings
without opening your desktop session. Keep recordings local unless the
sample licence permits sharing.

### Open the listening room

Run `bun tools/listen/build.ts Listening` after exporting to `Listening`.
Open `Listening/index.html` in a browser. Keep it with the WAV files.
Alternatively append `--serve` and open the printed loopback URL. Use
`PORT=8744` to choose another port. Playback starts only when requested.
Stars save favourites in this browser. Use the same address to return to them.

A regular audition folder provides Stops and Saved. The curated local
collection also has a tour, paired comparisons and listening studies.
Its recordings and playlists are local and excluded from Git. See the
[listening room notes](docs/progress/2026-12-17-listening-room.md).

### Compare one sound change at a time

Repeat an export with a different destination and one optional study.

```sh
./target/release/aristide-server --audition Original set.organ --stops "trompette"
./target/release/aristide-server --audition Action set.organ --stops "trompette" --study action
```

| Study | What changes |
|---|---|
| `action` | Ranks share a small key-dependent opening and closing delay, with less random timing spread at release. |
| `still` | Disable pressure sag and flow noise for a steady supply. |
| `voicing` | Cut each pipe’s treble shelf by 3 dB. |
| `expression` | Move the manual’s existing swell boxes through the phrases. Unenclosed pipes are unchanged. |
| `wind` | A smaller supply, longer attack demand and more variation in flow use the existing wind model. An explicitly disabled pressure sag stays off. |
| `room` | Four stereo groups in an illustrative rectangular nave replace configured routing and extra reverb. Reverberation already in the recordings remains. |
| `pitch` | A more expensive filter bank keeps small detunings around unison on the same filter and narrows the steps above it. |

These are offline experiments. The original takes are the starting point
for choosing stops. Use lossless WAV for close comparisons.

The optional [blind listening study](tools/ab/lab/README.md) compares
GrandOrgue recordings and Aristide variants at matched loudness. It includes
MIDI scores, release graphs, reader probes and a browser-local results log.
It runs separately from the desktop build and normal test suite.

## Headless control

The JSON API binds to `127.0.0.1:9669` by default. `/` returns 404; no web
page or assets are served. Read `/api/state` for loading status, manual indices,
stop IDs, MIDI assignments, and sound settings. Wait for loading to finish
before playing.

```sh
curl http://127.0.0.1:9669/api/state
curl -X POST 'http://127.0.0.1:9669/api/note?manual=0&key=60&on=1'
curl -X POST 'http://127.0.0.1:9669/api/note?manual=0&key=60&on=0'
curl -X POST http://127.0.0.1:9669/api/panic
```

The note calls address a loaded organ's manual; draw a stop first using `--stops`
or `POST /api/stop?id=<id>&on=1`. Loading, instrument composition, MIDI bindings,
stops, couplers, pistons, tuning, voicing, swell, tremulants, reverb, routing, and
sample-memory settings remain available through the API and TOML files.
The audio comparison scripts in [tools/ab](tools/ab/README.md) also use this API.

Existing organ files remain compatible. Legacy visual metadata is preserved
when editing those files, but no longer drives runtime state or UI endpoints.

## Validation

Ordinary builds run no tests. On pushes to main and pull requests,
[GitHub Actions](https://github.com/macaquedev/aristide/actions) runs only
the quick checks for the paths that changed. New pushes cancel superseded
quick jobs. Documentation changes alone trigger neither job.

- `tools/test-quick.sh` checks held notes, couplers, stop rules, tuning,
  instrument composition, voice allocation, playback and output routing.
  It also checks release selection at the exact hold-time threshold and
  compares a marked recording with a physically trimmed decay at key-up.
  It skips Tauri and sample libraries and uses unoptimised dependencies.
- `cd desktop && bun run test:quick` runs the Playwright tests tagged
  `@smoke` for loading, stop and piston controls, key release during
  navigation, touch editing and routing against simulated responses.
  CI also runs `bun run build`. Install Chromium once with
  `bunx playwright install chromium` from `desktop/`.

### Broader checks

[Full regression tests](https://github.com/macaquedev/aristide/actions/workflows/full.yml)
run on version tags beginning with `v` or via **Run workflow**. Jobs cover
the four Rust libraries with the GrandOrgue demo, the frontend build and
browser suite including design studies, and Chromium driving the Rust server.
Failed browser runs retain traces for seven days. The large Solignac fixture,
native Tauri window, physical MIDI and listening checks stay local.

To check a local GrandOrgue set against its sample boundaries, run

```sh
ARISTIDE_AUDIT_ODF="$PWD/testsets/grandorgue-demo/demo.organ" \
  cargo test --locked -p aristide-server --lib audit_grandorgue_samples -- --ignored --nocapture
```

Use absolute paths separated by the platform's path separator for multiple
definitions. This optional audit decodes every referenced attack and separate
release once per role, checks for conflicting windows on shared files, and
compares attack starts, loop boundaries, release markers and ends against
the organ definition and WAV metadata. It checks the first, middle and last
stereo frames of each separate release against the original recording.
Counts refer to files per role, including WavPack files. The reference rules
come from [GrandOrgue's loader](https://github.com/GrandOrgue/grandorgue/blob/25a2934/src/grandorgue/sound/providers/GOSoundProviderWave.cpp#L140-L181).
This checks the decoded samples before mixing. Listening comparisons still
matter for judging the sound of a registration.

On Linux, `tools/e2e/live.sh` runs the live suite with a temporary copy of
the GrandOrgue demo, isolated settings and silent ALSA output. It checks
engine state through the API, including held notes and Panic. Install desktop
dependencies and Chromium first. The regular browser command skips these tests.

The Rust test profile checks the audio produced by stress tests. To measure
release performance on an idle machine, run the timing tests serially.

```sh
cargo test --release --locked -p aristide-server --lib -- --test-threads=1 --nocapture \
  mass_release_stays_under_block_budget full_organ_coupled_tutti_is_realtime \
  spam_stress_output_is_clean_and_realtime
```

### Local workspace checks

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cd desktop
bun run build
bun run test
```

Tests render audio without needing an output device. Sample-set integration
coverage uses the local GrandOrgue and Hauptwerk fixtures described in
[CLAUDE.md](CLAUDE.md).
