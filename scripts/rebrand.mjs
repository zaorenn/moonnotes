// Quiet → MoonNotes, FoolMoon's notes. Run once in the repository's root: node scripts/rebrand.mjs
// Left out: the original's site, its stats service (the telemetry server), its iOS/Android packaging, its update signing key
// (updates of MoonNotes are not Quiet's), its agent skills and contributor notes for its own AI tools. Kept: the web client and
// the self-hosted sync server (cloud/), which MoonNotes' sync uses. "quiet" as an ordinary word (--quiet, quietly) stays.
import { readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

for (const d of ['site', 'services', 'integrations', 'packaging/ios', 'packaging/android', 'packaging/aur', 'packaging/update-key.pub',
  'AGENTS.md', 'CLAUDE.md', 'README.zh-CN.md', 'docs/readme'])
  rmSync(d, { recursive: true, force: true });

const skip = new Set(['.git', 'target', 'node_modules', 'LICENSE', 'NOTICE', 'rebrand.mjs', 'icons.mjs']);
const walk = d => readdirSync(d).flatMap(n => skip.has(n) ? [] : [join(d, n), ...(statSync(join(d, n)).isDirectory() ? walk(join(d, n)) : [])]);
for (const p of walk('.').sort((a, b) => b.length - a.length)) {
  const base = p.split(/[\\/]/).pop();
  const to = base.replace(/quiet[-_]?md/g, 'moonnotes').replace(/^quiet(?=[._-]|$)/, 'moonnotes').replace(/^\.quiet$/, '.moonnotes').replace(/Quiet/g, 'MoonNotes');
  // QuietFluentEmoji.ttf is named inside the font as well (its family), so it keeps its name (and the family, "Quiet Fluent Emoji", below)
  if (to !== base && base !== 'QuietFluentEmoji.ttf') renameSync(p, p.slice(0, p.length - base.length) + to);
}

const words = [
  // addresses of the original's own services: MoonNotes has none of them (the code that used them is changed by hand)
  [/https?:\/\/(?:telemetry|stats|download|app|staging\.api|api)\.quiet\.md/g, 'https://moonnotes.invalid'],
  [/(?:telemetry|stats|download|app|staging\.api|api)\.quiet\.md/g, 'moonnotes.invalid'],
  [/https?:\/\/(?:www\.)?quiet\.md[\w/#.?=&%-]*/g, 'https://github.com/zaorenn/moonnotes'],
  [/s1dashu\/quiet-md/g, 'zaorenn/moonnotes'],
  [/com\.s1dashu\.quietmd/g, 'com.foolmoon.moonnotes'],
  [/@test\.quiet\.md/g, '@test.moonnotes.invalid'],
  [/QUIET_MD_/g, 'MOONNOTES_'], [/QUIET_/g, 'MOONNOTES_'], [/\bQUIET\b/g, 'MOONNOTES'],
  [/quiet[-_]md/g, 'moonnotes'], [/quietmd/g, 'moonnotes'],
  [/Quiet\.md/g, 'MoonNotes'], [/\bquiet\.md\b/g, 'MoonNotes'],
  [/\bQuiet\b(?! Fluent Emoji)/g, 'MoonNotes'], // the emoji font's family is named inside the font
  // after an escape in a string (\\nQuiet), where \\b sees no word start
  [/(\\[ntr])Quiet\b/g, '$1MoonNotes'], [/(\\[ntr])quiet(?![\w-])/g, '$1moonnotes'],
  // the library's own folder, the command line tool and other names that were "quiet" alone; not --quiet, -quiet or quietly
  [/(?<![-\w])\.quiet\b/g, '.moonnotes'],
  [/(?<![-\w.])quiet(?![\w-])/g, 'moonnotes'],
  // …but "quiet" the adjective stays
  [/\b(a|stays) moonnotes (place|remote|spell|zone|pill|page|ghost|fill|card|box|band|hairline)\b/g, '$1 quiet $2'],
];
const text = /\.(rs|toml|md|json|js|ts|mjs|html|css|sh|ps1|py|yml|yaml|txt|nsi|iss|desktop|xml|plist|rc|svg|tsv|csv|lock)$|justfile$/;
let changed = 0;
for (const f of walk('.')) {
  if (!text.test(f) || statSync(f).isDirectory()) continue;
  const was = readFileSync(f, 'utf8');
  let s = was;
  for (const [a, b] of words) s = s.replace(a, b);
  if (s !== was) { writeFileSync(f, s); changed++; }
}
console.log(`${changed} files`);

// The tables the guides bring are SQLite files: their text (links to the guides, the _meta app name) is renamed inside them.
const { DatabaseSync } = await import('node:sqlite');
for (const f of walk('.').filter(f => f.endsWith('.sqlite'))) {
  const db = new DatabaseSync(f);
  for (const { name: t } of db.prepare("select name from sqlite_master where type='table'").all())
    for (const { name: c } of db.prepare(`pragma table_info("${t}")`).all())
      for (const r of db.prepare(`select rowid as id, "${c}" as v from "${t}"`).all()) {
        const w = typeof r.v === 'string' ? r.v.replace(/Quiet\.md|Quiet(?![a-z])/g, 'MoonNotes') : r.v;
        if (w !== r.v) db.prepare(`update "${t}" set "${c}"=? where rowid=?`).run(w, r.id);
      }
  db.exec('vacuum'); db.close();
}
