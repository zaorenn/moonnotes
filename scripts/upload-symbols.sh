#!/bin/zsh
# A release's debug files to the private R2 bucket moonnotes-symbols (never the public downloads),
# where services/stats/symbolicate.mjs finds them to resolve crash reports (src/crash.rs).
#
#   scripts/upload-symbols.sh <version> <os>-<arch> <file>...
#     macos-aarch64 / macos-x86_64: the dSYM zip scripts/release.sh leaves (dSYM-moonnotes-…zip) or a moonnotes.dSYM folder
#     windows-x86_64: moonnotes.exe and moonnotes.pdb from target\dist
#     linux-x86_64:   moonnotes (as built, before the AppImage strips it) and moonnotes.dwp
#     android-aarch64: libmoonnotes.so before stripping
# Stored as <version>/<os>-<arch>/<name>; DRY_RUN=1 only prints.
set -eu
[ $# -ge 3 ] || { sed -n 2,11p "$0"; exit 2; }
version=$1 target=$2; shift 2
cd "$(dirname "$0")/../services/stats"
put() { # <file> <name>
  echo "→ moonnotes-symbols/$version/$target/$2 ($(du -h "$1" | cut -f1))"
  [ "${DRY_RUN:-0}" = 1 ] || npx -y wrangler@4 r2 object put "moonnotes-symbols/$version/$target/$2" --remote --file "$1" >/dev/null
}
for f in "$@"; do
  case "$f" in
    *.dSYM|*.dSYM/) tmp=$(mktemp -d); ditto -c -k --norsrc --keepParent "${f%/}" "$tmp/moonnotes.dSYM.zip"; put "$tmp/moonnotes.dSYM.zip" moonnotes.dSYM.zip; rm -rf "$tmp" ;;
    *dSYM*.zip) put "$f" moonnotes.dSYM.zip ;;
    *) put "$f" "${f:t}" ;;
  esac
done
