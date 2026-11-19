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
with sx.doc("check-motion", 300, 30 + 16 * len(msgs[:4])):
    for i, m in enumerate(msgs[:4]):
        sx.text(m, 10, 20 + 16 * i, 8, "#7A2516")

# %% label_tracks
from splinx.anim.motion import label_tracks

frames = [[("A", 10, 50)], [("A", 13, 50)], [("A", 16, 50), ("A", 60, 20)]]
print(label_tracks(frames))                                 # {'A': [...], 'A #2': [None, None, (60, 20)]}

# %% object_issues
from splinx.anim.motion import object_issues

pts = [(10 + 3 * k, 50) for k in range(30)]
pts[12] = (pts[12][0] + 50, 80)                             # one frame somewhere else
print(object_issues([[("A", x, y)] for x, y in pts], fps=30))   # {12: ["hop: label 'A' jumps … and back …"]}
