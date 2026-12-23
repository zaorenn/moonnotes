"""Pictures & files (#586): a top-level folder's ⋯ › Pictures & files lists its pictures and attachments.

In a scratch library whose .assets holds two pictures a document uses, one nothing uses and an attachment:
the dialog opens from the folder's row menu with All 4, shows each card's picture or kind and
“used in“…》」 (shot `assets`); Unused lists the one nothing uses, with Move out 1 Unused 's File (shot
`unused`). Build with --release --features devtools, then run this file. Needs Pillow. SHOTS_DIR keeps
the screenshots.
"""
from pathlib import Path
import json
import os
import shutil
import subprocess
import sys
import tempfile

from PIL import Image, ImageDraw

here = Path(__file__).resolve().parent
work = Path(tempfile.mkdtemp(prefix="quiet-assets-page-"))
src = work / "source"
assets = src / ".assets"
(assets / "files" / "f1a2b3c4").mkdir(parents=True)
(src / ".moonnotes").mkdir()
for name, colour in [("sky.png", (70, 130, 200)), ("leaf.png", (60, 170, 110)), ("orphan.png", (220, 90, 80))]:
    im = Image.new("RGB", (480, 320), colour); ImageDraw.Draw(im).ellipse((160, 80, 320, 240), fill=(250, 220, 90)); im.save(assets / name)
(assets / "files" / "f1a2b3c4" / "plan.pdf").write_bytes(b"%PDF-1.4\n%%EOF\n")
(src / ".moonnotes" / "preferences.json").write_text(json.dumps({"theme": "craft", "appearance": "light", "english": True, "seen_version": "9.9.9",
                                                             "auto_update": False, "quick_hotkey": False}))
(src / "旅行.xml").write_text('<title>旅行</title>\n<img path=".assets/sky.png" align="left"/>\n<img path=".assets/leaf.png" align="left"/>\n'
                            '<figure view-type="Card"><source path=".assets/files/f1a2b3c4/plan.pdf" name="plan.pdf"/></figure>\n<p></p>\n')

script = work / "run.txt"
script.write_text(f"""resize 1280 800
wait 2500
rrow lib
wait 600
row Pictures & files
wait 2500
move 1260 780
shot assets
click 612 132
wait 800
move 1260 780
shot unused
quit
""")
out = work / "out"
code = subprocess.run([sys.executable, str(here / "run.py"), str(script), str(src), str(out)]).returncode
if os.environ.get("SHOTS_DIR"):
    for p in out.glob("*.png"):
        shutil.copy(p, Path(os.environ["SHOTS_DIR"]) / p.name)
assert code == 0, f"the run failed; see {out / 'log'}"
for shot in ("assets", "unused"):
    assert (out / f"{shot}.png").exists(), f"no {shot} shot ({out})"
print(f"assets page: the folder's pictures and attachments, and what nothing uses ({work})")
