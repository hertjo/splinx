"""The discrete Hodge star (Discrete Differential Geometry: An Applied Introduction, §4.8.4, Figure on p. 82),
redrawn and animated. Each k-simplex of the primal mesh has an (n − k)-cell of the dual: a vertex its dual cell (the
polygon of the circumcentres round it), an edge the dual edge across it (joining the two circumcentres, at right
angles), a triangle its dual vertex (its circumcentre). The primal elements travel down the arrows and become their
duals. The geometry is the page's.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/crane/hodge_star.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
from splinx.diagram.paths import circumcenter

W, H = 1200, 760
INK, FILL = "#151515", "#D2D4EA"
S, X0, Y0, PX0, PY0 = 2.15, 300, 70, 316, 590   # page points (110 dpi) → canvas
DY = 165                                         # the dual row: this far below on the page


def P(x, y):
    return np.array([X0 + (x - PX0) * S, Y0 + (y - PY0) * S])


def cc(a, b, c):
    return circumcenter(a, b, c).value


# primal row, as on the page
HEX_C, HEX_R = np.array([380.0, 655.0]), 64.0
HEX = [HEX_C + HEX_R * np.array([np.cos(a), np.sin(a)]) for a in np.radians(np.arange(0, 360, 60))]
RHOMB = [np.array(p, float) for p in ((486, 655), (541, 622), (596, 655), (541, 688))]
TRI = [np.array(p, float) for p in ((650, 675), (682, 620), (714, 675))]
DUAL_CELL = [cc(HEX_C, HEX[k], HEX[(k + 1) % 6]) for k in range(6)]
DUAL_EDGE = (cc(RHOMB[0], RHOMB[1], RHOMB[3]), cc(RHOMB[2], RHOMB[3], RHOMB[1]))
DUAL_VERT = cc(*TRI)

draw_in, pick, arrows, travel, settle = (sx.Value(0.0) for _ in range(5))


def wire(dy, alpha=1.0):
    """The three little meshes (page points, shifted down dy)."""
    o = 100 * alpha
    for k in range(6):
        a, b = P(*HEX[k] + [0, dy]), P(*HEX[(k + 1) % 6] + [0, dy])
        c = P(*HEX_C + [0, dy])
        sx.line(*a, *b, stroke=INK, width=1.3, opacity=o)
        sx.line(*c, *a, stroke=INK, width=1.3, opacity=o)
    R = [P(*p + [0, dy]) for p in RHOMB]
    sx.poly(np.array(R), closed=True, fill=None, stroke=INK, width=1.3, opacity=o)
    sx.line(*R[1], *R[3], stroke=INK, width=1.3, opacity=o)
    sx.poly(np.array([P(*p + [0, dy]) for p in TRI]), closed=True, fill=None, stroke=INK, width=1.3, opacity=o)


def bar(a, b, alpha=1.0):
    """The book's highlighted edge: a lavender bar with a thin outline."""
    sx.line(*a, *b, stroke=INK, width=9.5, cap="round", opacity=100 * alpha)
    sx.line(*a, *b, stroke=FILL, width=7.0, cap="round", opacity=100 * alpha)


def block_arrow(x, y0, y1, k):
    """A heavy downward arrow (as on the page), grown to share k."""
    if k <= 0:
        return
    y = y0 + (y1 - y0) * k
    sx.line(x, y0, x, y - 14, stroke=INK, width=6.5)
    sx.poly(np.array([[x - 11, y - 16], [x + 11, y - 16], [x, y]]), closed=True, fill=INK, stroke=None)


def element(m, dy):
    """The primal elements at morph share m (0 primal, 1 dual), their row shifted down dy page points."""
    off = np.array([0, dy])
    ease = m * m * (3 - 2 * m)
    # vertex → dual cell: the circumcentres, grown out of the vertex
    cell = [P(*(HEX_C + (q - HEX_C) * ease) + off) for q in DUAL_CELL]
    if ease > 0.02:
        sx.poly(np.array(cell), closed=True, fill=FILL, stroke=INK, width=1.3)
    rad = 4.5 * S * (1 - ease)
    if rad > 0.5:
        c = P(*HEX_C + off)
        sx.circle(c[0], c[1], rad, fill=FILL, stroke=INK, width=1.1)
    # edge → dual edge: turned a quarter, to the circumcentres' length
    mid = (RHOMB[1] + RHOMB[3]) / 2
    half0 = (RHOMB[3] - RHOMB[1]) / 2
    half1 = (DUAL_EDGE[1] - DUAL_EDGE[0]) / 2
    th = -np.pi / 2 * ease
    rot = np.array([[np.cos(th), -np.sin(th)], [np.sin(th), np.cos(th)]])
    h = rot @ half0 * (np.linalg.norm(half0) * (1 - ease) + np.linalg.norm(half1) * ease) / np.linalg.norm(half0)
    bar(P(*mid - h + off), P(*mid + h + off))
    # face → dual vertex: shrunk to its circumcentre
    tri = [P(*(DUAL_VERT + (q - DUAL_VERT) * (1 - ease)) + off) for q in TRI]
    if ease < 0.98:
        sx.poly(np.array(tri), closed=True, fill=FILL, stroke=INK, width=1.3)
    if ease > 0.6:
        d = P(*DUAL_VERT + off)
        sx.circle(d[0], d[1], 4.5 * S * min(1, (ease - 0.6) / 0.4), fill=FILL, stroke=INK, width=1.1)


def figure():
    g = draw_in()
    wire(0, min(1, g * 1.3))
    if pick() > 0:
        element(0.0, 0)
    sx.tex(r"\textit{primal}", 120, P(0, 655)[1], 24, INK, valign="middle")
    a = arrows()
    for x in (HEX_C[0], RHOMB[1][0], TRI[1][0]):
        block_arrow(P(x, 0)[0], P(0, 722)[1], P(0, 757)[1], a)
    if a > 0:
        wire(DY, min(1, a))
        sx.tex(r"\textit{dual}", 120, P(0, 655 + DY)[1], 24, INK, valign="middle")
    t = travel()
    if t > 0:
        element(settle(), DY * t)


def text():
    if settle() > 0.9:
        sx.tex(r"$k$-simplex $\;\longleftrightarrow\;$ $(n-k)$-cell: "
               r"$\star\,\hat\alpha_i = \frac{|\sigma_i^\star|}{|\sigma_i|}\,\hat\alpha_i$", W / 2, 728, 24, INK,
               anchor="center")
    sx.text("4.8.4  Discrete Hodge Star", 60, 50, 24, INK)


sx.background("#FFFFFF")
sx.add(figure, text)
sx.play(draw_in.to(1.0), duration=1.5, ease="in_out_sine", label="the primal meshes")
sx.play(pick.to(1.0), duration=0.6, label="a vertex, an edge, a face")
sx.play(arrows.to(1.0), duration=1.2, ease="out_cubic", label="to the dual")
sx.play(travel.to(1.0), duration=1.6, ease="in_out_sine", label="down")
sx.play(settle.to(1.0), duration=2.6, ease="linear", label="each becomes its dual")
sx.wait(2.0)
sx.Anim("crane_hodge_star", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
