"""Names sorted as the Finder lists them, folders first (X 用户反馈 2026-12-12: 「按名称排序有点
问题，文件夹和文件之间的排序顺序也没有分开」).

A library updated from 0.2.9, whose settings.json still says `home_folders_first: false` (every
save wrote it then), sorted by Title, interface in Simplified Chinese. The folder page (list) and the sidebar
show the folders first, then the documents, Chinese by pinyin and before Latin letters, numbers by
value:

  asc    阿里巴巴 项目 中国 Zeta | 啊 北京 笔记 周报 2 周报 10 apple
  desc   Zeta 中国 项目 阿里巴巴 | apple 周报 10 周报 2 笔记 北京 啊

Build with --release --features devtools, then run this file (cases: asc desc; default both).
Screenshots land in the artifacts folder it prints. Everything happens in a temporary library.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("quiet-sort-names-")
PREFS = json.dumps({"appearance": "light", "english": True, "language": "zh", "seen_version": "9.9.9", "auto_update": False, "quick_hotkey": False})
PLACE = os.environ.get("PLACE", "place 1935 -300")


def library(root, direction):
    (root / ".moonnotes").mkdir(parents=True)
    (root / ".moonnotes" / "preferences.json").write_text(PREFS)
    (root / ".moonnotes" / "settings.json").write_text(json.dumps({"home_sort": "title", "home_sort_dir": direction, "home_folders_first": False, "home_list": True}))
    for f in ["项目", "阿里巴巴", "中国", "Zeta"]:
        (root / f).mkdir()
        (root / f / "description.md").write_text("description\n")
    for d in ["北京", "笔记", "apple", "周报 10", "周报 2", "啊"]:
        (root / f"{d}.md").write_text(f"# {d}\n")
    return root


def run(name):
    out = work / name
    (work / f"{name}.txt").write_text(f"{PLACE}\nresize 1100 760\nwait 2500\nrow lib\nwait 1500\nshot page\n")
    r = subprocess.run([sys.executable, str(here / "run.py"), str(work / f"{name}.txt"), str(library(work / f"src-{name}", name)), str(out)],
                       env=dict(os.environ, FDL_NOBLINK="1"), timeout=180)
    log = (out / "log").read_text(errors="replace") if (out / "log").exists() else ""
    assert r.returncode == 0, log[-800:]
    print(f"{name}: {out / 'page.png'}")


for case in sys.argv[1:] or ["asc", "desc"]:
    run(case)
print("ok", work)
