"""The picture toolbar's file actions: a picture in the library shows Copy Image Path (the whole path in its
tooltip, a press copies it and says Copied) and Show in Finder as two icons, not the path written out; a web
picture only Copy Link. In a scratch library (web pictures not downloaded, nothing fetched): a click on
each picture, shots `local` and `remote`, their tooltips (`tip`, `remote-tip`: a long path or address cut in the middle to fit), Copy Image Path pressed (the simulated clipboard holds the path,
shot `copied`). Show in Finder is never pressed. Build with --release --features devtools, then run this
file. Needs Pillow. SHOTS_DIR keeps the screenshots, APPEARANCE=dark takes them dark, SHOT_PREFIX
names them (before / after a change).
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
work = Path(tempfile.mkdtemp(prefix="quiet-image-toolbar-"))
src = work / "source"
(src / "assets" / "guides").mkdir(parents=True)
(src / ".moonnotes").mkdir()
im = Image.new("RGB", (600, 300), (70, 130, 200)); ImageDraw.Draw(im).ellipse((200, 50, 400, 250), fill=(250, 200, 60)); im.save(src / "assets" / "guides" / "sample-photo.jpg")
(src / ".moonnotes" / "preferences.json").write_text(json.dumps({"theme": "craft", "appearance": os.environ.get("APPEARANCE", "light"), "language": "zh", "seen_version": "9.9.9",
                                                             "auto_update": False, "quick_hotkey": False, "remote_images": False, "spell_check": False}))
(src / "图片.xml").write_text('<title>图片</title>\n<p>上面一段文字。</p>\n<img path="assets/guides/sample-photo.jpg"/>\n<p>下面一段。</p>\n'
                            '<img src="https://example.com/photos/2026/summer-holiday/the-long-way-round-the-island/day-three/sea-at-dusk-from-the-lighthouse.jpg" width="600"/>\n<p></p>\n')
script = work / "run.txt"
script.write_text("""resize 1280 800
wait 2500
row Pictures
wait 3000
click 660 400
wait 800
move 1260 780
wait 300
shot local
move 1003 187
wait 1500
shot tip
click 1003 187
wait 600
shot copied
move 1260 780
wait 2500
scroll 700 500 400 200
wait 600
click 660 560
wait 800
move 1260 780
wait 300
shot remote
move 885 268
wait 1500
shot remote-tip
quit
""")
out = work / "out"
code = subprocess.run([sys.executable, str(here / "run.py"), str(script), str(src), str(out)]).returncode
if os.environ.get("SHOTS_DIR"):
    d = Path(os.environ["SHOTS_DIR"]); d.mkdir(parents=True, exist_ok=True)
    tag = os.environ.get("SHOT_PREFIX", "") + ("-dark" if os.environ.get("APPEARANCE") == "dark" else "-light")
    for p in out.glob("*.png"): shutil.copy(p, d / f"{p.stem}{tag}.png")
assert code == 0, f"the run failed; see {out / 'log'}"
print(f"image toolbar: shots in {out}")
