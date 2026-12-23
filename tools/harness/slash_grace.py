"""The "+" panel's Table grid stays while a slower hand crosses Columns and callouts on its way to it (group report, 2026-12-01).

An empty line's "+" opens the insert panel; hovering Table opens its 9×9 size grid on the right, centred
on the row, so the way to its lower cells runs down across Columns (whose own picker would take over) and
callouts. Crossing them in four moves (about half a second, longer than Radix's 300 ms) must keep the
grid: the grace's clock starts again while the pointer moves on towards it. Stopping on Columns still
hands over once the grace runs out, and going straight down does at once.

Build with --release --features devtools, then run this file. Needs Pillow. FDL_BIN selects another
build. Only a scratch library is used.
"""
from pathlib import Path
import subprocess
import sys

from PIL import Image
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("quiet-slash-grace-")
source = work / "source"
(source / "Inbox").mkdir(parents=True)
# A page, not Markdown: Columns and callouts are only offered where they can be written.
(source / "Inbox" / "Start.xml").write_text("<title>Start</title>\n<p>first line</p>\n<p>second line</p>\n<p>third line</p>\n")
# Window points at 1000 wide: the empty line's "+" at 326,335; in the panel Table is the row at y 570–602,
# Columns 602–634 and callouts below (x 344–608); Table's grid hangs right of x 612 and its last column's cells
# sit at x 876, where Columns's narrower picker never reaches.
OPEN = """resize 1000 760
wait 1500
row Start
wait 600
click 400 301
key end
key enter
wait 300
move 326 335
wait 200
click 326 335
wait 500
move 450 586
wait 100
move 470 586
wait 500
"""
runs = {
    "slow": "move 530 596\nmove 560 608\nmove 580 622\nmove 596 638\nmove 640 660\nwait 600\nshot slow\n",
    "stopped": "move 520 612\nmove 540 618\nwait 700\nshot stopped\n",
    "down": "move 470 610\nmove 470 618\nwait 400\nshot down\n",
}
for name, steps in runs.items():
    script = work / f"{name}.txt"
    script.write_text(OPEN + steps)
    run_dir = work / name
    assert subprocess.run([sys.executable, str(here / "run.py"), str(script), str(source), str(run_dir)]).returncode == 0, f"the run failed; see {run_dir / 'log'}"


def grid(name):
    """Whether Table's grid is open: a cell of its last column (876, 691) is drawn."""
    r, g, b = Image.open(work / name / f"{name}.png").convert("RGB").getpixel((876 * 2, 691 * 2))
    return max(r, g, b) < 250


assert grid("slow"), f"the grid closed while the pointer crossed Columns on its way: {work}/slow/slow.png"
assert not grid("stopped"), f"stopping on Columns should hand over to its picker: {work}/stopped/stopped.png"
assert not grid("down"), f"straight down to Columns should close the grid: {work}/down/down.png"
print(f"slash grace: the grid stays on a slow way across, hands over after a stop and going down ({work})")
