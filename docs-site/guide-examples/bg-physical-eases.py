from splinx import draw as sx
from splinx.anim import keys

# The four physical eases on one key from 0 to 1, evaluated by the engine (anim.valueAt) at 201 times.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F"
PANELS = [("Back", ["back"]), ("Elastic", ["elastic"]), ("Bounce", ["bounce"]), ("Spring", ["spring", "spring(100, 20)"])]
N = 200

with sx.doc("bg-physical-eases", 760, 250):
    curves = {}
    for _, eases in PANELS:
        for e in eases:
            d = sx.circle(-50, -50, 1, fill=None, stroke=None)
            keys.key(d, "x", 0, 0, ease=e)
            keys.key(d, "x", 1, 1)
            curves[e] = [keys.value_at(d, "x", k / N) for k in range(N + 1)]
    W, H, GAP, X0, Y0 = 160, 150, 26, 30, 40
    for i, (title, eases) in enumerate(PANELS):
        x0 = X0 + i * (W + GAP)
        lo, hi = -0.1, 1.45
        X = lambda u: x0 + W * u
        Y = lambda v: Y0 + H * (hi - v) / (hi - lo)
        sx.rect(x0, Y0, W, H, fill=None, stroke=FAINT, width=0.7)
        sx.line(x0, Y(1), x0 + W, Y(1), stroke=DIM, width=0.8, dash=[3, 2])
        sx.line(x0, Y(0), x0 + W, Y(0), stroke=FAINT, width=0.7)
        for e, col in zip(eases, (BLUE, ORANGE)):
            sx.polyline([(X(k / N), Y(v)) for k, v in enumerate(curves[e])], stroke=col, width=1.6)
        peak = max(max(curves[e]) for e in eases[:1])
        note = f"peak {peak:.3f}" if peak > 1 + 1e-6 else "never past 1"
        sx.text(title, x0 + W / 2, Y0 - 12, 12, INK, anchor="center")
        sx.text(note, x0 + W / 2, Y0 + H + 18, 9, DIM, anchor="center")
        if len(eases) > 1:
            sx.text("damping 10", x0 + W - 6, Y(0.62), 9, BLUE, anchor="right")
            sx.text("damping 20", x0 + W - 6, Y(0.47), 9, ORANGE, anchor="right")
    sx.text("share of the change against share of the time, each panel 0 to 1 across", X0, 236, 9, DIM)
