"""A note open in two places at once keeps every word (#488, item 13 of its report).

A database's Note cell opens its note in Record details; the same note can be open as a page in another
window. The two are one document: what is typed in either shows in the other, and each save
writes what both hold. In turns, in a scratch library: the note opened in a window of its own
(Open in new window), then in the main window's Record details, or the other way round; written in the
panel, then in the window, then in the panel again, each save landing before the next is typed.
The note's file must hold all three (the screenshots `page` and `panel` show each place).

Build with --release --features devtools (and the `moonnotes` CLI beside it), then run this file.
FDL_BIN selects another build; PEERS_CASES (window-first, panel-first) the cases.
"""
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("quiet-table-note-peers-")
source = work / "source"
(source / "docs").mkdir(parents=True)
(source / "index.json").write_text("{}")
(source / "preferences.json").write_text(json.dumps({"appearance": "light", "english": True, "seen_version": "9.9.9", "auto_update": False, "quick_hotkey": False}))
db = sqlite3.connect(source / "Books.sqlite")
db.executescript("""CREATE TABLE "书单" ("书名" TEXT, "作者" TEXT); INSERT INTO "书单" VALUES ('三体','刘慈欣');""")
db.executescript("""CREATE TABLE _tables (id INTEGER PRIMARY KEY, name TEXT, position INTEGER, next_auto INTEGER);
CREATE TABLE _fields (id INTEGER PRIMARY KEY, table_id INTEGER, table_name TEXT, name TEXT, position INTEGER, type TEXT, options TEXT, description TEXT);
CREATE TABLE _views (id INTEGER PRIMARY KEY, table_id INTEGER, table_name TEXT, name TEXT, position INTEGER, type TEXT, config TEXT);
CREATE TABLE _meta (key TEXT PRIMARY KEY, value TEXT); INSERT INTO _meta VALUES ('format', '2'), ('app', 'MoonNotes');""")
db.commit()
db.close()

# as table_note.py: a 1300×850 window, light, Chinese
NOTE_1, NOTE_BODY = "845 141", "885 573"
PAGE_BODY = "700 400"          # below the text of the note as a page, in its own window


def run(name, commands, library):
    folder = work / name
    script = work / f"{name}.txt"
    script.write_text(f"resize 1300 850\nwait 1500\nmove 1200 800\n{commands}\nwait 600\nmove 1200 800\nshot end\nquit\n")
    subprocess.run([sys.executable, str(here / "run.py"), str(script), str(library), str(folder)], env=dict(os.environ, FDL_NOBLINK="1"), check=True, timeout=180)
    return folder


source = run("column", "row Books\nwait 1200\n", source) / "lib"
cli = Path(os.environ.get("FDL_BIN") or here.parent.parent / "target" / "release" / "moonnotes").with_name("moonnotes")
subprocess.run([str(cli), "table", "field", "add", "Books", "Reading Note", "--type", "note", "--after", "Author"], env=dict(os.environ, MOONNOTES_HOME=str(source)), check=True, capture_output=True)
# the note made from its empty cell (F2, then Enter on New note)
source = run("note", "row Books\nwait 1200\nclick 845 141\nwait 200\nkey f2\nwait 600\nkey enter\nwait 1500\n", source) / "lib"
note = source / "Books · Note" / "Dune.xml"
assert note.exists(), sorted(str(p.relative_to(source)) for p in source.rglob("*.xml"))

PANEL = f"""window 0
click {NOTE_BODY}
key cmd-down
key enter
type {{}}
wait 1800
"""
PAGE = f"""window 1
click {PAGE_BODY}
key cmd-down
key enter
type {{}}
wait 1800
"""
WINDOW = """hoverrow Books · Note
wait 700
click 30 90
wait 1000
rrow Dune
wait 600
row Open in new window
wait 1500
windows 2
window 1
wait 500
showing Dune
"""
TABLE = f"""window 0
row Books
wait 1200
dclick {NOTE_1}
wait 1200
"""
# the page's window first, then Record details; and Record details first (written in), then the window
cases = {
    "window-first": WINDOW + TABLE + PANEL.format("panel no. Mon paragraph") + PAGE.format("Window Mon paragraph"),
    "panel-first": TABLE + PANEL.format("panel no. Mon paragraph") + WINDOW + PAGE.format("Window Mon paragraph"),
}
for name, first in [c for c in cases.items() if c[0] in os.environ.get("PEERS_CASES", ",".join(cases)).split(",")]:
    out = run(name, first + f"window 1\nmove 1200 800\nshot page\n{PANEL.format('panel no. Tue paragraph')}\nmove 1200 800\nshot panel\n", source)
    text = (out / "lib" / "Books · Note" / "Dune.xml").read_text()
    missing = [w for w in ("panel no. Mon paragraph", "Window Mon paragraph", "panel no. Tue paragraph") if w not in text]
    assert not missing, f"{name}: lost {missing}: {text!r} (see {out})"
print("table note peers ok:", work)
