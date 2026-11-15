# Examples for splinx.chem.foldtime. Trp-cage (1L2Y) is the structure shipped with the source tree's tests
# (clients/python/tests/data); chem.protein("1L2Y") fetches the same entry.

# %% fold_transition
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG = "#08072A"
ts = chem.fold_transition(f)                     # start, peak, end (frames); plateau, final (Q levels)

with sx.doc("chem-fold-transition", 420, 220):
    x = lambda k: 40 + 340 * k / (len(f) - 1)  # noqa: E731
    y = lambda q: 180 - 140 * q  # noqa: E731
    sx.rect(x(ts.start), 30, x(ts.end) - x(ts.start), 150, fill="#E7ECFB", stroke=None)
    sx.polyline(np.c_[x(np.arange(len(f))), y(f.q)], stroke="#3B5BDB", width=1.6)
    for k, name, anchor, row in [(ts.start, "start", "right", 0), (ts.peak, "peak", "center", 12),
                                 (ts.end, "end", "left", 0)]:
        sx.line(x(k), 30, x(k), 180 + row, stroke="#6C6A8E", width=0.7, dash=[3, 3])
        sx.text(name, x(k) + {"right": -3, "center": 0, "left": 3}[anchor], 192 + row, 9, "#16143C", anchor)
    sx.line(40, y(ts.plateau), 380, y(ts.plateau), stroke="#E8590C", width=0.7, dash=[2, 3])
    sx.text(f"plateau Q = {ts.plateau:.2f}", 44, y(ts.plateau) - 5, 9, "#E8590C")
    sx.text("Q over the frames and the folding transition", 40, 20, 11, "#16143C")

# %% Transition
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG = "#08072A"
auto = chem.fold_transition(f)
# a Transition by hand: slow the clock over frames 20–35 instead of the transition it finds
by_hand = chem.Transition(start=20, peak=28, end=35, plateau=0.4, final=1.0, plateau_start=5)
clocks = [("found", chem.FoldClock(f, 6.0, transition=auto)), ("by hand", chem.FoldClock(f, 6.0, transition=by_hand))]

with sx.doc("chem-transition", 420, 220):
    sx.text("Playback speed with the transition found and given by hand", 30, 20, 11, "#16143C")
    t = np.linspace(0, 6, 200)
    for (label, c), col in zip(clocks, ["#3B5BDB", "#E8590C"]):
        v = np.log([c.speed(s) for s in t])
        sx.polyline(np.c_[40 + 340 * t / 6, 120 - 25 * v], stroke=col, width=1.6)
        j = int(np.argmin(v))
        dy = -6 if label == "found" else 14  # found: above its curve, by hand: below its curve
        sx.text(f"{label}: slowest {np.exp(v[j]):.2f}×", 40 + 340 * t[j] / 6, 120 - 25 * v[j] + dy, 9, col, "center")
    sx.line(40, 120, 380, 120, stroke="#6C6A8E", width=0.5)
    sx.text("1×", 34, 123, 8, "#6C6A8E", "right")
    sx.text("speed (log) ↑", 40, 60, 9, "#6C6A8E")
    sx.text("time (s) →", 380, 205, 9, "#6C6A8E", "right")

# %% FoldClock
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG = "#08072A"
clock = chem.FoldClock(f, duration=6.0, fast=8.0, slow=0.25)   # 6 s: fast on the plateau, slow at the transition
ts = clock.transition

with sx.doc("chem-fold-clock", 420, 240):
    sx.text("Which frame plays when: clock.frame(t)", 40, 20, 11, "#16143C")
    t = np.linspace(0, 6, 300)
    k = np.array([clock.frame(s) for s in t])
    X, Y = 40 + 340 * t / 6, 200 - 160 * k / (len(f) - 1)
    sx.line(40, 200, 380, 40, stroke="#C9C6FF", width=0.8, dash=[3, 3])       # an even pace, for comparison
    sx.polyline(np.c_[X, Y], stroke="#3B5BDB", width=1.8)
    for s in [1.0, clock.at(ts.peak), 5.5]:
        sx.dot(40 + 340 * s / 6, 200 - 160 * clock.frame(s) / (len(f) - 1), 3, "#E8590C")
        sx.text(clock.label(s), 36 + 340 * s / 6, 194 - 160 * clock.frame(s) / (len(f) - 1), 9, "#E8590C", "right")
    sx.text("time (s) →", 380, 222, 9, "#6C6A8E", "right")
    sx.text("frame ↑", 36, 40, 9, "#6C6A8E", "right")
