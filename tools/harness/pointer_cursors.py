"""The pointer over every control: the hand on controls, the
arrow on rows and on what is disabled, the I-beam on text, a grab on what drags, a resize on edges.

Build with --release --features devtools (and the `moonnotes` CLI beside it: `cargo build --release
-p moonnotes_cli` or `scripts/check.sh` builds it), then run this file. FDL_BIN selects another build.
Each case draws a screen and maps the pointer the window asks for every 4 points (the `pointers`
step, GPUI patch 0049 `Window::cursor_style_at`, so nothing has to move the real mouse), then
paints the map over the screenshot: hand blue, I-beam green, grab orange, resize purple, anything
else red, the arrow left clear. It checks the probes below and leaves the maps in the printed folder.

  gallery   every page of the component gallery (MOONNOTES_COMPONENTS)
  page      a page of the review document: sidebar, header, editor
  table     a database with a select, a checkbox and a rating column, its Filter panel open

Pass case names to run only those. A control found on the arrow fails the run; so does a row on the hand.
Requires Pillow.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
from PIL import Image
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("quiet-pointers-")
W, H = 1300, 850
STEP = 4
binary = os.environ.get("FDL_BIN") or str(here.parent.parent / "target" / "release" / "moonnotes")
TINT = {"h": (37, 99, 235), "i": (22, 163, 74), "g": (234, 88, 12), "G": (234, 88, 12), "r": (147, 51, 234), "x": (220, 38, 38)}
NAME = {".": "arrow", "h": "hand", "i": "I-beam", "g": "grab", "G": "grabbing", "r": "resize", "x": "other"}

# the component gallery's pages, in its list (src/gallery/mod.rs PAGES), and where the first one sits
GALLERY = ["Button", "Field、Select、Textarea、Label", "Checkbox、Radio、Switch、Segmented、Swatch、Slider", "label", "menu", "dialog", "Card、Item、Separator、ScrollArea", "toast", "panel", "Tools columns", "Table", "Record details", "cell Editor", "Editor Tools bar", "Sync", "Version history"]
LIST_X, LIST_Y, LIST_DY = 31, 66, 36

# (case, shot, x, y, what is there, the pointer it must show)
PROBES = [
    ("gallery", "g00-Button", 255, 211, "primary button", "h"),
    ("gallery", "g00-Button", 1099, 819, "disabled button", "."),
    ("gallery", "g00-Button", 1135, 26, "look segment", "h"),
    ("gallery", "g08-panel", 322, 284, "filter field select", "h"),
    ("gallery", "g08-panel", 627, 325, "filter value text field", "i"),
    ("gallery", "g08-panel", 482, 545, "field-config switch", "h"),
    ("gallery", "g08-panel", 621, 530, "colour swatch", "h"),
    ("table", "table", 436, 185, "text cell", "."),
    ("table", "table", 845, 149, "select cell", "."),
    ("table", "table", 1030, 149, "checkbox cell", "h"),
    ("table", "table-row", 1136, 149, "rating star", "h"),
    ("table", "table", 763, 257, "add record bar", "h"),
    ("table", "table", 582, 164, "column resize grip", "r"),
    ("table", "table", 766, 69, "toolbar Fields", "h"),
    ("table", "table", 109, 90, "sidebar row", "."),
    ("table", "table-row", 295, 149, "row drag grip", "g"),
    ("table", "table-row", 333, 149, "row expand", "h"),
    ("page", "page", 387, 553, "to-do checkbox", "h"),
    ("page", "page", 600, 327, "body text", "i"),
    ("page", "page", 1205, 24, "header + button", "h"),
    ("page", "page", 109, 90, "sidebar row", "."),
]

failures = []


def run(name, steps, lib, env_extra=None):
    out = work / name
    out.mkdir(parents=True, exist_ok=True)
    script = out / "s.txt"
    script.write_text(f"resize {W} {H}\nwait 300\nmove {W - 6} {H - 6}\nwait 1200\n" + steps + "\nquit\n")
    env = {"HOME": os.path.expanduser("~"), "MOONNOTES_HOME": str(lib), "FDL_SCRIPT": str(script), "FDL_SHOTS": str(out),
           "PATH": "/usr/bin:/bin", "FDL_NOBLINK": "1", **(env_extra or {})}
    log = out / "log"
    code = subprocess.run(binary, env=env, cwd=out, stdout=open(log, "w"), stderr=subprocess.STDOUT, timeout=300).returncode
    if code: sys.exit(f"{name}: moonnotes exited with {code}; see {log}")
    return out


def snap(name):
    """A screenshot and the pointer map of the screen as it is."""
    return f"wait 400\nshot {name}\npointers {name} {STEP}\n"


def overlay(out, name):
    im = Image.open(out / f"{name}.png").convert("RGB")
    head, *rows = (out / f"{name}.pointers").read_text().splitlines()
    step, w, h = float(head.split()[0]), int(head.split()[1]), int(head.split()[2])
    s = im.width / W
    tint = Image.new("RGB", im.size)
    mask = Image.new("L", im.size, 0)
    for r, line in enumerate(rows[:h]):
        for c, ch in enumerate(line[:w]):
            if ch in TINT:
                box = (round(c * step * s), round(r * step * s), round((c + 1) * step * s), round((r + 1) * step * s))
                tint.paste(TINT[ch], box)
                mask.paste(110, box)
    im.paste(tint, (0, 0), mask)
    im.save(out / f"{name}-pointers.png")
    return rows, step


def at(rows, step, x, y):
    r, c = int(y / step), int(x / step)
    return rows[r][c] if r < len(rows) and c < len(rows[r]) else "?"


def check(case, out):
    for (k, shot, x, y, what, want) in PROBES:
        if k != case: continue
        rows, step = overlay(out, shot) if not (out / f"{shot}-pointers.png").exists() else (None, None)
        if rows is None:
            head, *rows = (out / f"{shot}.pointers").read_text().splitlines()
            step = float(head.split()[0])
        got = at(rows, step, x, y)
        ok = got == want
        print(f"{'ok  ' if ok else 'FAIL'} {case}/{shot} {what} ({x},{y}): {NAME.get(got, got)}" + ("" if ok else f", want {NAME[want]}"))
        if not ok: failures.append(f"{case}/{shot} {what}")


def gallery():
    lib = work / "gallery-lib"
    lib.mkdir(exist_ok=True)
    steps = ""
    for i, page in enumerate(GALLERY):
        steps += f"click {LIST_X} {LIST_Y + i * LIST_DY}\nmove {W - 6} {H - 6}\n" + snap(f"g{i:02}-{page}")
    out = run("gallery", steps, lib, {"MOONNOTES_COMPONENTS": "1"})
    for i, page in enumerate(GALLERY): overlay(out, f"g{i:02}-{page}")
    check("gallery", out)
    return out


def page():
    lib = work / "page-lib" / "MoonNotes Notes"
    lib.parent.mkdir(exist_ok=True)
    subprocess.run(["cp", "-R", str(here / "lib_clean"), str(lib)], check=True)
    out = run("page", snap("page") + "hoverrow 全部 Block 样式审查\n" + snap("page-row"), lib)
    overlay(out, "page"); overlay(out, "page-row")
    check("page", out)
    return out


def table():
    lib = work / "table-lib"
    lib.mkdir(exist_ok=True)
    (lib / "preferences.json").write_text(json.dumps({"appearance": "light", "english": True, "seen_version": "9.9.9", "auto_update": False, "quick_hotkey": False}))
    q = lambda *a: subprocess.run([str(Path(binary).with_name("moonnotes")), *a], env=dict(os.environ, MOONNOTES_HOME=str(lib)), check=True, capture_output=True)
    q("new", "Books", "--kind", "table", "--fields", "Title,Author")
    q("table", "field", "add", "Books", "Status", "--type", "single_select", "--options", "To read,Reading,Read")
    q("table", "field", "add", "Books", "Read", "--type", "checkbox")
    q("table", "field", "add", "Books", "Rating", "--type", "rating")
    for row in (("三体", "刘慈欣", "读完", "true", "5"), ("球状闪电", "刘慈欣", "在读", "false", "4"), ("献给阿尔吉侬的花束", "丹尼尔·凯斯", "想读", "false", "")):
        q("table", "add", "Books", *[x for k, v in zip(("Title", "Author", "Status", "Read", "Rating"), row) if v for x in ("--set", f"{k}={v}")])
    out = run("table", "row Books\nwait 1500\n" + snap("table") + f"move 300 141\n" + snap("table-row"), lib)
    overlay(out, "table"); overlay(out, "table-row")
    check("table", out)
    return out


CASES = {"gallery": gallery, "page": page, "table": table}
for name in sys.argv[1:] or CASES:
    print(name, "maps:", CASES[name]())
print("maps in", work)
if failures: sys.exit("pointer checks failed: " + ", ".join(failures))
