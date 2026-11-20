import numpy as np
from splinx import draw as sx
from splinx.anim import labels as L

# The cost of the "HR" callout's first place over the moment it has to leave it (drifting-boxes clip). Thin line:
# the cost in each moment. Filled: the cost the plan uses, the worst over a short window round each moment, which
# rises a little before the place is crowded. Bars: the label's opacity at that place; it fades out before the
# box arrives, not after, so the fade never overlaps anything.
NAMES = ["Agent", "Vector DB", "Cache", "HR", "Small model"]
rng = np.random.default_rng(2)
START = [(rng.uniform(60, 240), rng.uniform(80, 230)) for _ in NAMES]
t = sx.Value(0.0)


def pos(i, u):
    x0, y0 = START[i]
    a = 2 * np.pi * u
    return x0 + 55 * np.sin(a + i), y0 + 40 * np.sin(1.3 * a + 2 * i)


def scene():
    for i in range(len(NAMES)):
        x, y = pos(i, t())
        sx.rect(x - 26, y - 15, 52, 30, radius=7, fill="#888888", stroke=None)
    for i, name in enumerate(NAMES):
        x, y = pos(i, t())
        sx.callout(name, x, y - 15, size=10, dist=16)


seq = sx.sequence(reset=True)
seq.add(scene)
seq.play(t.to(1), duration=8.0, ease="linear")
plan = L.plan_labels(sx.Anim("window", 300, 280, scene=seq, fps=24))
KEY = "HR"
track = plan.tracks[KEY]
slot = track[0][0]
leave = next(k for k, (s, _) in enumerate(track) if s != slot)       # the first moment elsewhere
k0, k1 = max(0, leave - 18), min(len(track), leave + 8)
raw = plan.unary[KEY][k0:k1, slot]
half = max(1, int(round(0.15 * plan.fps)))
full = plan.unary[KEY][:, slot]
win = np.array([full[max(0, k - half):k + half + 1].max() for k in range(k0, k1)])
CAP = 3.0
X0, Y0, WD, HT = 60, 30, 440, 150
fx = lambda k: X0 + WD * (k - k0) / (k1 - k0 - 1)                    # noqa: E731
fy = lambda c: Y0 + HT - HT * min(c, CAP) / CAP                      # noqa: E731
INK, MUTED, ORANGE = "#1E1B18", "#7D746A", "#C8643F"
with sx.doc("bg-callout-window", X0 + WD + 30, Y0 + HT + 112):
    sx.rect(X0, Y0, WD, HT * (1 - 1.0 / CAP) * 0.33, fill="#F6DCD4", stroke=None, opacity=60)
    sx.text("overlapping", X0 + 6, Y0 + 9, 9, "#7A2516", valign="middle")
    sx.line(X0, Y0 + HT, X0 + WD, Y0 + HT, stroke=MUTED, width=0.8)
    sx.line(X0, Y0, X0, Y0 + HT, stroke=MUTED, width=0.8)
    pts = [(fx(k), fy(c)) for k, c in zip(range(k0, k1), win)]
    sx.poly(pts + [(fx(k1 - 1), Y0 + HT), (fx(k0), Y0 + HT)], closed=True, fill=ORANGE, stroke=None, opacity=22)
    sx.polyline(pts, stroke=ORANGE, width=2)
    sx.polyline([(fx(k), fy(c)) for k, c in zip(range(k0, k1), raw)], stroke=INK, width=1)
    for k in range(k0, k1):           # the opacity at this place
        s, o = track[k]
        if s == slot and o > 0:
            hb = 26 * o
            sx.rect(fx(k) - 2.2, Y0 + HT + 54 - hb, 4.4, hb, fill="#6C9877", stroke=None)
    sx.text("opacity of the label at this place", X0, Y0 + HT + 68, 9.5, MUTED, valign="middle")
    sx.text("cost", X0 - 8, Y0 + 4, 9.5, MUTED, anchor="right", valign="middle")
    for sec in np.arange(np.ceil(k0 / plan.fps * 2) / 2, k1 / plan.fps, 0.5):
        x = fx(sec * plan.fps)
        sx.line(x, Y0 + HT, x, Y0 + HT + 4, stroke=MUTED, width=0.8)
        sx.text(f"{sec:.1f} s", x, Y0 + HT + 13, 8.5, MUTED, anchor="center", valign="middle")
    ly = Y0 + HT + 94
    sx.line(X0, ly, X0 + 20, ly, stroke=INK, width=1)
    sx.text("cost in each moment", X0 + 26, ly, 9.5, INK, valign="middle")
    sx.line(X0 + 180, ly, X0 + 200, ly, stroke=ORANGE, width=2)
    sx.text("worst over ±0.15 s (what the plan uses)", X0 + 206, ly, 9.5, INK, valign="middle")
