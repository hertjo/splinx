import math

from splinx import draw as sx
from splinx.anim import space

# (a) The engine's own scene: three extruded blocks (their tops are the page plane; they run 60 pt into it) under a
# camera tilted 55° and turned 20°, a label 18 pt above each top facing the camera, and two labels 40 pt down at the
# middle block: A behind it (hidden, drawn under it), B in front (drawn over its side).
# (b) The rule in side view (y across, z up): the ray from a label's point towards the viewer, tilted 55° from the
# vertical, enters the block's box from A and never from B; the entry and exit are the slab test's own numbers.
INK, DIM, BLUE, ORANGE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#E7E9F4"
TILT = 55.0

with sx.doc("bg-place-layering", 700, 300):
    s = sx.session()
    sx.text("(a)", 20, 24, 13, INK)
    blocks = [sx.rect(55 + 90 * k, 115, 64, 64, fill=BLUE, stroke=None) for k in range(3)]
    for b in blocks:
        s.ex("effect.apply", effect="threeD.extrude", ids=[b.id], params={"depth": 30})
    tops = [s.ex("text.create", x=70 + 90 * k, y=151, text=n, size=11)["id"] for k, n in enumerate(["cache", "model", "tools"])]
    for t in tops:
        s.ex("paint.setFill", ids=[t], color="#FFFFFF")
    a = s.ex("text.create", x=182, y=106, text="A", size=13)["id"]
    b = s.ex("text.create", x=182, y=205, text="B", size=13)["id"]
    for t in (a, b):
        s.ex("paint.setFill", ids=[t], color=ORANGE)
    space.place(tops, z=6, face=True)
    space.place([a, b], z=-26, face=True)
    # (a scene in the convention from before stages: the blocks' tops are the page plane, as the side view shows)
    space.scene(blocks + tops + [a, b], tilt=TILT, turn=20, stage=False)

    sx.text("(b)", 380, 24, 13, INK)
    # side view: y to the right, z up; the block spans y 120..170, z -60..0
    Y = lambda y: 380 + (y - 80) * 2.1
    Z = lambda z: 210 - (z + 60) * 2.1
    lo, hi = (120.0, -40.0), (170.0, 0.0)
    d = (math.sin(math.radians(TILT)), math.cos(math.radians(TILT)))       # towards the viewer
    sx.line(Y(80), Z(-40), Y(220), Z(-40), stroke=DIM, width=0.8)
    sx.rect(Y(lo[0]), Z(hi[1]), Y(hi[0]) - Y(lo[0]), Z(lo[1]) - Z(hi[1]), fill=PALE, stroke=BLUE, width=1.4)
    sx.text("block", Y(145), Z(-20), 10, BLUE, anchor="center", valign="middle")
    for name, p in (("A", (100.0, -25.0)), ("B", (190.0, -25.0))):
        # the slab test: the ray is in the box for s in [t0, t1]
        t0, t1 = 1e-9, math.inf
        for k in range(2):
            a_, b_ = (lo[k] - p[k]) / d[k], (hi[k] - p[k]) / d[k]
            t0, t1 = max(t0, min(a_, b_)), min(t1, max(a_, b_))
        hidden = t0 <= t1
        end = 95.0 if name == "A" else 30.0
        q = (p[0] + end * d[0], p[1] + end * d[1])
        sx.line(Y(p[0]), Z(p[1]), Y(q[0]), Z(q[1]), stroke=DIM, width=1, dash=[3, 2])
        if hidden:
            e0, e1 = (p[0] + t0 * d[0], p[1] + t0 * d[1]), (p[0] + t1 * d[0], p[1] + t1 * d[1])
            sx.line(Y(e0[0]), Z(e0[1]), Y(e1[0]), Z(e1[1]), stroke=ORANGE, width=2.6)
        sx.circle(Y(p[0]), Z(p[1]), 4, fill=ORANGE, stroke=None)
        sx.text(name, Y(p[0]) - 8, Z(p[1]) + 4, 12, ORANGE, anchor="right")
        sx.text("hidden: drawn first" if hidden else "in front: drawn last", Y(p[0]), Z(-40) + 22, 10, DIM, anchor="center")
    ax, az = Y(86), Z(14)
    sx.arrow((ax, az), (ax + 26 * d[0], az - 26 * d[1]), col=INK, w=1, head=5)
    sx.text("towards the viewer", ax + 26 * d[0] + 6, az - 26 * d[1] + 4, 10, INK)
