import numpy as np
from splinx import draw as sx
from splinx.client import Session

# A triangle (3 anchors) blended into a square (4 anchors) with two steps, made and expanded by the engine. The
# triangle gets a fourth anchor by splitting its longest side (hollow dot). On the left the square's start anchor
# is the rotation with the least squared distance; on the right the start is forced two anchors further on, and
# the steps twist. The grey trails join each anchor of A to the anchor of B it moves to; they are recovered
# from the expanded steps, which lie on them at t = 1/3 and 2/3.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
TRI = [(0, -34), (34, 26), (-34, 26)]
SQ = [(-28, -28), (28, -28), (28, 28), (-28, 28)]


def d_of(P, c):
    return "M" + " L".join(f"{x + c[0]},{y + c[1]}" for x, y in P) + " Z"


def anchors(node):
    return np.array([a["p"] for a in node["kind"]["path"]["subpaths"][0]["anchors"]], float)


def run(starts):
    s = Session()
    s.sources = False
    r = s.ex("file.new", width=640, height=260)
    try:
        a = s.ex("path.create", d=d_of(TRI, (60, 90)), closed=True)["id"]
        b = s.ex("path.create", d=d_of(SQ, (260, 90)), closed=True)["id"]
        s.ex("select.set", ids=[a, b])
        kw = {"starts": starts} if starts else {}
        bl = s.ex("object.blend.make", steps=2, orientation="page", **kw)["id"]
        s.ex("select.set", ids=[bl])
        g = s.ex("object.blend.expand")["ids"][0]
        kids = s.ex("document.node", id=g)["kind"]["children"]
    finally:
        s.ex("file.close", index=r["index"])
        s.close()
    P1, P2 = anchors(kids[1]), anchors(kids[2])
    d = (P2 - P1) * 3
    A = P1 - d / 3
    return A, A + d, [anchors(k) for k in kids]


with sx.doc("bg-blend-match", 640, 180):
    for ox, starts, title in [(0, None, "least squared distance"), (320, [0, 2], "start forced two anchors on")]:
        A, B, shapes = run(starts)
        off = np.array([ox, 0.0])
        for j in range(len(A)):
            p, q = A[j] + off, B[j] + off
            sx.line(p[0], p[1], q[0], q[1], stroke=DIM, width=0.7, dash=[2, 2])
        for i, P in enumerate(shapes):
            t = i / 3
            col = BLUE if i == 0 else (ORANGE if i == 3 else INK)
            sx.poly(P + off, closed=True, fill=None, stroke=col, width=1.4 if i in (0, 3) else 1.0)
        for j in range(len(A)):
            p, q = A[j] + off, B[j] + off
            orig = any(np.allclose(A[j], np.array(v) + (60, 90)) for v in TRI)
            sx.circle(p[0], p[1], 3.2, fill=BLUE if orig else "#FFFFFF", stroke=BLUE, width=1.2)
            sx.circle(q[0], q[1], 3.2, fill=ORANGE, stroke=None)
        s0, e0 = A[0] + off, B[0] + off
        sx.circle(s0[0], s0[1], 6.5, fill=None, stroke=INK, width=1.2)
        sx.circle(e0[0], e0[1], 6.5, fill=None, stroke=INK, width=1.2)
        sx.text(title, 160 + ox, 165, 14, DIM, anchor="center")
