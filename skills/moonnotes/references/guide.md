# moonnotes: the MoonNotes library for agents

`moonnotes` reads, searches and edits a MoonNotes library: a folder of documents
(`.xml` DocxXML and `.md` Markdown), boards (`.excalidraw`) and databases
(`.sqlite`). `moonnotes guide` prints this guide as the installed `moonnotes` knows
it; `moonnotes help COMMAND` shows one command in detail.

The library is plain files, and you may read them directly. Edit through
`moonnotes` instead: it keeps the structure valid, rewrites links when a document
moves, keeps the replaced text as a version, and refuses to overwrite a
change made since you read. A person may have the same document open in the
app; a clean editor there takes in what you wrote.

## Two ways in

- **Commands** for one step: `moonnotes outline Weekly`, `moonnotes insert Weekly --after '#3~k7f2' --md '...'`.
- **`moonnotes run`** for anything with a loop, a filter or several steps: a short
  JavaScript script against `lib`. Intermediate results stay in the script;
  only what you print or return comes back. The whole script is one
  transaction: if it throws, nothing is written.

Prefer one `run` over many commands when the next step does not need your
judgement on the previous result.

## Addressing

- A document is its path (`Work/Weekly.xml`; the extension and a last `/` may be
  left off) or its title. A folder holding a document of its own name
  (`Project/Project.xml`) is that document too. `moonnotes ls --paths` prints each one
  ready to pass on (`--json`: `arg`).
- A block is a **ref** as `outline`, `blocks` and `find` print it: `#3~k7f2`,
  its 1-based position (`#3.2` is the second child of `#3`) and a
  fingerprint of its text. A ref checks itself: if the document changed and
  the block moved, it is still found; if the block itself changed or is
  gone, the command fails with `stale_ref` instead of touching another block.
  So you can use refs from an earlier read; on `stale_ref`, read again.
- On the command line the block may also be the next argument: `moonnotes delete Weekly Risks --section`.
- A bare position (`#3`) or a heading's text also works, unchecked: `'This week'`,
  or as Markdown writes it, `'## This week'` or `'#This week'` (any level). Two
  headings of that text, or a text that several headings contain, fail with
  `ambiguous_ref`, listing their refs; none, with `bad_ref` and the closest
  headings and their refs.
- `--section` (or `{section: true}`) extends a heading to its section: the
  heading and everything after it up to the next heading at its level or above.
  `--no-heading` (`{section: true, heading: false}`) is the section without its heading.
- `--end-of HEADING` (`{endOf: ref}`) places new or moved blocks at the end of
  that heading's section, e.g. a new item at the end of a section's list.
- Each read prints the document's **rev**. `--expect-rev REV` on a write fails
  with `stale_rev` if the document changed at all since.
- Inside one `moonnotes run`, every block also has an **id** (`b17`) that stays put
  however the script edits the document. Block objects carry both.

## Commands

```
moonnotes ls [FOLDER] [-r] [--kind doc|md|board|table|folder] [--sort path|place|modified|created|title] [--paths]   place: the sidebar's order; --paths: names to pass on, one a line
moonnotes find WORDS… [--in FOLDER] [--limit N]    documents holding every word, best first, with matching blocks
moonnotes outline DOC                              headings with refs and section sizes; rev
moonnotes read DOC[#REF] [--section|--no-heading] [--as md|text|xml|json] [--max-chars N]   the body (the title is the document's name); 40000 chars by default, 0: all
moonnotes blocks DOC[#REF] [--kind K] [--grep TEXT] [--done|--undone]
moonnotes links DOC                                @mentions out of DOC and into it
moonnotes path DOC|FOLDER [--relative]             the file or folder on disk (what MoonNotes's Copy Path copies); every command takes it back as DOC
moonnotes check                                    unreadable files, broken links, empty pages, unused assets

moonnotes new TITLE [--in FOLDER | --child-of DOC] [--md TEXT|-] [--kind doc|md|board|table] [--fields A,B | --csv TEXT|-]
moonnotes mkdir NAME [--in FOLDER]
moonnotes insert DOC [--after|--before|--into|--end-of REF | --start | --end] --md TEXT|-
moonnotes replace DOC#REF [--section] --md TEXT|-
moonnotes delete DOC#REF [--section]
moonnotes move DOC#REF --after|--before|--into|--end-of REF | --start | --end [--section]
moonnotes set DOC#REF [--text TEXT] [--done|--undone] [--kind text|h1..h9|bullet|ordered|todo|quote|code] [--seq-auto|--no-seq-auto]
              [--align left|center|right] [--bg COLOR] [--color COLOR] [--highlight COLOR]   none clears
moonnotes replace-text DOC FIND WITH [--regex]   every hit, any case, one change ($1 with --regex); text as it reads, styles kept; none: no_match
moonnotes tidy-spacing DOC       a space between Chinese and Latin letters or digits
ITEM below is a document, or a folder written with a trailing slash (Work/Project/):
moonnotes rename ITEM TITLE
moonnotes mv ITEM… FOLDER        (into another top folder too; its name alone: its top)
moonnotes mv ITEM --before ITEM | --after ITEM | --start | --end [--in FOLDER]   the sidebar's order
moonnotes rm ITEM…               to the trash (kept 30 days unless `moonnotes settings` says otherwise)
moonnotes duplicate ITEM [TITLE] a copy beside it ("<title> copy")
moonnotes pin|unpin ITEM…        the sidebar's Pinned list
moonnotes info ITEM              where, created/modified, words, characters, size, versions
moonnotes props DOC [--icon EMOJI|none] [--cover FILE|none] [--width standard|wide|full]
              [--reading on|off] [--refs on|off] [--outline on|off] [--info-row off|created,modified]
              [--set K=V] [--type K=text|list|number|checkbox|date|datetime] [--add K=ITEM]
              [--remove K=ITEM] [--rename OLD=NEW] [--unset K] [--yaml TEXT]
                             Attribute (front matter): each flag repeats; only changed lines are rewritten
moonnotes convert DOC --to md|doc [--force]      error confirm lists what would be lost
moonnotes export DOC --to FILE.md [--all] [--force]   --all: pictures and files in FILE.assets/; a board: FILE.svg

moonnotes folders                the folders the app's sidebar lists (name, path, key, default)
moonnotes folders add PATH [--force]     open a folder there, where it is (nothing copied)
moonnotes folders remove NAME|PATH|KEY   off the sidebar; its files stay
moonnotes folders rename NAME NEW | moonnotes folders order NAME…   rename on disk; put first, in this order
moonnotes open DOC[#REF]         show it in the app, scrolled to that block and selected (launches the app)
moonnotes open --folder FOLDER | --trash   a folder's page, or the trash;  moonnotes new … --open: open what it made

moonnotes table DOC[#REF] [--table T] [--view V] [--where 'FIELD OP VALUE']… [--any] [--sort F[:desc]]… [--group F]…
                 [--fields A,B] [--stats [sum,…]] [--as json|csv|md] [--limit N] [--offset N]
moonnotes table add DOC[#REF] --set Field=Value … | --rows JSON|-
moonnotes table update DOC[#REF] ROW --set Field=Value … | --rows JSON|-   (or --where COND… --set …)
moonnotes table delete DOC[#REF] ROW… | --where COND…
moonnotes table duplicate DOC ROW… | moonnotes table move DOC ROW… --before ROW|--after ROW|--to N|start|end
moonnotes table import DOC (--csv FILE|- | --rows JSON|-) [--create-fields]
moonnotes table field add DOC NAME --type T [--options A,B] [--formula EXPR] [--link TABLE] [--lookup LINK.FIELD] [--format F] [--after F]
moonnotes table field change DOC NAME [--name N] [--type T] [--add-option X] [--remove-option X] [--rename-option OLD=NEW] …
moonnotes table field rename DOC NAME NEW | moonnotes table field delete DOC NAME… | moonnotes table field duplicate DOC NAME
moonnotes table view DOC | view add DOC NAME [--kind K] | view set DOC NAME … | view rename DOC NAME NEW | view delete DOC NAME
moonnotes table new DOC NAME [--fields A,B] | moonnotes table rename DOC NAME NEW | moonnotes table remove DOC NAME [--force]
moonnotes board DOC[#REF] [--full]
moonnotes board add DOC[#REF] --elements JSON|- [--replace]
moonnotes board rm DOC[#REF] ID…
moonnotes board set DOC ID… [--x N] [--y N] [--stroke #hex] [--fill #hex|none] [--opacity 0-100] [--link URL|none]
moonnotes board duplicate|front|back|forward|backward|group|ungroup|lock|unlock DOC ID…
moonnotes board align DOC left|right|top|bottom|center|middle ID… | board distribute DOC x|y ID… | board flip DOC x|y ID…

moonnotes history DOC [VERSION]  versions kept (1 = newest), or what changed since one
moonnotes restore DOC VERSION    put DOC back as it was (undoable: the current text is kept first)
moonnotes history save DOC [--label NAME] | history label DOC VERSION [NAME] | history delete DOC VERSION… | history copy DOC VERSION [TITLE]
moonnotes trash                  what is in the trash
moonnotes trash purge NAME… --force | moonnotes trash empty --force   delete for good
moonnotes untrash NAME…          bring documents and folders back
moonnotes import PATH… [--in FOLDER]   .md/.txt, .xml, .csv/.tsv (as a database), .excalidraw; a folder of notes
                             (Obsidian, Typora…) with its folders; SiYuan (workspace, notebook, .sy.zip)
moonnotes settings [--trash-days N] [--history-limit N] [--set KEY=VALUE]…   days the trash keeps things, versions kept;
                             Settings › Edit (code_wrap=on, code_indent=2, paste=text, auto_pair=on …) and crash_reports=on|off; `moonnotes help settings`
moonnotes assets | moonnotes assets clean [NAME…]   pictures and files no document uses
moonnotes guide import [--in FOLDER] [--lang zh|en]   MoonNotes's Getting started as a new folder

moonnotes comments [DOC] [--in FOLDER] [--status open|solved|all]   Comments: a page's, or every page's in FOLDER (none: the library); open ones by default
moonnotes comment DOC#REF TEXT [--quote PHRASE [--occurrence N]] [--author NAME]   a comment on a block, or on PHRASE in it
moonnotes comment DOC --page TEXT [--author NAME]   Whole page Comments: on the whole page
moonnotes comment reply DOC ID TEXT [--author NAME] | moonnotes comment edit DOC ID --reply RID TEXT
moonnotes comment solve DOC ID [--author NAME] | moonnotes comment reopen DOC ID | moonnotes comment delete DOC ID [--reply RID]

moonnotes run [FILE|-] [-e CODE] [--timeout SECS]
moonnotes call OP [JSON]         any operation by name, as run's lib calls it
moonnotes batch [JSON|-]         [{"op": NAME, "args": {…}}, …] as one commit: one fails, none is written
```

For programs: `--json` (or `--format json`) prints one JSON object; an error
goes to stderr as `{"error": {"code", "message", "hint"}}`. Exit codes: 0
done; 2 usage, bad_args; 3 not_found, no_match, no_change, ambiguous,
bad_ref, stale_ref; 4 stale_rev, conflict; 1 the rest (io, confirm: add
--force, exists, bad_kind…). Fields are only ever added.

A write never succeeds quietly without a change: `replace-text` with no hit
fails with `no_match`, `set` on a block already so with `no_change`, and the
hint names the closest text or headings with refs. Every write takes
`--dry-run`: it prints what would change (a diff) and writes nothing.

An option a command doesn't take is ignored, with a note on stderr naming it
(`note: --to was ignored: not an option of moonnotes ls`): a mistyped or misplaced
option never changes what a command does, so read stderr after a write.

Every write takes `--dry-run` (print what would change, write nothing) and
`--expect-rev REV`. New content is Markdown: headings, lists, `- [ ]` todos,
quotes, code fences, tables, links, **bold** and so on; `--md -` reads stdin.
**Links to other documents** (@mentions, which follow a document when it
moves and show as backlinks) are written `[[path or title]]`, e.g.
`see [[Project/Plan]]`; a Markdown link to a library file (`[Plan](Project/Plan.xml)`)
becomes one too. `[[…]]` looks in the document's own top folder first (a
new document's: the one it lands in), then in the others; a name only one
other document has is that one, and several are `ambiguous` (the error lists
them by path and id: write the id, `[[id]]`, or the full path).
Reading as Markdown writes mentions back as `[[path]]`, or as `[[id]]` when
the path would find another document from here, so copied sections keep
their links.
**Where the library is.** Every folder the user has open in MoonNotes on
this computer: its top folders. Paths start with one of them: the
first part is the top folder's name (any case), e.g. `MoonNotes/Work/Weekly`;
`moonnotes ls` lists the top folders, where each is on disk, and why one is
unavailable. Every path the CLI prints is such a path. A path or title only
one document has works without the top folder; one that several have is
`ambiguous`, listing them by path: pass the full path, or the id from
`ls --json`. Two top folders of one name: the error lists them with their
keys; a key works as the first part instead of the name. New documents,
folders and imports go into the `--in` folder, else the first top folder,
and the output's path says where. Each top folder keeps its own trash and
versions; `mv` into another one moves the files over, mentions still
working. Global options: `--library DIR` (that folder on its own,
paths starting in it, not the app's list) and `--json` (every field, for
parsing).

Kinds of blocks: text, h1…h9, bullet, ordered, todo, code, quote, callout,
divider, image, table, grid, column, file, board, datatable, countdown,
subpages, raw:TAG (kept verbatim).

**Heading auto-numbering.** A heading can number itself (`seq="auto"`; typing
`1. ` on it in the app turns this on). Blocks and outline JSON say so as
`seq_auto: true|false`; `moonnotes set DOC#REF --seq-auto` turns it on and
`--no-seq-auto` turns it off. A heading made by `insert` (`# …`) or
`set --kind h1..h9` starts with it off: set the flag in a second call. A
Markdown page cannot keep heading numbering.

**Databases.** Rows have lasting ids (`r12`). Values are text as the app shows
them and are written as if pasted: numbers, dates, `true`/`false` for
checkboxes, select options (missing ones are added), several options joined
with commas, a link (Relation) as the other table's first-field text or `r12`.
Computed fields are read-only. `table` prints the file's tables and views and
each field's type, options, formula, link or lookup (`--json`: `schema`).
A new table: `moonnotes new Books --kind table --fields Title,Author,Status`, or from CSV
(types guessed from the values) with `--csv` or `moonnotes import file.csv`.

Read what you need, not the whole table: `--view V` shows a view as the app
does (its Filter, Sort, Group, hidden fields); `--where 'FIELD OP VALUE'`
(repeatable, all must hold; `--any`: any of them) adds conditions on top.
OP: `= != ~ !~ > >= < <= empty notempty before after` (or Is Contains Is empty Is before…);
a field takes only some (the error lists them). Dates compare with a day or
`today`, `this_week`, `past_7`, `this_month`… (Today, This week, past 7 d within). Selects
compare by option name (`~` any of `a,b`). `--sort F:desc`, `--group F`,
`--fields A,B`, `--stats` (each column's Summary; or `--stats sum,average`),
`--as csv|md` (the rows as CSV or a Markdown table). Change many rows at
once with `table update DOC --where … --set F=V` or `table delete DOC --where …`
(check with `--dry-run`: it lists the rows).

Fields, views and tables change like in the app. Types by key or Chinese
name: text single_select multi_select person date attachment number checkbox
url formula lookup auto_number phone email location barcode progress
currency rating link created_time modified_time. A type change converts the
cells and reports how many it lost; a formula is checked first (`bad_formula`
says where). The first field, the last view and the last table stay. `moonnotes
help table` has every option.

**Board.** `board` lists elements: id, type, x,y, w×h, text or label, and
`from → to` for bound arrows, plus the bounds of the whole drawing. Add
elements with Excalidraw skeletons (as `convertToExcalidrawElements`):
`{"type": "rectangle"|"ellipse"|"diamond"|"text"|"arrow"|"line"|"frame",
"x", "y", "width", "height", "label": {"text"}, "text" (text elements),
"id" (your own, to point arrows at), "start": {"id"}, "end": {"id"} (arrows),
"strokeColor", "backgroundColor"}`. An arrow with `start` and `end` ids and no
x/y is drawn from edge to edge and bound to both (ids may name elements
already on the board). `added` names the new shapes, then the arrows; the
text inside a shape is its label, listed with it. Place new shapes beside
the current bounds.
A new board: `moonnotes new Architecture --kind board`.

## Comments

Comments work as in Feishu: a comment (a thread) is on some words of a block, on a
whole block that has no words to select (an image, a code block, a board, a
Database), or on the whole page (a whole-page comment); it has replies and is open or
Resolve (solved). The user writes them in MoonNotes by selecting words and pressing
Comments (⌘⌥M): this is how they leave you annotation — notes on a draft for you to work
through.

`moonnotes comments DOC` lists a page's open comments, `moonnotes comments --in
FOLDER` every page's in a folder and its folders, and `moonnotes comments` the
whole library's; `--status solved|all` for the others. Each line is the
comment's id, its status and what it is on — the block's ref and the words
(`#2~xs96 「Behind schedule」`), `Whole page` for the page, or `Original text deleted “…”` when its words
were deleted since — then each reply, the first being the comment itself.
`--json` gives `{id, status, anchor: text|block|page|deleted, quote, refs,
author, at, replies: [{id, author, at, edited?, text}], solved_by?,
solved_at?}`; `text` is inline Markdown.

**Working through the user's comments** (annotation, "address my comments"):

1. `moonnotes comments DOC` (or `--in FOLDER`). Comments by you or already solved
   need nothing.
2. For each, read what it is on: `moonnotes read DOC#REF` with the ref from the
   listing (`--section` for a heading's section), and the replies after the
   first to see what was already said.
3. Do what it asks with the usual commands (`replace-text`, `set`, `replace`,
   `insert`…), as small a change as does it. The comment's anchor is a mark on
   its words: an edit beside them keeps it, rewriting them removes it (the
   comment then shows as Text deleted and can still be answered and solved).
   That is expected. Refs change when a block's text changes: take them from
   a fresh `blocks` or `outline`.
4. Answer it under your own name, saying what you changed:
   `moonnotes comment reply DOC ID 'Changed: …' --author Agent`.
5. Solve it: `moonnotes comment solve DOC ID --author Agent`.

If a comment asks a question only the user can answer, or you did not do what
it asks, reply and leave it open. Do not solve or delete what you did not deal
with, do not edit someone else's reply, and do not delete the user's
comments: `delete --reply` on the first reply deletes the whole thread.
Finally tell the user which comments you solved and which you left open.

**Leaving comments** (reviewing a draft for the user, flagging what you were
unsure of instead of changing it): `moonnotes comment DOC#REF TEXT --quote PHRASE
--author Agent` puts one on PHRASE in that block (exact text from `blocks`
or `read --as text`); when PHRASE is there more than once the error says how
often, and `--occurrence N` (from 1) picks one. Without `--quote` it is on the
whole block; `--page` is about the page. TEXT may hold inline Markdown (links,
**bold**); a newline becomes a line break. A comment on words in two blocks
is made in the app only.

The author is `--author`, else `$MOONNOTES_AUTHOR`, else the account's name:
always give yours, so the user tells your replies from
theirs; `solve --author` records who solved it. Comment commands take
`--dry-run` and `--expect-rev` like other writes, and leave a Markdown file's
text as it is (its comments are kept in `.moonnotes/`). `moonnotes read` does not
show comments: list them with `moonnotes comments`.

## The app

`moonnotes folders add` / `remove` change the sidebar's list as Add a folder / Remove from sidebar
do; a running app follows within a couple of seconds. A folder that is a code
project or holds a great many files fails with `confirm` (the app asks first):
ask the user, then pass `--force`. A disk's top, the home folder or a system
folder is refused (`too_broad`).

`moonnotes open` hands the app a `moonnotes://` link, which only navigates: use it
to show the user what you wrote (`moonnotes open Weekly#Risks` after an insert there).
It changes nothing in the library. `--dry-run` prints the link without
opening it.

`moonnotes render DOC[#REF] --png` draws the document as MoonNotes shows it into a
PNG and prints where: check a table's layout, an equation, a Mermaid diagram
or a board you drew by reading that picture. `#REF` cuts one block out,
`--section` a heading's whole section; `--theme dark`, `--width 1400` for a
wide table. A board takes `--region X,Y,W,H`, `--elements ID,…` or
`--frame NAME` for part of it. Nothing shows on screen and MoonNotes needn't be
running; `--out FILE.png` chooses the file. macOS and Windows only.

`moonnotes window` arranges MoonNotes's window when the user asks for it: `front`
(starts MoonNotes if it isn't running), `fullscreen [--exit]`, `center`,
`size 1280x800`, `move 100,80 [--screen 2]`, `maximize`, `minimize`, and
`status [--json]` for where each window is and the screens. Sizes and places
are in points from the screen's top-left; `--window N` picks one window
(numbers from `status`, 1 in front). All but `front` fail with `not_running`
when MoonNotes isn't open, and size, move and center with `bad_state` while it is
full screen. On Wayland move and center fail with `unsupported`.

## Script API

Write the script to a file and run `moonnotes run script.js`; short ones go in
`moonnotes run -e '…'`, and `moonnotes run -` reads it from stdin.
Top-level `await` and `return` work; a returned value is printed. `help()` and
`help("name")` print this section from inside a script.

- `lib.ls(folder?, {recursive, kind})` → `[{path, id, title, kind, modified}]` (no folder: the top folders, `{path, top, dir, key, available, documents?, error?, default?}`)
- `lib.find(words, {folder, limit})` → `{total, results: [{path, title, rev, hits: [{ref, kind, text}]}]}`
- `lib.doc(path, {rev})` → `Doc` (throws `not_found` / `ambiguous` / `stale_rev`)
- `lib.create(title, {folder, md, kind, fields, csv})` → `Doc` (a table: `{path}`), written when the script ends
- `lib.mkdir(name, {folder})`
- `lib.check()` → `{documents, issues: [{path, code, message}]}`
- `lib.trash()` → `[{id, title, folder, deleted}]`; `lib.untrash(name)`; `lib.purge(name | "all", {force})`
- `lib.rename(path, title)`, `lib.move(path, folder, {before, after, to})`, `lib.remove(path)`, `lib.pin(path, on = true)`, `lib.duplicate(path, title?)` — documents and folders (`"Work/Project/"`) alike, applied when the script ends
- `lib.info(path)` → `{path, id, kind, folder, created, modified, words?, chars?, size?, versions?, documents?, disk}`
- `lib.settings({folder, trashDays, historyLimit})` → `{folders: [{folder, trash_days, history_limit}], quick_note_folder}`; `lib.unusedAssets()` → `[{path, size}]`
- `lib.call(op, args)` → any operation, as `moonnotes call`; `load` is the one `lib.doc` uses (a document's path, title, rev… loaded into the script). It used to be called `open`, a name that still works for one more version, with a warning; `moonnotes open` is something else: it shows a document in the app
- `doc.path`, `doc.title`, `doc.kind`, `doc.rev`, `doc.block_count`
- `doc.outline()` → `{headings: [{ref, level, seq_auto, text, chars}], top?, chars, …}`
- `doc.blocks({kind, grep, done, within})` → `[{ref, id, kind, text, depth, level?, seq_auto?, done?, children?}]`
- `doc.block(ref)`, `doc.section(ref)` → block objects
- `doc.markdown(ref?, {section, heading})`, `doc.text(ref?, {section, heading})` → string (whole, uncut; `heading: false` leaves the section's heading out)
- `doc.insert(md, where)` → `[{ref, id}]`; where: `"start"`, `"end"` (default), `{after: ref}`, `{before: ref}`, `{into: ref}` (as last child), `{endOf: heading}` (end of its section)
- `doc.append(md)`, `doc.prepend(md)`
- `doc.replace(ref, md, {section})`, `doc.remove(ref, {section})`, `doc.move(ref, where, {section})`
- `doc.setText(ref, text)` (inline Markdown), `doc.setDone(ref, done = true)`, `doc.setKind(ref, kind)` (a block already so is no error in a script)
- `doc.rename(title)`, `doc.moveTo(folder, {before, after, to: "start"|"end"})`, `doc.trash()`, `doc.duplicate(title?)`, `doc.pin(on = true)` — applied when the script ends
- `doc.style(ref, {align, bg, color, highlight})`; `doc.replaceText(find, with, {regex})` → count (0 when nothing matched: a script checks it, the command fails instead); `doc.tidySpacing()` → spaces added
- `doc.info()`; `doc.props({icon, cover, coverX, coverY, width, reading, refs, outline, infoRow})` → the settings (no argument: just read); `doc.convert("md"|"doc", {force})`
- `doc.links()` → `{out: [{to, broken, text}], back: [{from, title, text}]}` (out: as edited in this script; back: as on disk)
- `doc.table({at, table, view, where, any, sort, group, fields, stats, as, limit, offset})` → `{fields, schema, views, tables, total, rows: [{_id, field: text}], groups?, stats?, text?}` (every value is a string: `Number(r.Rating)` to compare; `where`: `"Status = Reading"`, `{field, op, value}` or a list; `sort`/`group`: `"F:desc"` or a list; `as: "csv"|"md"` gives `text`)
- `doc.addRows([{field: value}], {at, table})` → `["r13", …]`; `doc.updateRow(row, {field: value})`; `doc.updateRows([{_id, field: value}])`; `doc.deleteRows(rows)`
- `doc.updateWhere(where, {field: value}, {any, view})` → ids; `doc.deleteWhere(where)` → `["r3 Dune", …]`; `doc.importRows([{field: value}] or csvText, {createFields})`
- `doc.addField(name, type, {options, formula, link, lookup, rollup, format, after, twoWay})`; `doc.changeField(name, {name, type, options, addOptions, removeOptions, renameOptions: {old: new}, formula, format})` → `{converted, lost, lost_rows}`; `doc.deleteFields(names)`
- `doc.views()` → `[{name, kind, where, sort, group, hidden, stats, rows}]`; `doc.addView(name, {kind})`; `doc.setView(name, {where, any, sort, group, hide, show, order, stack, date, end, stats: {field: stat}, clear})`; `doc.renameView(name, to)`; `doc.deleteView(name)`
- `doc.duplicateRows(rows)` → new ids; `doc.moveRows(rows, {before, after, to})`; `doc.duplicateField(name)` → its name
- `doc.addTable(name, {fields, csv})`; `doc.renameTable(name, to)`; `doc.removeTable(name, {force})` (each table op takes `{table}` to pick a table of the file)
- `doc.board({at, full})` → `{elements, bounds}`; `doc.addToBoard(skeletons, {at, replace})` → ids; `doc.removeFromBoard(ids)`
- `doc.boardAction(action, ids)` (action: duplicate, front, back, forward, backward, group, ungroup, align-left…middle, distribute-x|y, flip-x|y, lock, unlock); `doc.setOnBoard(ids, {x, y, stroke, fill, opacity, link})`
- `doc.comments({status})` → `[{id, status, anchor, quote, refs, author, at, replies, solved_by?}]` (open ones unless `status: "solved"|"all"`); `lib.comments(folder?, {status})` → `[{path, rev, comments}]`, the pages with any
- `doc.comment(ref, text, {quote, occurrence, author})` → the new comment (`ref` null: Whole page Comments); `doc.reply(id, text, {author})`, `doc.editReply(id, replyId, text)`, `doc.solve(id, {author})`, `doc.reopen(id)` → the comment; `doc.deleteComment(id, replyId?)`
- `doc.history(version?)` → `{versions}` or `{diff}`; `doc.restore(version)`; `doc.saveVersion(label?)`, `doc.labelVersion(v, label)`, `doc.deleteVersions(vs)`, `doc.copyVersion(v, title?)`
- `console.log(...)` / `print(...)`: objects print as JSON

Wherever a ref is taken, a block object or its id works too; wherever a row
is taken, a row object works too. Errors thrown by `lib` carry `code` and
`hint`; catch them to recover inside the script.

The script runs in a sandbox: no files, network or processes, only `lib`
(so no `import`; run `moonnotes import` from the shell). It stops after 60 s
(`--timeout`). A document or board made with `lib.create` can be read and
edited in the same script; it is written when the script ends (so it cannot
be mentioned with `[[…]]` until the next run). A new database can be filled from
the next run. Renames, moves and trashing also take effect when the script
ends, so later reads in the same script see the old paths.

### Examples

Collect the open todos of every meeting note into one page:

```js
const notes = lib.ls("Meetings", { recursive: true }).filter(e => e.kind === "doc" || e.kind === "md");
let md = "";
for (const e of notes) {
  const open = lib.doc(e.path).blocks({ kind: "todo", done: false });
  if (open.length) md += `## ${e.title}\n` + open.map(t => `- [ ] ${t.text}`).join("\n") + "\n\n";
}
return lib.create("All tasks", { md }).path;
```

Split a long document into one page per second-level section (the heading
becomes the title, so it is left out of the body); link them from the
original in a second run, once they exist:

```js
const doc = lib.doc("Plan");
lib.mkdir("Plan parts");
for (const h of doc.outline().headings.filter(h => h.level === 2)) {
  lib.create(h.text, { folder: "Plan parts", md: doc.markdown(h.ref, { section: true, heading: false }) });
}
```

```sh
moonnotes insert Plan --end --md $'## The parts\n- [[Plan parts/Background]]\n- [[Plan parts/Goals]]'
```

Check off every todo that mentions a shipped feature, then show what is left:

```js
const doc = lib.doc("Release plan");
for (const t of doc.blocks({ kind: "todo", done: false, grep: "Export" })) doc.setDone(t);
return doc.blocks({ kind: "todo", done: false }).map(t => t.text);
```

Mark finished books in a database and count what is left:

```js
const books = lib.doc("Books");
books.updateWhere("Progress = 100%", { Status: "Read" });
return books.table({ where: "Status != Read", limit: 0 }).total;
```

Give a database a Kanban view of what is being read, with a score column:

```sh
moonnotes table field add Books Rating --type rating --format stars=5
moonnotes table view add Books Reading --kind kanban
moonnotes table view set Books Reading --where 'Status != Read' --sort Rating:desc --stack Status
moonnotes table Books --view Reading --stats --as md
```

Answer every open comment on the pages of a folder that only asks for a
link to be added, after adding it, and leave the rest (the
author is yours):

```js
const done = [];
for (const { path, comments } of lib.comments("Project")) {
  const doc = lib.doc(path);
  for (const c of comments) {
    if (c.author === "Agent" || !/add (?:a|the) link/.test(c.replies[0].text) || !c.refs.length) continue;
    doc.insert("See: [review notes](https://example.com/review)", { after: c.refs[0] });
    doc.reply(c.id, "Added the link to the review notes below", { author: "Agent" });
    doc.solve(c.id, { author: "Agent" });
    done.push(`${path} ${c.id}`);
  }
}
return done;
```

Draw a flow on a new board from a document's headings (an arrow with
`start`/`end` ids and no position runs from edge to edge, bound to both):

```js
const steps = lib.doc("Steps").outline().headings.filter(h => h.level === 2);
const board = lib.create("Flowchart", { kind: "board" });
board.addToBoard(steps.flatMap((h, i) => [
  { type: "rectangle", id: `s${i}`, x: i * 260, y: 0, width: 200, height: 80, label: { text: h.text } },
  ...(i ? [{ type: "arrow", start: { id: `s${i - 1}` }, end: { id: `s${i}` } }] : []),
]));
```

## Working well

- Look before you edit: `outline` for structure, `read DOC#REF --section` for a part.
- Long documents: `outline` first, then read only the sections you need.
- Use `--dry-run` on a large change and read the diff before writing it.
- Made a mistake? `moonnotes history DOC` and `moonnotes restore DOC 1` undo your last save.
- Consecutive list items read as one list. To add a separate list after
  another (at the end of a document, say), start it with a heading or a line of text.
- In a script, print a small result (counts, paths, refs), not whole documents.
- Exit status: 0 ok, 2 usage, 3 not found / stale or bad ref, 4 stale rev or changed on disk, 1 other.
  Errors print `error[code]: message` and a `hint:` line with what to do next.
- If the app saved the document while you worked, your write fails with
  `stale_rev`, `stale_ref` or `conflict`; read again and redo it.
