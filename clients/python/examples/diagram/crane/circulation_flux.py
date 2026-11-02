"""Primal and dual 1-forms: circulation and flux (Discrete Differential Geometry: An Applied Introduction, §4.8.4,
Figure on p. 83), redrawn and animated. The same flow on both sides; a primal 1-form measures it along an edge (its
circulation), the dual 1-form across the dual edge (its flux). The flow keeps moving; the edge carries over and turns
a quarter, becoming the dual edge, and what it measures is counted.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/crane/circulation_flux.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx

W, H = 1200, 720
INK, BAR = "#151515", "#9C9FD6"
S, X0, Y0, PX0, PY0 = 1.78, 150, 60, 250, 345
N_LINES, SHIFT = 9, 288.0   # the field's lines; the right panel: the same field this far to the right (page points)


def P(p):
    return np.array([X0 + (p[0] - PX0) * S, Y0 + (p[1] - PY0) * S])


def field_line(k, n=120):
    """Line k of the flow (page points, bottom to top): a gentle S, as on the page."""
    t = np.linspace(0, 1, n)[:, None]
    b = np.array([258 + 15.5 * k, 552 + 8.5 * k])      # where it starts, lower down for the later ones
    e = np.array([326 + 15.5 * k, 362 + 6.0 * k])      # where it ends
    c1, c2 = b + [34, -95], e + [-6, 92]
    return ((1 - t) ** 3 * b + 3 * (1 - t) ** 2 * t * c1 + 3 * (1 - t) * t * t * c2 + t ** 3 * e)


LINES = [field_line(k) for k in range(N_LINES)]
EDGE = (np.array([322.0, 575.0]), np.array([390.0, 402.0]))            # the primal edge, along the flow
DUAL = (np.array([555.0 - SHIFT, 457.0]), np.array([727.0 - SHIFT, 524.0]))   # the dual edge, across it

draw_in, flow, edge_in, carry, count = (sx.Value(0.0) for _ in range(5))


def arrows_on(Lp, phase, dx):
    """Little arrowheads along a line, every 22 points, moving with the flow."""
    Q = np.array([P(p + [dx, 0]) for p in Lp])
    seg = np.linalg.norm(np.diff(Q, axis=0), axis=1)
    s = np.r_[0, np.cumsum(seg)]
    gap = 22.0
    for d in np.arange((phase % 1.0) * gap, s[-1] - 4, gap):
        i = min(int(np.searchsorted(s, d)), len(Q) - 1)
        i = max(i, 1)
        f = (d - s[i - 1]) / max(seg[i - 1], 1e-9)
        q = Q[i - 1] + (Q[i] - Q[i - 1]) * f
        u = (Q[i] - Q[i - 1]) / max(seg[i - 1], 1e-9)
        n = np.array([-u[1], u[0]])
        sx.poly(np.array([q + u * 4.2, q - u * 3.2 + n * 2.6, q - u * 3.2 - n * 2.6]), closed=True, fill=INK, stroke=None)


def field(dx):
    g = draw_in()
    for k, Lp in enumerate(LINES):
        m = max(2, int(len(Lp) * min(1.0, g * 1.4 - 0.04 * k)))
        if g <= 0:
            return
        Q = np.array([P(p + [dx, 0]) for p in Lp[:m]])
        sx.poly(Q, stroke=INK, width=1.3)
        if g >= 1:
            arrows_on(Lp, flow(), dx)


def bar(a, b, alpha=1.0):
    sx.line(*a, *b, stroke=BAR, width=17, cap="butt", opacity=80 * alpha)


def figure():
    field(0)
    field(SHIFT)
    e = edge_in()
    if e > 0:
        a, b = P(EDGE[0]), P(EDGE[1])
        bar(a, a + (b - a) * min(1, e))
    c = carry()
    if c > 0:   # the edge carried over and turned: becomes the dual edge
        k = c * c * (3 - 2 * c)
        m0, m1 = (EDGE[0] + EDGE[1]) / 2, (DUAL[0] + DUAL[1]) / 2 + [SHIFT, 0]
        h0, h1 = (EDGE[1] - EDGE[0]) / 2, (DUAL[1] - DUAL[0]) / 2
        th0, th1 = np.arctan2(h0[1], h0[0]), np.arctan2(h1[1], h1[0])
        th = th0 + (th1 - th0) * k
        L = np.linalg.norm(h0) * (1 - k) + np.linalg.norm(h1) * k
        m = m0 + (m1 - m0) * k
        h = L * np.array([np.cos(th), np.sin(th)])
        bar(P(m - h), P(m + h))


def text():
    y = P((0, 640))[1]
    if draw_in() >= 1:
        sx.tex(r"primal 1-form (circulation)", P((338, 0))[0], y, 24, INK, anchor="center")
        sx.tex(r"dual 1-form (flux)", P((338 + SHIFT, 0))[0], y, 24, INK, anchor="center")
    if count() > 0:
        sx.tex(r"$\hat\alpha_e = \int_e \alpha$", P((338, 0))[0], y + 46, 24, "#3B3FA8", anchor="center")
        sx.tex(r"$\star\hat\alpha_{e} = \int_{e^\star}\!\star\alpha = \frac{|e^\star|}{|e|}\,\hat\alpha_e$",
               P((338 + SHIFT, 0))[0], y + 46, 24, "#3B3FA8", anchor="center")


sx.background("#FFFFFF")
sx.add(figure, text)
sx.play(draw_in.to(1.0), duration=2.0, ease="in_out_sine", label="the flow")
sx.play(flow.to(2.0), edge_in.to(1.0), duration=2.0, ease="linear", label="an edge along it")
sx.play(flow.to(5.0), carry.to(1.0), duration=3.0, ease="linear", label="carried over: the dual edge, across")
sx.play(flow.to(9.0), count.to(1.0), duration=4.0, ease="linear", label="circulation and flux")
sx.Anim("crane_circulation_flux", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
