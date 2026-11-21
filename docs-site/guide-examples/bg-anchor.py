from splinx import draw as sx
from splinx.anim import keys, rig

# One bar keyed from a quarter to full height (scaleY 0.25 → 1 over a second), posed by the engine (anim.boundsAt)
# at five times, once anchored at its centre and once at its bottom.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F"
TIMES = [0.0, 0.25, 0.5, 0.75, 1.0]

with sx.doc("bg-anchor", 760, 330):
    s = sx.session()
    runs = []
    for k, at in enumerate(("center", "bottom")):
        bar = sx.rect(-500, 40, 40, 200, fill=None, stroke=None)       # off the page: only its poses are drawn
        rig.anchor(bar, at=at)
        keys.key(bar, "scaleY", 0, 0.25, ease="linear")
        keys.key(bar, "scaleY", 1, 1.0)
        runs.append((at, [rig.bounds_at(bar, t) for t in TIMES]))
    for k, (at, poses) in enumerate(runs):
        x0 = 40 + 370 * k
        sx.text("ab"[k], x0 - 20, 26, 14, INK, weight="bold")
        base = 40 + 200                                                 # the bar's base at rest
        sx.line(x0, base, x0 + 330, base, stroke=FAINT, width=0.8)
        for i, (t, b) in enumerate(zip(TIMES, poses)):
            x = x0 + 20 + 62 * i
            op = 35 + 65 * i / (len(TIMES) - 1)
            sx.rect(x, b["y"], 40, b["height"], fill=BLUE, stroke=None, opacity=op)
            sx.text(f"{t:.2f} s", x + 20, base + 18, 9, DIM, anchor="center")
            ay = 140 if at == "center" else base
            sx.line(x + 14, ay, x + 26, ay, stroke=ORANGE, width=1.2)
            sx.line(x + 20, ay - 6, x + 20, ay + 6, stroke=ORANGE, width=1.2)
        sx.text(f"anchored at its {'centre' if at == 'center' else at}", x0 + 165, base + 44, 11, INK, anchor="center")
