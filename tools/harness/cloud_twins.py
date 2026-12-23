"""「MoonNotes Notes (2)」 becomes 「MoonNotes Notes」 when nothing would be lost (staging).

Build with --release --features devtools (and the `moonnotes` CLI beside it), then run with
MOONNOTES_CLOUD_TEST_SECRET set. A first computer (the CLI) puts its 「MoonNotes Notes」 in the cloud.
The second (the app, in a temporary folder) has a 「MoonNotes Notes」 of its own that never synced,
and the cloud's came down beside it as 「MoonNotes Notes (2)」 (cloned with the CLI, as an older
build did). Once the app has synced it:

  same    the folder here holds nothing the cloud's lacks: it is put away (MOONNOTES_REMOVED_DIR,
          instead of the Trash), the cloud's takes the name 「MoonNotes Notes」 on disk and in the
          sidebar, and it syncs on from there (an edit made afterwards reaches the cloud);
  differs one file only here: both stay, as they were, and the log says which is which.

Everything is in temporary folders with a temporary HOME. Pass case names to run only those.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import uuid
from hlib import scratch_dir

here = Path(__file__).resolve().parent
repo = here.parent.parent
secret = os.environ.get("MOONNOTES_CLOUD_TEST_SECRET")
if not secret: sys.exit("MOONNOTES_CLOUD_TEST_SECRET is needed (staging's test sign-in)")
API = os.environ.get("MOONNOTES_CLOUD_API", "https://moonnotes.invalid")
PREFS = json.dumps({"appearance": "light", "english": True, "language": "en", "seen_version": "9.9.9", "auto_update": False, "quick_hotkey": False})
app = os.environ.get("FDL_BIN") or str(repo / "target" / "release" / "moonnotes")
cli = str(Path(app).with_name("moonnotes"))
PNG = bytes([0x89, 80, 78, 71, 13, 10, 26, 10, 1, 2, 3])


def moonnotes(env, *args):
    r = subprocess.run([cli, *args], env=env, capture_output=True, text=True, timeout=180)
    assert r.returncode == 0, f"moonnotes {' '.join(args)}: {r.stdout}{r.stderr}"
    return r.stdout


def case(name):
    work = scratch_dir(f"quiet-cloud-twins-{name}-").resolve()
    email = f"twins-{uuid.uuid4().hex[:10]}@test.moonnotes.invalid"
    common = {"PATH": "/usr/bin:/bin", "MOONNOTES_CLOUD_API": API, "MOONNOTES_CLOUD_TEST_SECRET": secret, "MOONNOTES_CLOUD_TEST_EMAIL": email}
    if "TMPDIR" in os.environ: common["TMPDIR"] = os.environ["TMPDIR"]
    # The first computer's 「MoonNotes Notes」, in the cloud.
    first = work / "first" / "MoonNotes Notes"
    (first / ".assets").mkdir(parents=True)
    (first / "Weekly.md").write_text("# Weekly\n\n This week\n")
    (first / ".assets" / "p.png").write_bytes(PNG)
    (work / "first-folders.json").write_text(json.dumps({"v": 1, "folders": [{"key": "k-first", "path": str(first), "added": 1}]}))
    (work / "first-home").mkdir()
    a = dict(common, HOME=str(work / "first-home"), MOONNOTES_CLOUD_HOME=str(work / "first-cloud"), MOONNOTES_HOME=str(first), MOONNOTES_FOLDERS=str(work / "first-folders.json"))
    moonnotes(a, "sync", "login")
    library = json.loads(moonnotes(a, "sync", "on", str(first), "--json").strip().splitlines()[-1])["library"]
    # The second: its own 「MoonNotes Notes」 (the same page as the cloud's; one more file when they differ), never synced.
    docs = work / "docs"
    mine = docs / "MoonNotes Notes"
    (mine / ".moonnotes").mkdir(parents=True)
    (mine / ".moonnotes" / "preferences.json").write_text(PREFS)
    (mine / "Weekly.md").write_text("# Weekly\n\n This week\n")
    if name == "differs": (mine / "只在这里.md").write_text("# 只在这里\n")
    folders = work / "folders.json"
    folders.write_text(json.dumps({"v": 1, "folders": [{"key": "k-mine", "path": str(mine), "added": 1}]}))
    (work / "home").mkdir()
    b = dict(common, HOME=str(work / "home"), MOONNOTES_CLOUD_HOME=str(work / "cloud"), MOONNOTES_HOME=str(mine), MOONNOTES_FOLDERS=str(folders))
    moonnotes(b, "sync", "login")
    twin = docs / "MoonNotes Notes (2)"
    moonnotes(b, "sync", "clone", library, str(twin))
    ((twin / ".moonnotes").mkdir(exist_ok=True), (twin / ".moonnotes" / "preferences.json").write_text(PREFS))
    script = "resize 1300 850\nwait 300\nmove 700 500\nwait 16000\nshot after\n"
    if name == "same":
        # Synced on from its new place: a file put in by another program reaches the cloud.
        script += "wait 500\n"
    (work / "s.txt").write_text(script + "quit\n")
    env = dict(b, FDL_SCRIPT=str(work / "s.txt"), FDL_SHOTS=str(work), FDL_NOBLINK="1", MOONNOTES_REMOVED_DIR=str(work / "removed"))
    code = subprocess.run(app, env=env, cwd=work, stdout=open(work / "log", "w"), stderr=subprocess.STDOUT, timeout=240).returncode
    log = (work / "log").read_text(errors="replace")
    assert code == 0, f"exit {code}: {log[-1500:]}"
    tops = sorted(p.name for p in docs.iterdir())
    links = json.loads(next((work / "cloud").rglob("config.json")).read_text())["folders"]
    if name == "same":
        assert tops == ["MoonNotes Notes"], tops
        assert "holds nothing" in log, [l for l in log.splitlines() if "cloud" in l][-10:]
        removed = list((work / "removed").iterdir())
        assert len(removed) == 1 and (removed[0] / "Weekly.md").read_text() == "# Weekly\n\n This week\n", removed
        # The cloud's folder, under the name: its picture, its link pointing here.
        assert (mine / ".assets" / "p.png").read_bytes() == PNG
        assert [(l["path"], l.get("paused", False)) for l in links if l["library"] == library] == [(str(mine), False)], links
        assert any(f["path"] == str(mine) for f in json.loads(folders.read_text())["folders"]), folders.read_text()
        # It syncs on from there: the CLI (same home) syncs it, and the first computer gets a new file.
        (mine / "之后.md").write_text("# 之后\n")
        moonnotes(b, "sync", "now")
        moonnotes(a, "sync", "now")
        assert (first / "之后.md").read_text() == "# 之后\n"
    else:
        assert tops == ["MoonNotes Notes", "MoonNotes Notes (2)"], tops
        assert "both kept: 1 differ (只在这里.md)" in log, [l for l in log.splitlines() if "cloud" in l][-10:]
        assert (mine / "只在这里.md").exists() and not (work / "removed").exists()
    print(f"ok {name}: {work}")


for c in sys.argv[1:] or ["same", "differs"]: case(c)
