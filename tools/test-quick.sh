#!/usr/bin/env bash
# No LTO, Tauri, sample libraries or audio devices needed.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test --locked --lib --config 'profile.dev.package."*".opt-level=0' -- \
  console::tests:: rule::tests:: scala::tests:: instrument::tests:: \
  bank::sample_checks:: separate_release_skips overlapping_release_keeps \
  separate_releases_select_by_hold_time loops_releases_and_midi_key \
  tests::allocation:: tests::buses:: tests::playback::
