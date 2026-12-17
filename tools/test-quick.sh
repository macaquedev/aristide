#!/usr/bin/env bash
# No LTO, Tauri, sample libraries or audio devices needed.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test --locked --lib --config 'profile.dev.package."*".opt-level=0' -- \
  console::tests:: rule::tests:: scala::tests:: instrument::tests:: \
  tests::allocation:: tests::buses:: tests::playback::
