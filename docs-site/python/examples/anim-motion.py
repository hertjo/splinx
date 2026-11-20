# Examples for splinx.anim.motion. Each cell starts with "# %% <name>" and runs on its own; the figure or video it
# writes is shown.

# %% check_motion
from splinx import draw as sx

t = sx.Value(0.0)
sx.add(lambda: sx.rect(40 + 120 * t(), 60, 40, 24, fill="#56789F", stroke=None))
# a label placed by hand with a rule that rattles: above, then below, then above again
sx.add(lambda: sx.text("rattling", 60 + 120 * t(), 50 if int(t() * 24) % 5 else 100, 9, "#1E1B18", anchor="center"))
sx.play(t.to(1), duration=2.0, ease="linear")
a = sx.Anim("check-motion", 240, 140, fps=12)
msgs = sx.check_motion(a)                                   # no render: every frame drawn once without the engine
print(msgs)

# what it does: the label's height in each frame (y = 50 or 100) and the frames the check reports (circled)
import re

import numpy as np

DIM, BLUE, RED = "#6B6F86", "#4757D6", "#C8323F"
n = int(a.duration * a.fps) + 1
ys = [50 if int(k / (n - 1) * 24) % 5 else 100 for k in range(n)]
flagged = [int(v) for m in msgs for v in re.findall(r"\d+", m.split("[frames")[-1])] if msgs else []
with sx.doc("check-motion", 420, 200):
    P = sx.Plot(60, 30, 330, 110, (0, n - 1), (110, 40))
    P.frame(xt=[(k, f"${k}$") for k in range(0, n, 4)], yt=[(50, "$50$"), (100, "$100$")],
            xl="frame", yl="label $y$ (pt)", size=9)
    P.line(np.arange(n), ys, "#C9CCDA", 0.8)
    for k, y in enumerate(ys):
        sx.circle(float(P.X(k)), float(P.Y(y)), 2.4, fill=BLUE, stroke=None)
    for k in flagged:                                       # the report counts frames from 1
        if 0 < k <= n:
            sx.circle(float(P.X(k - 1)), float(P.Y(ys[k - 1])), 5, fill=None, stroke=RED, width=1.4)
    sx.text("reported: " + (msgs[0].split(" [")[0] if msgs else "nothing"), 225, 188, 9, RED, anchor="center")

# %% label_tracks
from splinx.anim.motion import label_tracks

frames = [[("A", 10, 50)], [("A", 13, 50)], [("A", 16, 50), ("A", 60, 20)]]
print(label_tracks(frames))                                 # {'A': [...], 'A #2': [None, None, (60, 20)]}

# %% object_issues
from splinx.anim.motion import object_issues

pts = [(10 + 3 * k, 50) for k in range(30)]
pts[12] = (pts[12][0] + 50, 80)                             # one frame somewhere else
print(object_issues([[("A", x, y)] for x, y in pts], fps=30))   # {12: ["hop: label 'A' jumps … and back …"]}
