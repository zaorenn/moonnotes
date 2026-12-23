//! `moonnotes help` and `moonnotes help COMMAND`: the overview, and each command
//! with its options and an example, so an agent need not read the whole
//! guide (`moonnotes guide`) to call one.

use crate::fail::{R, fail};

pub const HELP: &str = "moonnotes — read, search, edit and script a MoonNotes library

  moonnotes ls [FOLDER] [-r] [--kind doc|md|board|table|folder] [--sort path|place|modified|created|title] [--paths]
  moonnotes find WORDS… [--in FOLDER] [--limit N]
  moonnotes outline DOC                      headings with refs and sizes
  moonnotes read DOC[#REF] [--section] [--as md|text|xml|json] [--max-chars N]
  moonnotes blocks DOC[#REF] [--kind K] [--grep TEXT] [--done|--undone]
  moonnotes links DOC                        mentions out of and into DOC
  moonnotes path DOC|FOLDER [--relative]     where it is on disk (MoonNotes's Copy Path)
  moonnotes check                            broken links, unreadable files, unused assets

  moonnotes new TITLE [--in FOLDER | --child-of DOC] [--md TEXT|-] [--kind doc|md|board|table] [--open]
  moonnotes new [TITLE] --template NAME [--in FOLDER]   New from template ({{date}} {{title}}… filled)
  moonnotes templates [--in FOLDER]          the templates; `moonnotes template save ITEM` makes one
  moonnotes mkdir NAME [--in FOLDER]
  moonnotes insert DOC [--after|--before|--into|--end-of REF | --start | --end] --md TEXT|-
  moonnotes replace DOC#REF [--section] --md TEXT|-
  moonnotes delete DOC#REF [--section]
  moonnotes move DOC#REF --after|--before|--into REF [--section]
  moonnotes set DOC#REF [--text TEXT] [--done|--undone] [--kind K] [--seq-auto|--no-seq-auto] [--align A] [--bg C] [--color C] [--highlight C] [--wrap|--nowrap COLS]
  moonnotes replace-text DOC FIND WITH [--regex]   Find and Replace › Replace All
  moonnotes tidy-spacing DOC                 Spaces between Chinese and English
  moonnotes comments [DOC] [--in FOLDER] [--status open|solved|all]   comments: a page's, or every page's
  moonnotes comment DOC#REF TEXT [--quote PHRASE] | moonnotes comment DOC --page TEXT   a new one
  moonnotes comment reply|edit|react|solve|reopen|delete DOC ID …   answer, react, settle or remove one
  moonnotes rename ITEM TITLE | moonnotes rm ITEM…   ITEM: a document, or a folder (FOLDER/)
  moonnotes mv ITEM… FOLDER | moonnotes mv ITEM --before|--after ITEM | --start | --end [--in FOLDER]
  moonnotes duplicate ITEM [TITLE]           a copy beside it (\"TITLE copy\")
  moonnotes pin|unpin ITEM…                  the sidebar's Pinned list list
  moonnotes lock|unlock ITEM…                locked: no change to it (or in it) until unlocked
  moonnotes info ITEM                        where, times, words, size
  moonnotes props DOC [--icon E] [--cover FILE] [--width W] [--reading on|off] [--refs on|off] …
  moonnotes convert DOC --to md|doc [--force]   Turn into Markdown / a MoonNotes document
  moonnotes export DOC --to FILE.md|FILE.svg [--all] [--force]   write it out as a file

  moonnotes table DOC[#REF] [--view V] [--where 'F OP V']…   a database's rows, filtered
  moonnotes table add|update|delete|import …  rows;  table field|view|new|rename|remove … its shape
  moonnotes board DOC[#REF]                  a board's elements; board add|rm|set|align|group|… 
  moonnotes history DOC [VERSION]            saved versions, or what changed since one
  moonnotes history save|label|delete|copy DOC …   Version history's buttons
  moonnotes restore DOC VERSION              put a document back as it was
  moonnotes restore PATH --at TIME [--exact] a synced file or folder as it was then (removed files too)
  moonnotes log [PATH] [--by WHO] [--since T] a synced folder's changes: who (which agent), which device, what
  moonnotes show CHANGE [PATH]               one change, block by block
  moonnotes diff [PATH] [FROM [TO]]          what differs, block by block, from a change or time to another or to now
  moonnotes blame DOC                        who last changed each block, from which device, when
  moonnotes revert CHANGE | --batch ID       undo a change, or an agent's whole round, as a new change
  moonnotes trash [purge NAME…|empty] | moonnotes untrash NAME…   the trash
  moonnotes import PATH… [--in FOLDER]       files, a folder of notes, SiYuan
  moonnotes settings [--trash-days N] [--history-limit N]   a top-level folder's settings
  moonnotes assets [clean [NAME…]]           pictures and files no document uses

  moonnotes folders [add PATH | remove NAME | rename NAME NEW | order NAME…]   the sidebar's top-level folders
  moonnotes open DOC[#REF] | --folder F | --trash   show it in MoonNotes, at that block
  moonnotes window front|fullscreen|center|size WxH|move X,Y|maximize|minimize|status   MoonNotes's window
  moonnotes render DOC[#REF] --png [--width N] [--theme dark] [--section]   draw it into a PNG, as MoonNotes shows it
  moonnotes sync login [--email]|logout|status|check|devices|on F|off F|now [F]|mirror [URL]|list-remote|clone LIB DEST|history DOC|restore DOC V|export DEST
  moonnotes sync deploy|connect LINK|recover ADDR|server [official|ADDR]|pair|rotate-key|upgrade-server
                                         MoonNotes's cloud sync (`moonnotes help sync`)

  moonnotes run [FILE|-] [-e CODE]           a JavaScript script, as one transaction
  moonnotes call OP [JSON]                   any operation by name (what run's lib calls)
  moonnotes batch [JSON|-]                   several operations as one commit
  moonnotes mcp                              serve these as MCP tools on stdio
  moonnotes mcp --app [--web DIR]            the same, and MoonNotes itself in an agent's side panel
  moonnotes guide                            the full guide for agents (script API included)
  moonnotes guide import [--in FOLDER]                  the Getting started guide as a new folder
  moonnotes help COMMAND                     one command in detail
  moonnotes telemetry [on|off|status]        the anonymous daily usage counts

Writes take --dry-run (show the diff, write nothing) and --expect-rev REV. A
write that would change nothing fails (no_match, no_change) and writes nothing.
Paths start with a top-level folder: the first part is one of the folders MoonNotes
has open on this computer (`moonnotes ls` lists them), e.g. MoonNotes Notes/Work/Weekly.
DOC is such a path (extension and a last / optional; a folder holding a document
of its own name is that document), a path or title only one document has, or an
id; `moonnotes ls --paths` prints them. REF is what outline/blocks print (#3~k7f2:
position and fingerprint), a position (#2.1) or a heading's text ('## Risks',
'#Risks' or Risks; two headings of it: ambiguous_ref, listing their refs). New
things go to the --in folder, else the first folder. Global: --library DIR
(that folder on its own, paths starting in it), --json (or --format json): output
and errors as JSON. Exit codes: 0 done; 2 usage, bad_args; 3 not_found,
no_match, no_change, ambiguous, bad_ref, stale_ref; 4 stale_rev, conflict; 1 the
rest (io, confirm, exists, bad_kind…).

moonnotes ships inside MoonNotes (https://github.com/zaorenn/moonnotes). On macOS, Settings › Connect
Agent › Install Command Line Tool links it into ~/.local/bin (or link
/Applications/MoonNotes.app/Contents/MacOS/moonnotes there yourself); brew install
--cask moonnotes and the Windows installer put it on the PATH; on Linux it is bin/moonnotes
in the .tar.gz, and the AppImage runs it when called as moonnotes. The agent
skill: npx skills add zaorenn/moonnotes.";

/// (names, usage and notes).
const COMMANDS: &[(&[&str], &str)] = &[
    (&["ls"], "moonnotes ls [FOLDER] [-r] [--kind doc|md|board|table|folder] [--sort path|place|modified|created|title] [--paths]

Lists a folder; with none, the top-level folders: those MoonNotes has open, where each
is on disk and whether it opens (two of one name: use its key, which --json
shows, as the first part of a path). -r goes into subfolders. Each line:
path, [kind], last modified. --sort place: the sidebar's order (as dragged);
modified and created: newest first; the default is by path. --paths: only
each one's name as other commands take it (no extension, no date), one a line;
--json gives it as arg.

  moonnotes ls Work -r --kind doc
  moonnotes ls Work --kind doc --paths | while read -r d; do moonnotes outline \"$d\"; done"),
    (&["find", "search"], "moonnotes find WORDS… [--in FOLDER] [--limit N]

Documents holding every word (any case) in their title or text, best first,
each with up to 5 matching blocks and their refs. Default limit 20.

  moonnotes find quarter budget --in Work"),
    (&["outline"], "moonnotes outline DOC

The document's rev, size and headings, each with its ref, level, seq_auto
(whether it numbers itself) and section size; a document without headings
lists its top-level blocks instead. Read this before reading or editing a
long document.

  moonnotes outline Weekly"),
    (&["read", "cat"], "moonnotes read DOC[#REF] [--section|--no-heading] [--as md|text|xml|json] [--max-chars N]

The document (or the block REF; --section: the heading and its section;
--no-heading: the section without its heading) as
Markdown, plain text, DocxXML or JSON blocks. Prints at most 40000
characters unless --max-chars says otherwise (0: everything).

  moonnotes read Weekly#'This week' --section"),
    (&["blocks"], "moonnotes blocks DOC[#REF] [--kind K] [--grep TEXT] [--done|--undone]

Blocks with ref, kind and text, filtered: --kind text|h1…h9|heading|bullet|
ordered|todo|code|quote|callout|table|image|board|datatable…, --grep (any
case), --done / --undone for todos. With #REF, only that block and its children.
A heading also carries level and seq_auto (whether it numbers itself).

  moonnotes blocks Release --kind todo --undone"),
    (&["links"], "moonnotes links DOC

@mentions of other documents in DOC (broken ones marked) and the documents
that mention DOC."),
    (&["path"], "moonnotes path DOC|FOLDER [--relative]

Where a document or folder is on disk: the file itself (.xml, .md, a board's
.excalidraw, a database's .sqlite; a folder with a body text: that document's file), or the
folder. --relative: its path from its top-level folder. What MoonNotes's
Copy Path and Copy Relative Path copy, and every command takes either back as DOC.

  moonnotes path Weekly
  moonnotes read '/Users/me/Documents/MoonNotes Notes/Work/Weekly.xml'"),
    (&["check"], "moonnotes check

The whole library: files that do not parse, mentions of documents that are
gone, empty documents, pictures and files no document uses."),
    (&["new"], "moonnotes new TITLE [--in FOLDER | --child-of DOC] [--md TEXT|-] [--kind doc|md|board|table] [--fields A,B,… | --csv TEXT|-] [--open]

--open shows it in MoonNotes once written, as New does there (`moonnotes open`).
--child-of: New child page, a page under DOC (a MoonNotes document), which becomes a
folder holding it, with DOC as the folder's body text.

A new document (DocxXML; --kind md or --markdown for a .md file), its body
from Markdown; an empty board; or a database with the columns --fields names,
or from CSV text whose first row names them (types guessed from the values).

  moonnotes new Minutes --in Meetings --md '# Topics\\n- [ ] Budget'
  moonnotes new Books --kind table --fields Title,Author,Status
  moonnotes new Architecture --kind board

moonnotes new [TITLE] --template NAME [--in FOLDER]: New from template, a copy of template
NAME (`moonnotes templates`) with {{date}} {{time}} {{weekday}} {{title}}
({{date:YYYY/MM/DD}}, {{time:HH:mm}};) filled in; a
folder template comes with everything in it. TITLE renames the copy.

  moonnotes new --template Weekly --in Work"),
    (&["templates"], "moonnotes templates [--in FOLDER]

The templates of FOLDER's top-level folder (else of each): what is in its
Templates folder at the top, documents, Markdown, boards, databases or whole
folders. `moonnotes new --template NAME` makes a page from one."),
    (&["template"], "moonnotes template save ITEM

Save as template: a copy of ITEM (a document or a folder) in its top-level folder's
Templates folder (made if missing), for New › From template."),
    (&["mkdir"], "moonnotes mkdir NAME [--in FOLDER]"),
    (&["insert", "add"], "moonnotes insert DOC [--after|--before|--into|--end-of REF | --start | --end] --md TEXT|-

New blocks from Markdown; at the end by default. DOC#REF alone means
--after REF. --into puts them inside REF (a list item, quote, callout,
column) after its last child; --end-of at the end of heading REF's section.
A document that is one empty line is replaced. [[path or title]] mentions
another document: in its own top-level folder first, then in the others (several
there: ambiguous; write [[id]]).

  moonnotes insert Weekly --after '#3~k7f2' --md '- [ ] Add tests'
  moonnotes insert Weekly --after '## This week' --md '- Released 0.2.8'
  moonnotes insert Plan --end-of Risks --md '- The licence needs a review, see [[Legal/Checklist]]'"),
    (&["replace"], "moonnotes replace DOC#REF [--section] --md TEXT|-

The block (--section: the heading and its section) replaced by the Markdown."),
    (&["delete"], "moonnotes delete DOC#REF [--section]"),
    (&["move"], "moonnotes move DOC#REF --after|--before|--into|--end-of REF | --start | --end [--section]

  moonnotes move Plan#'Risks' --section --after '#2~m4qa'"),
    (&["set"], "moonnotes set DOC#REF [--text TEXT] [--done|--undone] [--kind text|h1…h9|bullet|ordered|todo|quote|code]
      [--seq-auto|--no-seq-auto] [--align left|center|right] [--bg COLOR] [--color COLOR] [--highlight COLOR]
      [--wrap COLS] [--nowrap COLS]

Changes one block in place: its text (inline Markdown), a todo's state, its
kind, or that a heading numbers itself (--seq-auto, as typing \"1. \" on it
does in the app; --no-seq-auto turns it off; only headings take it); and as
the block menu's Align and Color do, its alignment, its fill (--bg: light-gray …
light-purple, medium-gray, gray, red, orange, yellow, green, blue, purple),
its text's color (--color: gray red orange yellow green blue purple) and
highlight (--highlight, the --bg colors). none clears one. A Markdown page
keeps no numbering, colors or alignment (bad_kind). On a table, --nowrap turns
line wrap off for columns COLS (numbers from 1: 2,3; or all): their text keeps to
one line, cut with an ellipsis; --wrap turns it back on. Markdown pages keep it.
A block already so fails with no_change.

  moonnotes set Release#'#7~p2ka' --done
  moonnotes set Weekly#'This week' --seq-auto
  moonnotes set Weekly#Risks --bg light-red --color red
  moonnotes set Weekly#b12 --nowrap 2,3"),
    (&["replace-text", "substitute"], "moonnotes replace-text DOC FIND WITH [--regex]

Find and Replace › Replace All: every hit of FIND in the title and text (any case, as the
find box), replaced, as one change; inline objects are left alone. --regex:
FIND is a regular expression and WITH may use $1, ${name}. Text matches as it
reads: bold, italic, links and inline code need no Markdown, and keep their
style. A FIND with Markdown marks (**bold**) that matches only as text is
replaced so, with a note on stderr. No hit: no_match (exit 3), with the
closest text and its refs, nothing written.

  moonnotes replace-text Weekly v1.2 v1.3
  moonnotes replace-text Weekly '(\\d+)pm' '$1 pm' --regex"),
    (&["comments"], "moonnotes comments [DOC] [--in FOLDER] [--status open|solved|all] [--all] [--solved]

Comments: a page's threads, or (no DOC) those of every page in FOLDER and its
folders, the whole library without one; the open ones unless --status says
otherwise. Each has its id, status, what it is on (anchor: text, block, page,
or deleted when its words are gone — Original text deleted), the words (quote), the blocks
(refs) and every reply. --json for all of it.

  moonnotes comments Weekly
  moonnotes comments --in Projects --status all --json"),
    (&["comment"], "moonnotes comment DOC#REF TEXT [--quote PHRASE [--occurrence N]] [--author NAME]
moonnotes comment DOC --page TEXT
moonnotes comment reply DOC ID TEXT | edit DOC ID --reply RID TEXT
moonnotes comment react DOC ID EMOJI [--reply RID]
moonnotes comment solve|reopen DOC ID | delete DOC ID [--reply RID]

A new comment on a block: on PHRASE in its words (the Nth time it is there), on
all of them, or on the block itself when it has none (an image, a code block, a
board); --page: on the whole page (a comment on the page). TEXT may use Markdown inline
(links, **bold**). The author is --author, else $MOONNOTES_AUTHOR, else your
account's name: an agent writes its own name. `reply` answers a thread,
`edit` changes a reply, `react` gives an emoji on a reply (the first without
--reply; again takes it back), `solve` and `reopen` settle it or open it again,
`delete` removes a reply (the first: the whole thread) or the thread.

  moonnotes comment Weekly#Risks 'Numbers, please' --quote 'behind schedule'
  moonnotes comment reply Weekly c3k9x2m1q8z0a 'Added' --author Agent
  moonnotes comment react Weekly c3k9x2m1q8z0a 👍
  moonnotes comment solve Weekly c3k9x2m1q8z0a"),
    (&["tidy-spacing", "spacing"], "moonnotes tidy-spacing DOC

Add Spaces Between Chinese and English: a space between Chinese and Latin letters or digits, everywhere
in the document (title, tables, folded text; not code), as the app's menu does."),
    (&["rename"], "moonnotes rename ITEM TITLE

A document or a folder (FOLDER/: a trailing slash says it is the folder). The
file follows the title. Mentions in other documents keep working. A top-level
folder is renamed with `moonnotes folders rename`."),
    (&["mv"], "moonnotes mv ITEM… FOLDER
moonnotes mv ITEM --before ITEM | --after ITEM | --start | --end [--in FOLDER]

Into FOLDER (a full path; a top-level folder's name alone: its top), as a
drag in the sidebar: documents and folders (FOLDER/), several at once in one
commit. Into another top-level folder the files go over and mentions of them
keep working. With a place, ITEM goes among its siblings in the sidebar's
order (`ls --sort place`): before or after one, first, last; --in moves it
there first.

  moonnotes mv Work/Weekly Work/Old Work/Drafts/ Archive
  moonnotes mv Work/Weekly --before Work/Monthly"),
    (&["rm"], "moonnotes rm ITEM…

To the trash (a folder with what it holds), kept there as long as `moonnotes
settings` says (30 days unless changed); `moonnotes untrash` brings it back."),
    (&["table"], "moonnotes table DOC[#REF] [--table T] [--view V] [--where 'FIELD OP VALUE']… [--any]
      [--sort FIELD[:desc]]… [--group FIELD]… [--fields A,B] [--limit N] [--offset N]
      [--stats [sum,average…]] [--as json|csv|md]
moonnotes table add DOC[#REF] --set Field=Value … | --rows JSON|-
moonnotes table update DOC[#REF] ROW --set Field=Value … | --rows JSON|-
moonnotes table update DOC --where COND… --set Field=Value …
moonnotes table delete DOC[#REF] ROW… | --where COND…
moonnotes table duplicate DOC[#REF] ROW… | --where COND…     each copy right below its row
moonnotes table move DOC[#REF] ROW… --before ROW | --after ROW | --to N|start|end
moonnotes table import DOC (--csv FILE|- | --rows JSON|-) [--create-fields]
moonnotes table field add DOC NAME --type T [--options A,B] [--formula EXPR] [--link TABLE [--two-way] [--single]]
      [--lookup LINKFIELD.FIELD [--rollup R]] [--format F] [--after FIELD]
moonnotes table field change DOC NAME [--name NEW] [--type T] [--options A,B] [--add-option X] [--remove-option X]
      [--rename-option OLD=NEW] [--formula EXPR] [--link TABLE] [--lookup L.F] [--format F]
moonnotes table field rename DOC NAME NEW  |  moonnotes table field delete DOC NAME…
moonnotes table field duplicate DOC NAME   Duplicate field: \"NAME copy\" after it, its cells copied
moonnotes table view DOC                   the views and their settings
moonnotes table view add DOC NAME [--kind grid|kanban|calendar|gantt|form]
moonnotes table view set DOC NAME [--where COND]… [--any] [--sort F[:desc]]… [--group F]… [--hide A,B]
      [--show A,B] [--nowrap A,B] [--wrap A,B] [--order A,B…] [--stack F] [--date F] [--end F] [--stats F=sum,…] [--clear filter|sort|group|stats|hidden]
moonnotes table view rename DOC NAME NEW  |  moonnotes table view delete DOC NAME
moonnotes table new DOC NAME [--fields A,B | --csv FILE|-]   another table in the file
moonnotes table rename DOC NAME NEW  |  moonnotes table remove DOC NAME [--force]

A database file, or the database block REF in a document; --table picks one of
its tables (the first by default). Rows have ids that last (r12).

Reading: every row in the table's order, or with --view a view's filter, sort,
group and hidden fields; --where / --sort / --group add to the view (their
sorts and groups come first). OP: = != ~ (contains) !~ > >= < <= empty
notempty before after; only those
the field's type takes (the error lists them). Conditions hold together;
--any: any of the given ones. A date compares with a day (2026-11-26) or one
relative to today: today, yesterday, tomorrow, this_week, last_week,
next_week, this_month, last_month, next_month, past_7, next_7, past_30,
next_30, or any number: past_14. Grouped output comes in sections (JSON:
groups with field, value, count, rows). --stats gives each column's summary
(numbers sum/average/min/max, dates earliest/latest, checkboxes
checked/unchecked, the rest filled/unique, or the view's own), or the ones
named. --as csv|md prints the shown rows and fields as CSV or a Markdown
table. The output lists the file's tables and views, and each field's type,
options, formula, link or lookup.

Writing: values are text as the app shows them, written as if pasted:
numbers, dates, checkboxes (true/false), select options (new ones are
added), several joined with commas; a link takes the other table's
rows by their first field's text, or by id (r12). Computed fields
(formula, lookup, auto_number, created/modified time) cannot be written.
--rows takes [{\"Field\": value}]; for update each needs \"_id\". import
adds rows by column name: a column no field has is an error unless
--create-fields (its type guessed from the values).

Fields: types by key or the app's name (single_select, link…):
text single_select multi_select person date attachment number checkbox url
formula lookup auto_number phone email location barcode progress currency
rating link created_time modified_time. A formula is checked before it is
saved (bad_formula, with where). A type change converts the cells and says
how many could not be. --format: plain, thousands, percent, a digit
(decimals), currency=$, stars=N, prefix=X, time, a date format (dash, cn…).
The first field cannot be deleted; the last view and the last table cannot
be removed; a table other tables link to needs --force (those links turn to
text). A view's --nowrap fields keep their text to one line, cut with an
ellipsis, in any row height (line wrap off; --wrap turns it back on). The subcommand words come first: a document called view, new, field…
is named by its file name (view.sqlite) or path.

  moonnotes table Books --view Reading --where 'Rating >= 9' --sort Rating:desc
  moonnotes table Books --where 'Finished = this_month' --stats --as md
  moonnotes table update Books --where 'Status = To read' --set Status=Reading
  moonnotes table field add Books Writer --type link --link Authors --two-way
  moonnotes table view set Books Board --group Status --hide Notes
  moonnotes table view set Books Table --nowrap Summary"),
    (&["board"], "moonnotes board DOC[#REF] [--full]
moonnotes board add DOC[#REF] --elements JSON|- [--replace]
moonnotes board rm DOC[#REF] ID…
moonnotes board set DOC ID… [--x N] [--y N] [--stroke #hex] [--fill #hex|none] [--opacity 0-100] [--link URL|none]
moonnotes board duplicate|front|back|forward|backward|group|ungroup|lock|unlock DOC ID…
moonnotes board align DOC left|right|top|bottom|center|middle ID…
moonnotes board distribute DOC x|y ID…  |  moonnotes board flip DOC x|y ID…

A board file, or the board block REF in a document. `board` lists elements
(id, type, position, size, text or label, arrow ends) and their bounds;
--full adds the scene as Excalidraw JSON. `board add` takes Excalidraw
element skeletons, as convertToExcalidrawElements does: type (rectangle,
ellipse, diamond, text, arrow, line, frame), x, y, optional width, height,
label: {text}, text (for text), strokeColor, backgroundColor, id (to point
arrows at), start/end: {id} for arrows. New elements go on top; --replace
clears the board first. The rest are the selection's menu: set moves
elements (their labels with them) and colors them; duplicate (the copy
offset, as ⌘D), the layer order, grouping (an element in a group brings its
group, as a click does), aligning (2 or more), distributing (3 or more), flipping, locking.

  moonnotes board add Architecture --elements '[{\"type\":\"rectangle\",\"id\":\"a\",\"x\":0,\"y\":0,\"label\":{\"text\":\"App\"}},{\"type\":\"rectangle\",\"id\":\"b\",\"x\":300,\"y\":0,\"label\":{\"text\":\"CLI\"}},{\"type\":\"arrow\",\"x\":100,\"y\":35,\"start\":{\"id\":\"a\"},\"end\":{\"id\":\"b\"}}]'"),
    (&["history"], "moonnotes history DOC [VERSION]
moonnotes history save DOC [--label NAME]
moonnotes history label DOC VERSION [NAME]
moonnotes history delete DOC VERSION…
moonnotes history copy DOC VERSION [TITLE]

The versions kept of DOC, newest first (each save keeps the text it
replaced). With VERSION (its name, or 1 for the newest, 2 …): what changed
from it to now. The rest are Version history's buttons: save (Save this version, named
or not), label (rename; no NAME clears it), delete, copy (Save as a copy: a new
document from that version, \"<title> (<name or time>)\" by default)."),
    (&["restore"], "moonnotes restore DOC VERSION
moonnotes restore PATH --at TIME [--exact] [--all] [--dry-run]

DOC put back as it was at VERSION. What it has now is kept as a version
first, so a restore can itself be undone.
--at: a file or folder of a synced folder (FOLDER/path, or a path on disk;
FOLDER alone for all of it) as the cloud's history had it at TIME (see
`moonnotes help log`), files removed since put back too; files made since stay
unless --exact. The restoring goes up as a new change, so it can be undone
the same way. MoonNotes's own files (.moonnotes/) stay as they are unless --all.

  moonnotes restore Notes/Weekly --at yesterday
  moonnotes restore Notes --at \"2026-12-08 15:00\" --dry-run"),
    (&["log"], "moonnotes log [PATH] [--in FOLDER] [--by WHO] [--since TIME] [--limit N] [--all] [--json]

A synced folder's changes, newest first, from the cloud's history: each with
its id, time, who made it (the agent, from the CLI or MCP; your own edits
just name the device) and from which device, and the files it touched. PATH
(FOLDER/path, a path on disk, or FOLDER) keeps the changes that touched it,
a file removed since included; without it, --in FOLDER or the only synced
folder. --by keeps those whose writer or device has WHO in it. MoonNotes's own
files (.moonnotes/) are left out unless --all.
TIME: 2h, 3d, 1w (ago), yesterday, 15:00 (today), 2026-12-08 15:00.
A CHANGE (show, diff, restore --at): an id or its start, @0 the newest, @1
the one before …, or a TIME (the last change by then).

  moonnotes log Notes/Weekly --by claude
  moonnotes show @0"),
    (&["show"], "moonnotes show CHANGE [PATH] [--in FOLDER] [--all] [--json]

What one change (see `moonnotes help log`) did: for each file, a page's blocks
added (+), removed (-) and changed (~, before → after); other text by line;
anything else by size. PATH keeps one file or folder."),
    (&["blame"], "moonnotes blame DOC [--limit N] [--json]

Each block of a synced page (DocxXML or Markdown) with the change it last
changed in: its id, when, who (the agent, or the device for your own edits).
Blocks changed on disk and not synced yet say so. It looks back over the
newest N versions (60); a block the same in all of them names the oldest.

  moonnotes blame Notes/Weekly"),
    (&["revert"], "moonnotes revert CHANGE [PATH] [--take PATH]… [--dry-run] [--json]
moonnotes revert --batch ID [PATH] [--take PATH]… [--dry-run]

Undo a change (see `moonnotes help log`), or with --batch every change one
round of an agent made (a CLI, MCP or script process is one round, or what
MOONNOTES_BATCH named; `moonnotes log --json` shows each change's batches), as a new
change, which can itself be undone. PATH keeps one file or folder. A file
changed since is merged block by block where it is a DocxXML page (the
round's blocks undone, later edits kept); where that can't be done it is
left as it is and listed, unless --take names it (then the later changes to
it are undone too; they stay in the history).

  moonnotes revert --batch 3f9a1c2b7d0e --dry-run
  moonnotes revert @0"),
    (&["diff"], "moonnotes diff [PATH] [FROM [TO]] [--in FOLDER] [--all] [--json]

What differs in a synced folder or one of its files, from FROM (a change or
time, see `moonnotes help log`; the last change without it) to TO (another; the
files as they are now without it), as `moonnotes show` shows it.

  moonnotes diff Notes/Weekly yesterday
  moonnotes diff Notes @3 @0"),
    (&["trash"], "moonnotes trash [--in FOLDER]
moonnotes trash purge NAME… --force  |  moonnotes trash empty --force

What is in the trash (kept 30 days unless `moonnotes settings` says otherwise),
with ids for `moonnotes untrash`. Each top-level folder has its own; untrash puts
a document back where it was. purge and empty (Empty trash) delete
for good: they need --force (else error confirm), or --dry-run to see what
would go."),
    (&["untrash"], "moonnotes untrash NAME…

Brings the documents and folders called NAME (or with that id) back from the trash, to where they were."),
    (&["import"], "moonnotes import PATH… [--in FOLDER]

Copies into the library, the originals left alone: a file — Markdown (.md,
.txt; pictures beside it are copied in), DocxXML (.xml), CSV/TSV (as a
database), .excalidraw (as a board); a folder of notes (Obsidian, Typora, any
Markdown) as a folder, its sub-folders, front matter and file times kept,
![[embeds]] found as Obsidian finds them, hidden folders and node_modules
skipped; or SiYuan (a workspace, its data folder, a notebook, a .sy.zip),
several notebooks inside one folder, each database a database file (related ones in
one file), with a report of what changed form (siyuan in the JSON: degraded,
block_refs, broken_refs, tables, table_losses, databases …)."),
    (&["settings"], "moonnotes settings [--in FOLDER] [--trash-days N] [--history-limit N] [--set KEY=VALUE]…

Settings › Library for each top-level folder (or the one --in names): how many days
the trash keeps things (1–30), how many versions each document keeps (1–30).
Also shows where quick notes go (the app's preference; set it in the app), and
Settings › Editing, which --set changes (the app takes it when it next comes forward):
  backspace_to_title, cjk_spacing, markdown_shortcuts, auto_pair,
  smart_punctuation, calculate, vim, vim_switch_input, code_wrap,
  typewriter, smooth_caret, paragraph_focus, page_numbers, spell_check,
  grammar_check   on | off
  insert_menu list | tiles          quick_new last | document | markdown
  code_indent 4 | 2 | tab           paste formatting | text
  image_width original | 25 | 50 | 75 | 100
  image_align center | left         comments_pane always | when_needed
and Settings › Network & Privacy › Send crash reports: crash_reports on | off
e.g. moonnotes settings --set code_wrap=on --set code_indent=2"),
    (&["assets"], "moonnotes assets | moonnotes assets clean [NAME…]

Check for Unused Assets: the files in .assets no document uses, with sizes;
clean moves them (or the ones named) out, as the app does."),
    (&["info"], "moonnotes info ITEM

Page info: path, id, kind, top-level folder, created and modified, pinned, the
file on disk; created as the row under the app's title says it (a date in the
front matter, created or date, first); for a document words and characters (as the app counts), bytes, versions
kept and rev; for a folder how many documents and folders it holds."),
    (&["props"], "moonnotes props DOC [--icon EMOJI|none] [--cover FILE|none] [--cover-x N] [--cover-y N]
      [--width standard|wide|full] [--reading on|off] [--refs on|off] [--outline on|off]
      [--info-row off|created,modified]
      [--set KEY=VALUE]… [--type KEY=text|list|number|checkbox|date|datetime]…
      [--add KEY=ITEM]… [--remove KEY=ITEM]… [--rename OLD=NEW]… [--unset KEY]…
      [--yaml TEXT]

A document's own settings, shown, or set: its icon, cover (a picture copied
in; -1…1 places it), page width, Reading mode, the list of references, the pinned outline, the
page info row under the title. Icon and cover are a MoonNotes document's.

Properties (a Markdown file's front matter, a MoonNotes document's <properties>), as
the panel under the title edits them: --set gives a value (in the type the
property has; a new one's from what it looks like: 5, 2026-12-05, true…;
tags and aliases take items split at commas); --type changes a type,
keeping what fits; --add and --remove change a list's items; --rename and
--unset; --yaml replaces them all with that YAML. Each flag repeats; only
the lines of what changed are rewritten in the file.

  moonnotes props Weekly --icon 📝 --width wide
  moonnotes props Dune --set Status=Reading --add tags=sci-fi,novel --type Rating=number"),
    (&["convert"], "moonnotes convert DOC --to md|doc [--force]

Turn into Markdown / Turn into a MoonNotes document: the file changes format (its text before is
kept as a version). What the other format cannot hold (colors, columns,
icon and cover…; front matter the other way) is listed in error confirm;
--force goes ahead."),
    (&["export"], "moonnotes export DOC --to FILE.md [--all] [--force]
moonnotes export BOARD --to FILE.svg|FILE.excalidraw
moonnotes export --git DEST [--in FOLDER]

Download as → Markdown: text only, or with --all everything (pictures, files and each
board's SVG and .excalidraw in assets/ beside it). A board exports as SVG or
Excalidraw. An existing file needs --force. PDF and printing need the app; a
database exports with `moonnotes table DOC --as csv`.

--git: the folder and its whole history as a Git repository in DEST (new or
empty; several folders: one each in DEST/<name>), one commit per version, by
who wrote it, from which device, at its time: the cloud's history, so the
folder must sync (`moonnotes sync on`). Versions whose
contents are gone (older history thinned) are left out. Run again on the same
DEST: what is new is added, and files you changed there are left as they are."),
    (&["batch"], "moonnotes batch [JSON|-]

A JSON list of operations, [{\"op\": NAME, \"args\": {…}}, …] (the names
`moonnotes call` takes), from the argument or stdin, run in order as one
commit: if one fails, nothing is written. The output has each one's result
under results, and what was written under changes.

  echo '[{\"op\":\"mkdir\",\"args\":{\"name\":\"Archive\"}},{\"op\":\"mv\",\"args\":{\"doc\":\"Weekly\",\"folder\":\"Archive\"}}]' | moonnotes batch"),
    (&["run"], "moonnotes run [FILE|-] [-e CODE] [--timeout SECS] [--dry-run]

A JavaScript script against `lib` (see `moonnotes guide`, \"Script API\"). The
whole script is one transaction: if it throws or times out (60 s), nothing
is written. Top-level await and return work; a returned value is printed.

  moonnotes run -e 'return lib.find(\"budget\").results.map(r => r.path)'"),
    (&["call"], "moonnotes call OP [JSON|-]

Any operation by its name with JSON arguments, as `lib.call` in a script.
Operations: ls find load outline read blocks links check history trash_list
info props settings assets (reading; props and settings also write);
insert replace remove move set create mkdir rename mv trash pin unpin lock unlock
duplicate restore untrash import convert replace_text tidy_spacing
comments comment_add comment_reply comment_edit comment_react comment_solve
comment_reopen comment_delete
trash_purge version_save version_label version_delete version_copy
assets_clean table table_add table_update table_delete table_duplicate
table_move table_import table_field_add table_field_change
table_field_duplicate table_field_delete table_views table_view_add
table_view_set table_view_rename table_view_delete table_new table_rename
table_remove board board_add board_remove board_set board_act; export
(shell only). Arguments are the commands' options by name, the
document as \"doc\" and a block as \"at\". `load` is what lib.doc does:
a document's path, title and rev loaded into the script (not shown in the
app; that is `moonnotes open`).

  moonnotes call blocks '{\"doc\": \"Weekly\", \"kind\": \"todo\", \"done\": false}'"),
    (&["mcp"], "moonnotes mcp [--library DIR]

An MCP server on stdin/stdout with two tools: `moonnotes` (a command line) and
`quiet_run` (a script). For agents that speak MCP but have no shell. E.g. in
an MCP client's settings: {\"command\": \"moonnotes\", \"args\": [\"mcp\"]}

  moonnotes mcp --app [--web DIR] [--library DIR]

Also MoonNotes itself in the agent's side panel (Codex's MCP Apps): the tools
`open_quiet`, `open_in_quiet` and `search_notes` (the composer's @-mentions),
the page `ui://moonnotes/panel` and each document as `moonnotes://doc/PATH`. The page
edits the real files through a server on 127.0.0.1 (a random port, a token of
its own), which takes the same write lock as the app. DIR: the web build
(else MOONNOTES_WEB_DIR, else ../Resources/web beside this program, else the copy
fetched once per version from moonnotes.invalid, ~11 MB).

  moonnotes mcp --fetch-web

Fetches that copy now, if it isn't here yet, and prints its folder."),
    (&["folders"], "moonnotes folders [ls] | moonnotes folders add PATH [--force] | moonnotes folders remove NAME|PATH|KEY
moonnotes folders rename NAME|PATH|KEY NEW | moonnotes folders order NAME|KEY…

The top-level folders MoonNotes's sidebar lists on this computer (Home), as
Add Folder / Remove from Sidebar in the app keep them: each line is name, path on disk,
key, and `default` for the one new things go to. `add` opens a folder where it
is (nothing is copied; a hidden .moonnotes folder is made in it); it must exist,
not be open already, not be inside one that is open, not hold one, and not be
a disk's top, the home folder or a system folder. A folder with a great many
files (dependencies and build output not counted) asks first, as the app does:
--force adds it anyway.
`remove` takes it off the sidebar; its files stay as they are. `rename`
renames the folder on disk (Rename); `order` puts the ones named first, in
that order, as a drag in the sidebar. A running
MoonNotes shows the change within a few seconds. --dry-run checks, writes nothing.

  moonnotes folders add ~/Documents/Notes
  moonnotes folders remove Notes"),
    (&["window", "windows"], "moonnotes window front | fullscreen [--exit] | center [--screen N] | size WxH
moonnotes window move X,Y [--screen N] | maximize | minimize | status [--json]

MoonNotes's window, as the user would arrange it. `front` brings MoonNotes forward
without changing what it shows, starting it when it isn't running; every other
command needs it running (not_running, exit 1). The rest act on the front
window, or the one --window names: its number in `status` (1 is the front
one), its id, or words of its title.
`size` and `move` are in points (what the system's display settings call the
screen's size), `move` from the top-left of the window's screen, or of screen
N (1 the main one; `status` lists them). `center` uses the screen's free part,
without the menu bar and Dock. `fullscreen --exit` leaves full screen; size,
move and center ask for that first (bad_state). Each prints the window as it
is afterwards, as `status` does: number (* in front), size, place, screen,
fullscreen or maximized, title. On Wayland an app may not place its windows:
move and center fail with unsupported. --dry-run prints the request only.
This talks to the running app over a channel of its own that only your user
can open; a web page's `moonnotes://` link can't move windows.

  moonnotes window front
  moonnotes window size 1280x800 && moonnotes window center
  moonnotes window move 0,0 --screen 2
  moonnotes window status --json"),
    (&["render"], "moonnotes render DOC[#REF] --png [--out FILE.png] [--width N] [--scale N] [--theme light|dark] [--section]
moonnotes render BOARD --png [--region X,Y,W,H | --elements ID,… | --frame NAME]

Draws a document as MoonNotes shows it into a PNG, to look at what was written:
tables, equations, Mermaid diagrams, code, pictures, embedded tables and
boards, in the light or dark look. The app draws it out of sight: no window
shows, the user's work is not interrupted, nothing in the library changes,
and MoonNotes needn't be running. It takes a few seconds.
A block (DOC#REF) is cut out of the page with a little margin; with
--section a heading takes its whole section. --width is the page's width in
points (900; a wide table may need more), --scale the pixels per point (2).
A board is its own picture, as its image export: all of it, or a rectangle of
the board (--region, in its coordinates as `moonnotes board` lists them), some
elements (--elements, labels go with their shapes) or a frame (--frame, its
name or id). Without --out the picture goes to the temporary folder's
quiet-render/, named after the document; the path is printed (--json: file,
width, height). Needs macOS or Windows (unsupported elsewhere).

  moonnotes render Weekly --png
  moonnotes render 'Weekly#This week' --section --png --theme dark
  moonnotes render Architecture --png --frame 'Sign-in flow' --out /tmp/login.png"),
    (&["sync"], "moonnotes sync login [--device | --email [ADDRESS] [--code CODE]] | logout [--everywhere] | status [--json] | check [--json]
moonnotes sync devices [--json] | devices sign-out ID
moonnotes sync on FOLDER [--join LIBRARY [--merge]] | off FOLDER | now [FOLDER] [--merge]
moonnotes sync conflicts [FOLDER] [--json] | resolve DOC --keep mine|theirs|both
moonnotes sync list-remote | clone LIBRARY DEST | history DOC | restore DOC VERSION | export DEST
moonnotes sync deploy [--wrangler | --token-stdin] [--name N] [--domain HOST] [--storage auto|do|r2] [--region R] [--quota-gb N]
moonnotes sync connect LINK | connect ADDR KEY | connect - | recover ADDR [--wrangler | --token-stdin] | server [official|ADDR] | pair | rotate-key | upgrade-server [--name N] [--wrangler | --token-stdin]
moonnotes sync space [LIBRARY [--history | --duplicates] [--type T] [--sort S] [--limit N] [--offset N]] [--json]
moonnotes sync space clear LIBRARY [--older-than 30d | --deleted | --internal | --path P…] | remove LIBRARY | purge LIBRARY
moonnotes sync mirror [URL --in FOLDER [--branch B] [--token -] | --in FOLDER [--repo OWNER/NAME | --create NAME] [--branch B]] [--now] [--off] [--force]
moonnotes sync e2ee [status] | setup | recover [--code CODE] | recovery-code | pair [--qr] | join [CODE] | allow [ID] [--wait S] | request | remove DEVICE | encrypt FOLDER

MoonNotes's cloud sync. This computer's CLI and app are one device: one sign-in
(kept in the system keychain), one set of synced folders. `login` opens the
browser to sign in with Google (--device: a code to enter on another device;
--email: a code sent to the address, typed here, or, without a terminal, sent
now and given with --code afterwards);
`logout --everywhere` signs every device of the account out first. `devices`
lists where the account is signed in; `devices sign-out ID` signs one out
(its folders stay on it).
`on` uploads a top-level folder (resumable) and keeps it synced; --join links
it to a library already in the cloud instead of making one; with --merge the
two are put together at once (a file both have, differently, keeps this one
and gets the cloud's as a conflict copy), a copy of the folder kept first,
and a folder syncing with another library moves over to this one. `off` stops; the
files stay. `now` syncs one folder, or every synced one (one that can't says
why on its line, the rest still sync); when both the folder and the
cloud already had files, --merge puts them together. `conflicts` lists the
documents both this device and another changed in the same place, still to
decide (MoonNotes kept this device's; the app shows a bar on each); `resolve`
decides one: --keep mine leaves it, theirs takes the other device's, both
keeps the two. A file deleted or moved away since: theirs brings their
version back, mine lets it go. `list-remote` lists the
cloud's libraries, `clone` downloads one into a new or empty DEST and adds it
to MoonNotes's folders. `history` lists a document's cloud versions (DOC as
FOLDER/path or a path on disk), `restore` puts one back (its number or
commit) as a new edit. `export` downloads every library into DEST.
`space` shows the account's cloud space, each library's share by type, its
version history and what clearing would free; `space LIBRARY` lists its
largest files (--history: what older versions hold, --duplicates: files with
the same contents, stored once; --type pictures|attachments|documents|tables,
--sort size|name|time|versions). `space clear` clears a library's version
history: all of it, or only older than a time, deleted files', MoonNotes's own
(--internal) or some files' (--path, repeatable). `space remove` deletes a
library no folder here syncs with from the cloud (30 days to bring it back);
`space purge` deletes a removed one for good.
`mirror URL --in FOLDER` copies the folder's whole history, one Git commit per
version, to a Git repository (GitHub, Gitea, any https address) and keeps it
there: `sync now` pushes what is new, at most every 10 seconds. One way only:
nothing comes back from it. The folder must sync (its cloud history is what
goes). The token (one that can write
the repository) comes from MOONNOTES_MIRROR_TOKEN or stdin with --token - and is
kept in the system keychain; files over 100 MB stay out on GitHub. With the
GitHub CLI installed and signed in, `--repo OWNER/NAME` (a bare NAME is under
your own account) or `--create NAME` (a new private repository) replaces both
the URL and the token: gh's own sign-in is used, so nothing is copied. Without
URL it lists the mirrors; --now pushes them now; --off stops (the repository
stays); --force overwrites a branch something else pushed to, or starts over
when the folder's history changed (a folder synced with another library).
`e2ee` is end-to-end encryption: contents, names and history encrypted on
the devices, the service holding only what it can't read. `setup` makes the
account's keys on the first device and prints the recovery code, once (28
letters and digits in groups of four, XXXX-XXXX-…); `pair` on a device with the keys shows a code,
`join CODE` on the new one takes it (both show four digits to compare;
--qr: a moonnotes://pair link for a phone to scan); `request` on a new device
asks to be let in and `allow` on one with the keys lets it in, as the app's
Allow does (the oldest asking, or ID; --wait S waits that long for one);
`recover` gets the keys back on this device with the code (any case, dashes
and spaces as you like; an older code's 24 words work too); `recovery-code`
makes a new recovery code and prints it once (the one before stops working; no
device keeps one); `remove DEVICE` takes a device off the list (what is
written from then on it can't read);
`encrypt FOLDER` encrypts a synced folder's cloud copy with its whole history
(resumable), after which the service keeps none of it readable. With
MOONNOTES_E2EE=1, folders turned on from then are encrypted from the start.
`check` says which proxy sync goes through and whether the server this
computer syncs with (MoonNotes's, or your own) and Google's sign-in can be
reached, with a hint when the server can't be. The proxy is HTTPS_PROXY or ALL_PROXY when
set, else the system's (Windows's and macOS's proxy settings, an automatic
PAC setup too); each proxy is tried in turn, then a direct connection.
MOONNOTES_CLOUD_API picks the service (default https://moonnotes.invalid).

A server of your own: `deploy` puts MoonNotes's sync server on your Cloudflare
account (the free plan is enough; no MoonNotes account, no Google sign-in) and
connects this computer to it. It needs a Cloudflare API token, piped in with
--token-stdin or in CLOUDFLARE_API_TOKEN; with neither it prints the page that
makes one with the right permissions. --wrangler takes wrangler's sign-in instead
(`npx wrangler login`, one Allow in the browser; needs Node.js). --domain HOST also serves it on a
hostname of a domain in the account (workers.dev isn't reachable from
mainland China); --region picks where the data lives (enam, wnam, sam, weur,
eeur, apac, oc, afr, me; default: near this computer). It prints a link that
connects any device: `connect LINK` on another computer (`connect -` reads it
from stdin), or `pair` for a one-time code and a QR code to scan with a phone.
`rotate-key` makes a new key (the old link stops working; connected devices
stay). `recover ADDR` makes one with the Cloudflare account the server runs on,
when no device is connected any more and the link is lost (the token kept from
deploying here, else --token-stdin / --wrangler), and connects this computer. `upgrade-server` brings the server to this version. `server` says which
server this computer syncs with; `server official` goes back to MoonNotes's, and
`server ADDR` to an own one connected before. Each keeps its own sign-in and
folders. `devices` lists and signs out devices of your server too.

  moonnotes sync deploy --token-stdin < token.txt
  npx wrangler login && moonnotes sync deploy --wrangler
  moonnotes sync on Notes
  MOONNOTES_MIRROR_TOKEN=github_pat_… moonnotes sync mirror https://github.com/me/notes --in Notes
  moonnotes sync mirror --in Notes --repo me/notes
  moonnotes sync mirror --in Notes --create quiet-notes
  moonnotes sync history Notes/Weekly.xml && moonnotes sync restore Notes/Weekly.xml 2"),
    (&["open"], "moonnotes open DOC[#REF] [--dry-run] | moonnotes open --folder FOLDER | moonnotes open --trash

Shows the document in MoonNotes, scrolled to the block REF names and with that
block selected (REF as `moonnotes read` takes it: #3~k7f2, #2.1 or a heading's
text), a folder's page (a top-level folder's name opens its own), or the
trash (after `moonnotes rm`, say). `moonnotes new … --open` opens what it made. MoonNotes
is launched if it isn't running. It goes through a moonnotes:// link, which only
navigates: it prints the link; --dry-run prints it without opening it. The
link goes to the installed MoonNotes (a development preview does not take them). With
--library DIR, that folder must be open in MoonNotes (`moonnotes folders add`).

  moonnotes open Work/Weekly#Risks
  moonnotes open --folder Work/Projects"),
    (&["duplicate", "cp"], "moonnotes duplicate ITEM [TITLE]

Duplicate: a copy of the document (a board, a database, a folder's body text too) or
the folder (FOLDER/, with all it holds) beside it, titled TITLE or \"<title> copy\" as the app names it. Links inside the
copy still point where they pointed.

  moonnotes duplicate Work/Weekly \"Weekly template\""),
    (&["pin", "unpin"], "moonnotes pin ITEM… | moonnotes unpin ITEM…

Pin / Unpin: the document or folder shows in the sidebar's Pinned list
list (`ls --json` says `pinned`). The file itself is not touched.

  moonnotes pin Work/Weekly"),
    (&["lock", "unlock"], "moonnotes lock ITEM… | moonnotes unlock ITEM…

Lock / Unlock: a locked document is not edited, renamed, moved or put in the trash
(by MoonNotes, moonnotes or an agent) until it is unlocked; writes fail with `locked`.
A locked folder (FOLDER/, a top-level one too) holds everything in it, what goes
in later too, and takes nothing new. The lock syncs; its files are marked
read-only (macOS: locked) for other programs. `ls --json` says `locked`.

  moonnotes lock Work/Contract
  moonnotes unlock Work/"),
    (&["telemetry"], "moonnotes telemetry [on|off|status]

moonnotes counts how often its commands run: per day, how many ran and failed and
which commands (by name), under a random id for this computer. Never the
library, documents, titles or arguments. Finished days are sent once a day to
moonnotes.invalid, with moonnotes's version and the system (macos/windows, arm or
x86). `status` shows what is kept and waiting; `off` stops it and forgets the
id. Nothing is counted while DO_NOT_TRACK or MOONNOTES_NO_TELEMETRY is set, in CI,
or while Settings › General › Anonymous usage statistics
is off in MoonNotes (untouched, it follows Check for updates automatically)."),
    (&["guide", "skill"], "moonnotes guide
moonnotes guide import [--in FOLDER]

The full guide for agents: addressing, every command, the script API,
examples. It matches this moonnotes; the agent skill (npx skills add
zaorenn/moonnotes) carries the same guide as its reference.

`guide import` is Settings › About › Import the latest guide: the Getting started guide that comes with this
version, as a new folder at the top of a top-level folder: \"MoonNotes Guide\", numbered when the name is taken. Nothing there
is overwritten; pictures the library already has under another file of the
same name go to .assets/guides-2/ (and so on). --in picks the top-level folder
(default: the one MoonNotes first put the guide in, else the first).

  moonnotes guide import --in \"MoonNotes Notes\""),
];

pub fn of(cmd: Option<&str>) -> R<String> {
    let Some(c) = cmd else { return Ok(format!("{HELP}\n")) };
    COMMANDS.iter().find(|(names, _)| names.contains(&c)).map(|(_, t)| format!("{t}\n"))
        .ok_or_else(|| fail("usage", format!("no command {c:?}")).hint("`moonnotes help` lists them"))
}
