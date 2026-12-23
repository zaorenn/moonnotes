#!/usr/bin/env python3
"""List the interface's strings (src/l10n/), as JSON: each English key and where it is used.

    python3 tools/l10n/keys.py                # every key
    python3 tools/l10n/keys.py --missing tr   # the keys src/l10n/tr.rs lacks

A key is any string `tr`, `localized_format!`, `localized_count!` or `text` is given in the source,
and any key another language's table has. `Open@@hand` is "Open" said of a hand: the note after
@@ tells apart one English word that others translate in two ways, and is never shown.
"""
import json, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LIT = r'"((?:[^"\\]|\\.)*)"'
CALL = re.compile(r'\b(?:tr|text|label|localized_format!)\(\s*' + LIT + r'|localized_count!\([^"]*' + LIT + r'\s*,\s*' + LIT)


def unescape(s):
    return re.sub(r'\\(u\{[0-9a-fA-F]+\}|.)', lambda m: chr(int(m[1][2:-1], 16)) if m[1].startswith('u{') else {'n': '\n', 't': '\t'}.get(m[1], m[1]), s)


def table(lang):
    text = (ROOT / 'src/l10n' / f'{lang}.rs').read_text(encoding='utf-8')
    return {unescape(m[1]): unescape(m[2]) for m in re.finditer(r'\(\s*' + LIT + r'\s*,\s*' + LIT + r'\s*\)', text)}


def collect():
    keys = {k: [] for f in sorted((ROOT / 'src/l10n').glob('*.rs')) for k in table(f.stem)}
    for path in sorted((ROOT / 'src').rglob('*.rs')):
        rel = path.relative_to(ROOT).as_posix()
        if rel.startswith('src/l10n/'):
            continue
        text = path.read_text(encoding='utf-8').split('#[cfg(test)]\nmod ')[0]
        for m in CALL.finditer(text):
            at = keys.setdefault(unescape(m[1] or m[3]), [])
            if len(at) < 3:
                at.append(f'{rel}:{text.count(chr(10), 0, m.start()) + 1}')
    return keys


if __name__ == '__main__':
    keys = collect()
    if len(sys.argv) == 3 and sys.argv[1] == '--missing':
        have = table(sys.argv[2])
        keys = {k: v for k, v in keys.items() if k not in have}
    sys.stdout.reconfigure(encoding='utf-8')
    json.dump([{'key': k, 'at': v} for k, v in keys.items()], sys.stdout, ensure_ascii=False, indent=1)
    print(f'\n{len(keys)} keys', file=sys.stderr)
