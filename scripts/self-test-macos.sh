#!/bin/bash
# Release self-test of a macOS package: unpacks the zip scripts/release.sh
# made into a fresh folder (spaces and CJK in its path, as users' have) and
# runs the app's built-in checks (src/selftest.rs) on a temporary library.
# Never touches the default library (~/Documents/MoonNotes Notes or MoonNotes). Usage:
#   scripts/self-test-macos.sh <moonnotes-…-macos-<arch>[-unsigned].zip> [output dir]
# The output dir (default: a new temporary one) gets report.json, logs and,
# for a failed scenario, its screenshot. Exit code 0: every scenario passed.
set -euo pipefail
zip=${1:?usage: self-test-macos.sh <package.zip> [output dir]}
out=${2:-$(mktemp -d "${TMPDIR:-/tmp}/moonnotes-self-test.XXXXXX")}
mkdir -p "$out"
out=$(cd "$out" && pwd)
place=$(mktemp -d "${TMPDIR:-/tmp}/moonnotes self test.XXXXXX")
trap 'rm -rf "$place"' EXIT
# unzip, as third-party tools do: stray `._*` entries would break the seal.
unzip -q "$zip" -d "$place"
# The zip keeps the bundle's name from before 0.2.1 (MoonNotes.app since): older updaters look for it.
app="$place/MoonNotes.app"
codesign --verify --deep --strict "$app"
# A notarized package also passes Gatekeeper as downloaded.
if codesign -dv "$app" 2>&1 | grep -q '^TeamIdentifier=[A-Z0-9]'; then
  spctl --assess --type execute "$app"
fi
# The command line is the app's binary by another name (a link, src/main.rs `cli_args`).
[ -L "$app/Contents/MacOS/moonnotes" ] && MOONNOTES_NO_TELEMETRY=1 "$app/Contents/MacOS/moonnotes" version | grep -q '^moonnotes [0-9]' || { echo "Contents/MacOS/moonnotes does not run as the command line" >&2; exit 1; }
status=0
"$app/Contents/MacOS/moonnotes" --self-test "$out/run" "$out/report.json" || status=$?
echo "self-test output: $out"
exit "$status"
