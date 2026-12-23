#!/usr/bin/env python3
"""Writes assets/releases/<version>.md, the notes Settings › Changelog shows (compiled in), from a
release's dist/notes-<version>.md: its English section, with the release date (today
unless given) and the library layout this version writes (store::FORMAT, read from the source).
Run on the release branch before building the packages, then commit the file there and on main.

Each point (a line starting "- **…**", other than a catch-all Also / Other) needs, on the line under it,
the one line the update card shows for it; with its heading it should fit the
sidebar's default width (about 38 letters), longer is cut:
  - **Paste**: answers copied from an AI's page no longer bring empty lines; …
    <!-- card: No more empty lines from AI answers -->
Write the points most felt first (new features, the fixes most asked for): the card shows the first six.

usage: scripts/release-notes.py <version> [dist/notes-<version>.md] [--date yyyy-mm-dd]
"""
import datetime, pathlib, re, sys

root = pathlib.Path(__file__).resolve().parent.parent
args = [a for a in sys.argv[1:] if not a.startswith('--')]
if not args: sys.exit(__doc__)
version = args[0]
notes = pathlib.Path(args[1]) if len(args) > 1 else root / 'dist' / f'notes-{version}.md'
date = sys.argv[sys.argv.index('--date') + 1] if '--date' in sys.argv else datetime.date.today().isoformat()
text = notes.read_text()
en = re.search(r'^## English\n(.*?)(?=^## |\Z)', text, re.S | re.M)
if not en: sys.exit(f'{notes}: needs an "## English" section')
missing, long = [], []
lines = en.group(1).splitlines()
for i, line in enumerate(lines):
    m = re.match(r'- \*\*(.+?)\*\*', line)
    if not m or m.group(1).rstrip(':') in ('Also', 'Other', 'Others'): continue
    card = re.match(r'\s+<!--\s*card:\s*(.+?)\s*-->\s*$', lines[i + 1]) if i + 1 < len(lines) else None
    if not card: missing.append(m.group(1))
    elif len(m.group(1) + card.group(1)) > 40: long.append(f'{m.group(1)}: {card.group(1)}')
if missing: sys.exit(f'{notes}: these points have no "<!-- card: … -->" line under them (the update card shows it):\n  ' + '\n  '.join(missing))
for l in long: print(f'note: a long card line, cut with an ellipsis in a narrow sidebar: {l}', file=sys.stderr)
fmt = re.search(r'pub const FORMAT: u32 = (\d+);', (root / 'crates/core/src/store.rs').read_text()).group(1)
out = root / 'assets' / 'releases' / f'{version}.md'
out.write_text(f'---\nversion: {version}\ndate: {date}\nformat: {fmt}\n---\n\n## English\n\n{en.group(1).strip()}\n')
print(f'{out.relative_to(root)}: {len(re.findall(r"^- ", en.group(1), re.M))} points, format {fmt}, {date}')
