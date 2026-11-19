import numpy as np
from splinx import draw as sx
from splinx.anim import labels as L

# The cost of every place of one callout ("HR") in every planned moment of the drifting-boxes clip: light where
# the place is clear, dark where it comes close to something, black where it would overlap. The dots are the
# clearest place in each moment on its own (it hops); the line is the cheapest path through the whole trellis,
# with a cost for every change of place (it moves twice).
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
plan = L.plan_labels(sx.Anim("trellis", 300, 280, scene=seq, fps=24))
KEY, ROWS = "HR", 20
U = plan.unary[KEY][:, :ROWS]
T = U.shape[0]
planned = [s for s, _ in plan.tracks[KEY]]
greedy = [int(np.argmin(plan.unary[KEY][k])) for k in range(T)]

X0, Y0, CW, CH = 40, 38, 4.4, 9.0
INK, MUTED = "#1E1B18", "#7D746A"
with sx.doc("bg-callout-trellis", X0 + T * CW + 30, Y0 + ROWS * CH + 60):
    for k in range(T):
        for s in range(ROWS):
            c = U[k, s]
            if not np.isfinite(c):
                continue
            v = 1.0 if c >= L.HARD else min(1.0, c / 1.5)        # 0 clear … 1 overlapping
            g = int(round(246 - 200 * v)) if c < L.HARD else 40
            col = f"#{g:02X}{int(g * 0.96):02X}{int(g * 0.9):02X}"
            sx.rect(X0 + k * CW, Y0 + s * CH, CW + 0.2, CH + 0.2, fill=col, stroke=None)
    for k in range(T):
        if greedy[k] < ROWS:
            sx.circle(X0 + (k + 0.5) * CW, Y0 + (greedy[k] + 0.5) * CH, 1.5, fill="#2F7FD0", stroke=None)
    pts, last = [], None
    for k in range(T):
        if planned[k] is not None and planned[k] < ROWS:
            p = (X0 + (k + 0.5) * CW, Y0 + (planned[k] + 0.5) * CH)
            if last is not None and planned[last] != planned[k]:   # a change of place: one step, dashed
                sx.polyline(pts, stroke="#C8643F", width=2.6)
                sx.line(pts[-1][0], pts[-1][1], p[0], p[1], stroke="#C8643F", width=1.2, dash=[3, 2])
                pts = []
            pts.append(p)
            last = k
    if len(pts) > 1:
        sx.polyline(pts, stroke="#C8643F", width=2.6)
    sx.text("place", X0 - 6, Y0 - 9, 9.5, MUTED, anchor="right", valign="middle")
    # the shading's key
    kx = X0 + T * CW - 150
    for j in range(30):
        v = j / 29
        g = int(round(246 - 200 * v))
        sx.rect(kx + 4 * j, 12, 4.2, 9, fill=f"#{g:02X}{int(g * 0.96):02X}{int(g * 0.9):02X}", stroke=None)
    sx.text("clear", kx - 4, 16.5, 8.5, MUTED, anchor="right", valign="middle")
    sx.text("too close", kx + 124, 16.5, 8.5, MUTED, valign="middle")
    for s in (0, 5, 10, 15):
        sx.text(str(s), X0 - 6, Y0 + (s + 0.5) * CH, 8.5, MUTED, anchor="right", valign="middle")
    for sec in range(0, 9, 2):
        x = X0 + sec * plan.fps * CW
        sx.line(x, Y0 + ROWS * CH, x, Y0 + ROWS * CH + 4, stroke=MUTED, width=0.8)
        sx.text(f"{sec} s", x, Y0 + ROWS * CH + 14, 8.5, MUTED, anchor="center", valign="middle")
    ly = Y0 + ROWS * CH + 36
    sx.circle(X0 + 4, ly, 2.2, fill="#2F7FD0", stroke=None)
    sx.text(f"clearest place in each moment ({sum(a != b for a, b in zip(greedy, greedy[1:]))} changes)", X0 + 12, ly, 9.5, INK, valign="middle")
    sx.line(X0 + 260, ly, X0 + 280, ly, stroke="#C8643F", width=2.6)
    sx.text(f"planned path ({plan.changes[KEY]} changes)", X0 + 288, ly, 9.5, INK, valign="middle")
    sx.text("cost of each place over time", X0, 18, 10.5, INK, valign="middle", weight="semibold")
