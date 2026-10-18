"""Heat flow on a Klein bottle: a shaded, meshed bottle coloured by the heat kernel from a point source, with a
cross-section, an inset plot along it and the geometry and topology around it as LaTeX labels.

Run:  python klein_heat.py [out_dir]       writes out_dir/klein_heat.pdf (default ./figs)
      RES=3 python klein_heat.py           sharper shading (z-buffer pixels per pt; default 2.4)

From the app's Script panel (live mode) every label is a live equation: double-click one to edit its LaTeX, and
Type › Equation Settings changes the font or adds macros for all of them at once.

The surface
-----------
The classic "bottle" immersion of the Klein bottle K in R^3 (the neck passes through the side of the body):

    x = -2/15 cos u (3 cos v - 30 sin u + 90 cos^4 u sin u - 60 cos^6 u sin u + 5 cos u cos v sin u)
    y = -1/15 sin u (3 cos v - 3 cos^2 u cos v - 48 cos^4 u cos v + 48 cos^6 u cos v - 60 sin u
                     + 5 cos u cos v sin u - 5 cos^3 u cos v sin u - 80 cos^5 u cos v sin u + 80 cos^7 u cos v sin u)
    z = 2/15 (3 + 5 cos u sin u) sin v,          u in [0, pi), v in [0, 2 pi),

with (0, v) glued to (pi, pi - v): the gluing reverses orientation, which is why K is non-orientable.

The heat
--------
The temperature is the short-time heat kernel from a hot spot x0, u(x, t) ~ (4 pi t)^-1 exp(-d(x, x0)^2 / 4t), with
d the geodesic distance on the surface. Distances come from Dijkstra's algorithm on the parameter grid (edges weighted
by their length in R^3, the gluing included), so heat flows along the surface and never jumps across the
self-intersection the way a straight-line distance would.
"""
from __future__ import annotations

import heapq
import os
import sys

import numpy as np

from splinx import draw as sx

W, H = 1000, 560
RES = float(os.environ.get("RES", 2.4))
TEXT, SOFT, LEAD = "#23273A", "#5C6178", "#3A3F55"
SLICE = "#0F8B8D"
# a perceptual heat map: cold indigo, violet, rose, warm peach, pale gold
HEAT = [(0.0, "#34408C"), (0.2, "#5546AE"), (0.42, "#8D52C0"), (0.62, "#CC62A8"), (0.8, "#F09387"), (1.0, "#FCE5AE")]
T_HEAT = 1.6           # the heat kernel's time
SOURCE = (0.70, 4.35)  # the hot spot (u, v)
Y_SLICE = 2.55         # the cross-section's height (in the bottle's own y)

NU, NV = 150, 64


def klein(u, v):
    cu, su, cv, sv = np.cos(u), np.sin(u), np.cos(v), np.sin(v)
    x = -2 / 15 * cu * (3 * cv - 30 * su + 90 * cu**4 * su - 60 * cu**6 * su + 5 * cu * cv * su)
    y = -1 / 15 * su * (3 * cv - 3 * cu**2 * cv - 48 * cu**4 * cv + 48 * cu**6 * cv - 60 * su + 5 * cu * cv * su
                        - 5 * cu**3 * cv * su - 80 * cu**5 * cv * su + 80 * cu**7 * cv * su)
    z = 2 / 15 * (3 + 5 * cu * su) * sv
    return x, y, z


def world(u, v):
    """Scene coordinates: the bottle's y axis points down the page (mouth at the top)."""
    x, y, z = klein(u, v)
    return x, z, -y


U, V = np.meshgrid(np.linspace(0, np.pi, NU), np.linspace(0, 2 * np.pi, NV + 1), indexing="ij")
X, Y, Z = world(U, V)


def geodesic_distance(src):
    """Dijkstra on the grid (8-neighbour, v periodic, row 0 glued to the last row with v -> pi - v)."""
    P = np.stack([X, Y, Z], -1)[:, :NV]          # drop the duplicated v = 2 pi column
    n, m = P.shape[:2]
    dist = np.full((n, m), np.inf)
    i0 = int(round(src[0] / np.pi * (n - 1)))
    j0 = int(round(src[1] / (2 * np.pi) * m)) % m
    dist[i0, j0] = 0.0
    heap = [(0.0, i0, j0)]

    def neighbours(i, j):
        for di in (-1, 0, 1):
            for dj in (-1, 0, 1):
                if di or dj:
                    ii, jj = i + di, (j + dj) % m
                    if 0 <= ii < n:
                        yield ii, jj
        # the gluing: (0, v) ~ (pi, pi - v)
        if i == 0 or i == n - 1:
            jj = int(round((np.pi - j * 2 * np.pi / m) / (2 * np.pi) * m)) % m
            yield (n - 1 if i == 0 else 0), jj

    while heap:
        d, i, j = heapq.heappop(heap)
        if d > dist[i, j]:
            continue
        for ii, jj in neighbours(i, j):
            nd = d + float(np.linalg.norm(P[ii, jj] - P[i, j]))
            if nd < dist[ii, jj]:
                dist[ii, jj] = nd
                heapq.heappush(heap, (nd, ii, jj))
    return np.concatenate([dist, dist[:, :1]], 1)


DIST = geodesic_distance(SOURCE)
HEATV = np.exp(-DIST**2 / (4 * T_HEAT))           # the kernel, normalised to 1 at the source


def heat_at(u, v):
    """The temperature at parameter points (bilinear on the grid)."""
    fi = np.clip(np.asarray(u) / np.pi * (NU - 1), 0, NU - 1.001)
    fj = np.clip(np.mod(np.asarray(v), 2 * np.pi) / (2 * np.pi) * NV, 0, NV - 0.001)
    i, j = fi.astype(int), fj.astype(int)
    a, b = fi - i, fj - j
    h = HEATV
    return (h[i, j] * (1 - a) * (1 - b) + h[i + 1, j] * a * (1 - b) + h[i, j + 1] * (1 - a) * b + h[i + 1, j + 1] * a * b)


def slice_curve(lo, hi, n=240):
    """The curve where the surface crosses y = Y_SLICE for u in [lo, hi]: (u(v), v) for v around the tube."""
    vs = np.linspace(0, 2 * np.pi, n)
    us = np.linspace(lo, hi, 400)
    out = []
    for v in vs:
        y = klein(us, np.full_like(us, v))[1]
        k = np.nonzero(np.diff(np.sign(y - Y_SLICE)))[0]
        if not len(k):
            out.append(np.nan)
            continue
        k = k[0]
        t = (Y_SLICE - y[k]) / (y[k + 1] - y[k])
        out.append(us[k] + t * (us[k + 1] - us[k]))
    return np.array(out), vs


def self_intersection():
    """The circle where the neck passes through the body: the neck's ring closest to lying on the body's surface."""
    lo, hi = int(NU * 0.08), NU // 2
    body = np.stack([X[lo:hi], Y[lo:hi], Z[lo:hi]], -1).reshape(-1, 3)
    best = None
    for i in range(int(NU * 0.72), int(NU * 0.95)):
        ring = np.stack([X[i], Y[i], Z[i]], -1)
        c = ring.mean(0)
        # how far the ring's points are from the body, on average
        d = np.mean([np.min(np.linalg.norm(body - p, axis=1)) for p in ring[::4]])
        if best is None or d < best[0]:
            best = (d, i, c)
    return best[1], best[2]


# ---------------------------------------------------------------- labels
TITLE = r"\textbf{Heat flow on the Klein bottle}"
SUBTITLE = r"short-time heat kernel from a point source, geodesic distance on the immersed surface"
PARAM_HEAD = r"\textbf{Parametrisation}\quad $(u,v)\in[0,\pi)\times[0,2\pi)$"
PARAM = (
    r"$x = -\tfrac{2}{15}\cos u\,\bigl(3\cos v - 30\sin u + 90\cos^4\!u\,\sin u$",
    r"$\qquad\quad - 60\cos^6\!u\,\sin u + 5\cos u\cos v\sin u\bigr)$",
    r"$y = -\tfrac{1}{15}\sin u\,\bigl(3\cos v - 3\cos^2\!u\cos v - 48\cos^4\!u\cos v + \cdots\bigr)$",
    r"$z = \tfrac{2}{15}\,(3 + 5\cos u\sin u)\,\sin v$",
    r"$(0,v)\sim(\pi,\pi - v)$ \ reverses orientation",
)
METRIC_HEAD = r"\textbf{Metric}"
METRIC = (
    r"$g_{ij} = \partial_i \mathbf{x}\cdot\partial_j \mathbf{x}, \qquad \mathrm{d}A = \sqrt{|g|}\,\mathrm{d}u\,\mathrm{d}v$",
)
TOPO_HEAD = r"\textbf{Topology}"
TOPO = (
    r"$\chi(K) = 0, \qquad w_1(K) \neq 0$ \ (non-orientable)",
    r"$\pi_1(K) = \langle a, b \mid abab^{-1} \rangle$",
    r"$H_1(K;\mathbb{Z}) \cong \mathbb{Z} \oplus \mathbb{Z}/2$",
    r"$\int_K K_G\,\mathrm{d}A = 2\pi\,\chi(K) = 0$",
)
SQUARE_HEAD = r"\textbf{Fundamental square}"
HEAT_HEAD = r"\textbf{Heat equation}"
HEATEQ = (
    r"$\partial_t u = \Delta_g u, \qquad u(\cdot, 0) = \delta_{x_0}$",
    r"$\Delta_g u = \frac{1}{\sqrt{|g|}}\,\partial_i\!\left(\sqrt{|g|}\,g^{ij}\,\partial_j u\right)$",
)
KERNEL_HEAD = r"\textbf{Heat kernel}"
KERNEL = (
    r"$K_t(x,x) \sim \frac{1}{4\pi t}\Bigl(1 + \frac{t}{6}\,R(x) + O(t^2)\Bigr)$",
    r"$u(x,t) \approx \frac{1}{4\pi t}\, e^{-d(x,x_0)^2/4t}$",
)
CALLOUTS = {
    "mouth": r"mouth",
    "neck": r"neck",
    "circle": r"self-intersection circle",
    "hot": r"hot spot $x_0$",
    "slice": r"slice $y = y_0$",
}
CBAR = r"$u(x,t)$"
INSET_TITLE = r"$u$ along the slice"


def fundamental_square(x, y, a=54):
    """The square with its edges glued: a and a the same way (top, bottom), b and b opposite ways (sides)."""
    sx.tex(SQUARE_HEAD, x, y, 9.4, TEXT)
    x0, y0 = x + 18, y + 16
    sx.rect(x0, y0, a, a, fill="#F3F1FA", stroke=TEXT, width=0.7)
    mid = a / 2
    for (p, q) in (((x0 + mid - 4, y0), (x0 + mid + 4, y0)), ((x0 + mid - 4, y0 + a), (x0 + mid + 4, y0 + a))):
        sx.arrow(p, q, SLICE, 0.9, 4.2)
    sx.arrow((x0, y0 + mid + 4), (x0, y0 + mid - 4), "#8E4FB8", 0.9, 4.2)
    sx.arrow((x0 + a, y0 + mid - 4), (x0 + a, y0 + mid + 4), "#8E4FB8", 0.9, 4.2)
    sx.tex("$a$", x0 + mid, y0 - 4, 7.4, SLICE, "center")
    sx.tex("$a$", x0 + mid, y0 + a + 4, 7.4, SLICE, "center", valign="top")
    sx.tex("$b$", x0 - 5, y0 + mid, 7.4, "#8E4FB8", "right", valign="middle")
    sx.tex("$b$", x0 + a + 5, y0 + mid, 7.4, "#8E4FB8", "left", valign="middle")
    sx.tex(r"$K = [0,1]^2/\!\sim$", x0 + a + 28, y0 + mid - 6, 8.4, TEXT)
    sx.tex(r"$abab^{-1}$ around the edge", x0 + a + 28, y0 + mid + 10, 8.0, SOFT)


def label_block(x, y, head, lines, size=8.4, gap=15, head_gap=16, anchor="left"):
    sx.tex(head, x, y, 9.4, TEXT, anchor)
    y += head_gap
    for s in lines:
        sx.tex(s, x, y, size, SOFT if s.startswith(r"\text") else TEXT, anchor)
        y += gap
    return y


def callout(text, at, to, anchor="left"):
    """A label at ``at`` with a leader line from its nearer side, ending in an arrowhead at ``to``."""
    w = sx.texw(text, 8.4)
    x0 = {"left": at[0], "center": at[0] - w / 2, "right": at[0] - w}[anchor]
    sx.tex(text, at[0], at[1], 8.4, LEAD, anchor, valign="middle")
    start = (x0 - 3.5, at[1]) if to[0] < x0 else (x0 + w + 3.5, at[1])
    sx.arrow(start, to, LEAD, 0.6, 3.6)


# ---------------------------------------------------------------- the figure
def figure():
    # the bottle, in a panel in the middle of the page
    S = sx.Scene3D(370, 480, az=-110, el=20, box=((-2.2, 2.2), (-2.2, 2.2), (-4.35, 0.05)), aspect=(1, 1, 1),
                   res=RES, margin=4, ox=338, oy=64, zoom=1.1)
    colors = sx.cmap(HEATV, 0, 1, HEAT)
    S.surface(X, Y, Z, colors=colors, shade=0.42, smooth=(1, 1), light=(0.35, -0.55, 0.85))
    # the cutting plane, faint, under the shading
    pz = -Y_SLICE
    plane = [(-2.0, -1.1, pz), (2.1, -1.1, pz), (2.1, 1.1, pz), (-2.0, 1.1, pz)]
    qx, qy, _ = S.proj(*np.array(plane).T)
    sx.poly(np.c_[qx, qy], True, fill="#0F8B8D", stroke=None, opacity=7)
    S.place("klein")
    # fine mesh lines on the glossy surface
    S.mesh(X, Y, Z, every=(6, 4), col="#FFFFFF", w=0.28, dense=4)
    sx.poly(np.c_[qx, qy], True, fill=None, stroke=SLICE, width=0.5, dash=[3, 2])

    # the slice curves, highlighted where visible
    body_u, vs = slice_curve(0.3, 1.5)
    neck_u, _ = slice_curve(1.75, 2.7)
    for uu in (body_u, neck_u):
        ok = ~np.isnan(uu)
        xs, ys, zs = world(uu[ok], vs[ok])
        S.lines([(xs, ys, zs)], SLICE, w=1.3, eps=0.02)

    # the self-intersection circle, dashed where hidden
    i_c, c = self_intersection()
    ring = (X[i_c], Y[i_c], Z[i_c])
    S.lines([ring], LEAD, w=0.8, hidden=False, dash=[1.6, 1.4])

    # callouts
    def p(u, v):
        x, y, z = world(np.array([u]), np.array([v]))
        qx, qy, _ = S.proj(x, y, z)
        return np.array([qx[0], qy[0]])

    top = p(np.pi * 0.999, 1.6)
    mouth = np.array([top[0], top[1] - 6])
    callout(CALLOUTS["mouth"], (mouth[0] + 66, mouth[1] - 16), mouth + np.array([10, 0]))
    neck = p(2.2, 3.0)
    callout(CALLOUTS["neck"], (neck[0] - 34, neck[1] + 34), neck + np.array([-2, 3]), anchor="right")
    cq = S.proj(*c)
    callout(CALLOUTS["circle"], (cq[0] - 40, cq[1] - 44), (cq[0] - 5, cq[1] - 4), anchor="right")
    hot = p(*SOURCE)
    callout(CALLOUTS["hot"], (hot[0] + 52, hot[1] - 44), hot + np.array([3, -3]))
    k = int(np.argmin(qx))
    lx, ly = qx[k], qy[k]
    callout(CALLOUTS["slice"], (lx - 22, ly - 2), (lx - 2, ly), anchor="right")
    sx.dots(np.array([hot]), 1.8, "#FFFFFF")

    # title
    sx.tex(TITLE, 36, 44, 16, TEXT)
    sx.tex(SUBTITLE, 36, 63, 8.6, SOFT)

    # left column: parametrisation, metric, topology
    y = label_block(36, 104, PARAM_HEAD, PARAM, gap=15.5)
    y = label_block(36, y + 12, METRIC_HEAD, METRIC)
    y = label_block(36, y + 12, TOPO_HEAD, TOPO, gap=16)
    fundamental_square(36, y + 12)

    # right column: heat equation, kernel, colour bar, inset
    xr = 728
    y = label_block(xr, 104, HEAT_HEAD, HEATEQ, gap=21)
    label_block(xr, y + 8, KERNEL_HEAD, KERNEL, gap=21)
    sx.colorbar(xr + 238, 112, 9, 170, 0, 1, stops=HEAT, ticks=[(0, "$0$"), (0.5, "$0.5$"), (1, "$1$")], size=7.4)
    sx.tex(CBAR, xr + 242, 102, 8.4, TEXT, "center")

    # inset: the temperature along the slice, body and neck
    P = sx.Plot(xr + 20, 372, 206, 118, (0, 2 * np.pi), (0, 1))
    P.frame(xt=[(0, "$0$"), (np.pi, "$\\pi$"), (2 * np.pi, "$2\\pi$")], yt=[(0, "$0$"), (0.5, "$0.5$"), (1, "$1$")],
            xl="$v$", grid=True, size=7.4)
    for uu, col, dash in ((body_u, SLICE, None), (neck_u, "#8E4FB8", [2.4, 1.6])):
        ok = ~np.isnan(uu)
        P.line(vs[ok], heat_at(uu[ok], vs[ok]), col=col, w=1.1, dash=dash)
    sx.tex(INSET_TITLE, xr, 350, 9.4, TEXT)
    sx.legend([(r"body", SLICE, "line"), (r"neck", "#8E4FB8", "dash")], xr + 128, 350, size=7.6, row=True)


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "figs"
    os.makedirs(out, exist_ok=True)
    sx.OUT = out
    issues = sx.single("klein_heat", W, H, figure, check=True)
    return issues


if __name__ == "__main__":
    main()
