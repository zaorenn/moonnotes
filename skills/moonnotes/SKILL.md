---
name: moonnotes
description: Read, search, edit and organize the user's MoonNotes notes library (documents, Markdown notes, boards, databases) with the `moonnotes` command line tool. Use it whenever a task touches the user's notes or knowledge base — "my notes", "my library", "MoonNotes" — to find or summarize something in them, write a new note, update or reorganize existing ones, collect todos, query or fill a data table, draw a diagram on a board, or read, answer and resolve the comments the user left on a document (Comments, annotation, "address my comments", "处理 annotation"). Edit the library through `moonnotes`, not by writing its files directly.
---

# MoonNotes: the user's notes library

MoonNotes keeps notes as plain files in the folders the user opened in it:
`.xml` documents, `.md` notes, `.excalidraw` boards and `.sqlite` databases. The
user edits them in the app; you work on the same files with `moonnotes`, which
keeps them valid, rewrites links when a document moves, keeps every replaced
text as a version, and refuses to overwrite a change made since you read.

## First: is `moonnotes` there?

Run `moonnotes version`. If it is not found, it ships inside the MoonNotes app:

- **macOS**: ask the user to click Settings › Agent › Install Command (Agent Connector in 0.2.0) in
  MoonNotes (it links `moonnotes` into `~/.local/bin`), or do it yourself:
  `mkdir -p ~/.local/bin && ln -sf /Applications/MoonNotes.app/Contents/MacOS/moonnotes ~/.local/bin/moonnotes`
  (the app may be in `~/Applications` instead). If `~/.local/bin` is not on
  the PATH, add `export PATH="$HOME/.local/bin:$PATH"` to `~/.zshrc` (or the
  user's shell profile) and call `~/.local/bin/moonnotes` until a new shell.
- **Windows**: the installer puts `moonnotes.exe` on the user's PATH (open a new
  terminal); otherwise it is in the install folder beside `moonnotes.exe`,
  `%LOCALAPPDATA%\Programs\MoonNotes\` by default.
- **Linux**: `bin/moonnotes` in the `.tar.gz` package; the AppImage runs it when
  called through a link named `moonnotes` (`ln -sf /path/to/moonnotes-*.AppImage ~/.local/bin/moonnotes`).
- No MoonNotes, or an app without `moonnotes` in it: ask the user to download
  the latest MoonNotes from https://github.com/zaorenn/moonnotes and open it once.

Then `moonnotes ls` lists the folders the app has open: you are set.

## Commands

```
moonnotes ls [FOLDER] [-r] [--kind doc|md|board|table] [--paths]   what is there (no folder: the top folders); --paths: names to pass on
moonnotes find WORDS… [--in FOLDER]        documents holding every word, with matching blocks and refs
moonnotes outline DOC                      headings with refs and sizes: read this before a long document
moonnotes read DOC#REF --section           one section (refs look like #3~k7f2); the whole: moonnotes read DOC
moonnotes blocks DOC --kind todo --undone  blocks by kind, text, state
moonnotes new TITLE [--in FOLDER] --md '…' a new document from Markdown (--kind md|board|table)
moonnotes insert DOC --end-of '## Risks' --md '…'  add to a section (or --after REF, --start, --end)
moonnotes replace DOC#REF --section --md '…'     rewrite a block or a heading's section
moonnotes set DOC#REF --text '…' | --done  change one block
moonnotes replace-text DOC FIND WITH       every hit of a text, as it reads (bold, links… keep their style)
moonnotes run script.js                    a JavaScript script against `lib`: many steps, one transaction
moonnotes folders add PATH                 put a folder in the app's sidebar (where it is); folders remove NAME
moonnotes open DOC#REF                     show the user a document in the app, at that block
moonnotes window front                     bring MoonNotes forward (or start it); also size 1280x800, center, fullscreen, status
moonnotes render DOC[#REF] --png           draw it into a PNG as MoonNotes shows it, and look at the picture (--section, --theme dark)
```

Paths start at a top folder's name (`MoonNotes/Work/Weekly`; the `.xml` and a
last `/` optional; a folder holding a document of its own name is that
document); a title only one document has works too. `moonnotes ls --paths` prints
paths ready to pass on. A **REF** is what `outline` prints (`#3~k7f2`), a
position (`#3`) or a heading's text (`'## Risks'`, `'#Risks'` or `Risks`). New
content is Markdown; `[[path or title]]` links another document. Reads print
the document's **rev**: pass it back with `--expect-rev REV` when you write.
Every write takes `--dry-run` (prints the diff, writes nothing). Use `moonnotes run`
instead of many commands when the steps do not need your judgement in between.

**Databases.** Rows have ids (`r12`); values are text as the app shows them and
are written as if pasted.

```
moonnotes table Books                                      tables, views, fields and rows
moonnotes table Books --view Reading --where 'Rating >= 8' --sort Rating:desc --fields Title,Rating
moonnotes table Books --group Status --stats --as md         grouped, with each column's Summary
moonnotes table add Books --set Title=Dune --set Status=Reading
moonnotes table update Books --where 'Status = To read' --set Status=Reading --dry-run
moonnotes table delete Books r12
moonnotes table field add Books Rating --type rating          fields, views, tables: moonnotes help table
```

**Comments.** The user selects words in MoonNotes and comments
on them; you read the open comments, make the change each asks for, reply
under your own name and resolve it:

```
moonnotes comments Weekly                    open comments: id, the block ref, the words, every reply
moonnotes comments --in Project               every document's in a folder (none: the whole library); --status all
moonnotes read Weekly#2~xs96                 the block a comment is on (refs are in the listing)
moonnotes comment reply Weekly cl9w7ikg5flx2 'Done: added why it is late' --author Agent
moonnotes comment solve Weekly cl9w7ikg5flx2 --author Agent
moonnotes comment Weekly#2 'Where is this number from?' --quote two weeks --author Agent   a comment of your own on those words
```

Always pass `--author` with your own name, so the user can
tell your replies from theirs. Read `references/guide.md`, "Comments", before
working through someone's comments.

For everything else (the script API, conditions and date ranges, boards,
history, imports) read `references/guide.md` next to this file, or run
`moonnotes guide`; `moonnotes help COMMAND` shows one command.

## Common pitfalls

- **A write that changes nothing fails.** `replace-text` that finds nothing
  exits 3 with `error[no_match]`, `set` on a block already so with
  `error[no_change]`; a ref that names no block with `bad_ref` or
  `stale_ref`. Each error's `hint` lists the closest text or headings with
  their refs: pick one and retry. Never report an edit as done without the
  `saved … rev OLD → NEW` line (or `"committed": true` in `--json`).
- **Match text as it reads.** `replace-text` and `--quote` see the words, not
  Markdown: write `key point`, not `**key point**` (marks are dropped with a note on
  stderr when only the text matches; the style stays).
- **Two headings of one text** fail with `ambiguous_ref` and their refs: use
  the ref (`#7~p2ka`) of the one you mean.
- **Refs go stale** when someone edits the document: on `stale_ref` run
  `outline` again rather than guessing a position.
- **Quote arguments** with `#`, spaces or `'` for the shell: `'Weekly#This week'`,
  `--after '## 2. Plan'`.
- **Read stderr.** An option the command doesn't take did nothing, and says so:
  `note: --to was ignored: not an option of moonnotes ls`. Check `moonnotes help
  COMMAND` and run it again the right way.
- **Look at what you drew.** After a table, equation, Mermaid diagram or
  board, `moonnotes render 'DOC#REF' --png` (a board: `--region`/`--frame`) and
  read the PNG it prints: text output can't show a broken diagram.
- **`moonnotes window` needs MoonNotes running**, but for `front`, which starts it:
  the others fail with `not_running`. Arrange the window only when the user
  asks; `moonnotes open` already brings the page forward.

## Working in someone's library

These are the user's own notes; they may have the app open while you work.

- Read before you write: `outline`, then only the sections you need.
- Prefer adding over rewriting. Do not delete, move, rename, restore or
  rewrite whole sections of existing documents unless the user asked for it.
- For a change across several documents, or a large one, run it with
  `--dry-run` first and show the user the diff when it is not clearly what they asked.
- Put new documents where the user said; if they did not say, where related
  documents are, and tell them where.
- After writing, tell the user what changed: the paths, and what was added or changed.
- If you got it wrong, undo it: `moonnotes history DOC`, then `moonnotes restore DOC 1`.
- On `stale_ref`, `stale_rev` or `conflict` the document changed since you read
  it (the user may be typing in it): read it again and redo the edit; never force it.
- Never write the library's files directly, and leave its `.moonnotes/` folder alone.
