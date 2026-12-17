#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -s) == Linux ]] || { echo 'Run this preview inside Linux.' >&2; exit 1; }
cargo build --release --locked
export MOONNOTES_HOME="${MOONNOTES_HOME:-$(mktemp -d "${TMPDIR:-/tmp}/moonnotes-linux-preview.XXXXXX")}"
printf 'Preview library: %s\n' "$MOONNOTES_HOME"
exec "${CARGO_TARGET_DIR:-target}/release/moonnotes"
