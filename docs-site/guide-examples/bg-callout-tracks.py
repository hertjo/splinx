import os
import numpy as np
from splinx import draw as sx
from splinx import check as _check
from splinx.anim import labels as L
from splinx.anim import motion as M

# The callout of the drifting-boxes clip that hops most, followed frame by frame, as the motion check sees it: the direction of
# the label from the point it names (above, right, below), over eight seconds. Chosen in every frame
# (blue), it jumps and jumps back again and again; each hop the check reports is marked. Planned (orange), it
# changes place a few times and stays.
NAMES = ["Agent", "Vector DB", "Cache", "HR", "Small model"]
rng = np.random.default_rng(2)
START = [(rng.uniform(60, 240), rng.uniform(80, 230)) for _ in NAMES]


def pos(i, u):
    x0, y0 = START[i]
    a = 2 * np.pi * u
    return x0 + 55 * np.sin(a + i), y0 + 40 * np.sin(1.3 * a + 2 * i)


def run(planned, who):
    t = sx.Value(0.0)

    def scene():
        for i in range(len(NAMES)):
            x, y = pos(i, t())
            sx.rect(x - 26, y - 15, 52, 30, radius=7, fill="#888888", stroke=None)
        for i, name in enumerate(NAMES):
            x, y = pos(i, t())
            sx.callout(name, x, y - 15, size=10, dist=16, planned=planned)

    seq = sx.sequence(reset=True)
    seq.add(scene)
    seq.play(t.to(1), duration=8.0, ease="linear")
    a = sx.Anim("tracks", 300, 280, scene=seq, fps=30)
    a.plan_labels()
    saved = sx._S
    sx._S = L._DrySession()
    n = a.n_frames(30)
    rec, off = [], []
    try:
        for k in range(1, n + 1):
            _check.begin(a.W, a.H)
            a.draw_frame(a.t(k, n))
            texts = M.texts_of(_check.items())
            rec.append(texts)
            hx, hy = pos(NAMES.index(who), (k - 1) / (n - 1))
            p = next(((x, y) for txt, x, y in texts if txt == who), None)
            # its direction round the anchor (degrees, 0 to the right, -90 above)
            off.append(None if p is None else float(np.degrees(np.arctan2(p[1] - (hy - 15), p[0] - hx))))
    finally:
        sx._S = saved
    hops = [k for k, ms in M.object_issues(rec, 30).items() if any(f"'{who}'" in m for m in ms)]
    return off, hops


# the label that hops most when chosen in every frame
WHO = max(NAMES, key=lambda nm: len(run(False, nm)[1]))
greedy, g_hops = run(False, WHO)
planned, p_hops = run(True, WHO)
n = len(greedy)
X0, Y0, WD, HT = 70, 40, 470, 110
INK, MUTED, BLUE, ORANGE = "#1E1B18", "#7D746A", "#2F7FD0", "#C8643F"
lo, hi = -180, 180
with sx.doc("bg-callout-tracks", X0 + WD + 30, 2 * (HT + 44) + 80):
    for row, (name, tr, hops, col) in enumerate((("chosen in every frame", greedy, g_hops, BLUE),
                                                ("planned", planned, p_hops, ORANGE))):
        y0 = Y0 + row * (HT + 44)
        sx.text(f"“{WHO}”, {name}: {len(hops)} hop(s) found", X0, y0 - 14, 10, INK, valign="middle", weight="semibold")
        sx.rect(X0, y0, WD, HT, fill="#FBF8F3", stroke="#E4DACB", width=0.8)
        seg = []
        for k, v in enumerate(tr):
            if v is None:
                if len(seg) > 1:
                    sx.polyline(seg, stroke=col, width=1.6)
                seg = []
                continue
            p = (X0 + WD * k / (n - 1), y0 + HT * (v + 180) / 360)
            if seg and abs(p[1] - seg[-1][1]) > 6:
                sx.polyline(seg, stroke=col, width=1.6) if len(seg) > 1 else None
                sx.line(seg[-1][0], seg[-1][1], p[0], p[1], stroke=col, width=0.6, opacity=50)
                seg = []
            seg.append(p)
        if len(seg) > 1:
            sx.polyline(seg, stroke=col, width=1.6)
        for k in hops:
            x = X0 + WD * k / (n - 1)
            sx.poly([(x, y0 + HT + 3), (x - 4, y0 + HT + 10), (x + 4, y0 + HT + 10)], closed=True, fill="#C0412B", stroke=None)
        for ang, name in ((-180, "left"), (-90, "above"), (0, "right"), (90, "below"), (180, "left")):
            yy = y0 + HT * (ang + 180) / 360
            sx.text(name, X0 - 8, yy, 8.5, MUTED, anchor="right", valign="middle")
            sx.line(X0, yy, X0 + WD, yy, stroke="#E4DACB", width=0.6, dash=[3, 3])
    yb = Y0 + 2 * (HT + 44) - 20
    for sec in range(0, 9, 2):
        x = X0 + WD * sec / 8
        sx.text(f"{sec} s", x, yb, 8.5, MUTED, anchor="center", valign="middle")
    yk = yb + 20
    sx.poly([(X0, yk - 3), (X0 - 4, yk + 4), (X0 + 4, yk + 4)], closed=True, fill="#C0412B", stroke=None)
    sx.text("a hop the motion check reports", X0 + 10, yk, 9, INK, valign="middle")
