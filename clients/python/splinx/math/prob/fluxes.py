r"""Drawing Beckmann fluxes on graphs, with edge widths by flux, direction chevrons and travelling mass packets.

This module draws the results of :func:`beckmann` from :mod:`graphs`. Edges carrying flux are drawn with widths in
proportion to the flux and a chevron for its direction, sources and sinks as discs sized by their mass, and small
packets of mass can travel the routes of the plan. It is meant for explaining transport on networks step by step.

    res = sp.beckmann(G, mu, nu)
    flow = sp.BeckmannFlow(P, res)              # widths in proportion to the flux in up to 6 classes, chevrons,
                                                # sources sky, sinks violet
    sx.add(flow); sx.play(flow.grow())          # the flux fades in, widths growing
    packets = sp.MassPackets(P, res)            # dots moving along the routes (speed by length, size by mass)
    sx.add(packets); sx.play(packets.run(2), duration=6, ease="linear")

``flow.readout(x, y)`` draws the check: the conservation error
$\max \lvert \operatorname{div} J - (\mu - \nu) \rvert$ and the cost $\sum_e w_e \lvert J_e \rvert = W_1$."""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["BeckmannFlow", "MassPackets"]


def _pt(P, Z):
    Z = np.asarray(Z, float)
    return Z if P is None else np.c_[P.X(Z[:, 0]), P.Y(Z[:, 1])]


class BeckmannFlow:
    r"""A Beckmann flux drawn on a plot, with widths by flux, chevrons for direction, and sources and sinks.

    On the plot ``P`` the graph's edges are drawn faintly and the edges carrying flux with width proportional to
    $\lvert J_e \rvert$ (up to ``max_width`` pt, in at most ``classes`` width classes, one path each), with a
    chevron at each one's middle pointing along the flow. Sources ($\mu - \nu > 0$) are sky discs and sinks violet
    discs, with area proportional to $\lvert \mu - \nu \rvert$.

    ``shown`` (a Value from 0 to 1) grows the widths in; ``color`` is the flux colour (default lilac)."""

    def __init__(self, P, res, classes: int = 6, max_width: float = 6.0, color=None, nodes: bool = True,
                 graph: bool = True, chevrons: bool = True, node_scale: float = 9.0, tol: float = 1e-9):
        self.P, self.res = P, res
        self.classes, self.max_width, self.color = classes, max_width, color
        self.nodes, self.graph, self.chevrons, self.node_scale = nodes, graph, chevrons, node_scale
        G = res.G
        J = np.asarray(res.J, float)
        top = np.abs(J).max() if len(J) else 0.0
        self.on = np.flatnonzero(np.abs(J) > tol * max(top, 1e-300))
        self.top = top
        a = np.where(J[self.on] >= 0, G.edges[self.on, 0], G.edges[self.on, 1])
        b = np.where(J[self.on] >= 0, G.edges[self.on, 1], G.edges[self.on, 0])
        self.A, self.B = _pt(P, G.pos[a]), _pt(P, G.pos[b])
        mag = np.abs(J[self.on]) / top if top > 0 else np.zeros(len(self.on))
        self.cls = np.minimum((mag * classes).astype(int), classes - 1) if len(mag) else np.zeros(0, int)
        self.shown = Value(1.0)
        self.__name__ = "BeckmannFlow"

    def grow(self, to: float = 1.0, ease=None) -> Animation:
        """Animate ``shown`` to ``to``, growing the flux widths in."""
        return self.shown.to(float(to), ease)

    def __call__(self):
        from ...plot.fields import _emit
        t = T()
        G, res = self.res.G, self.res
        s = float(self.shown())
        if self.graph:
            E = np.stack([_pt(self.P, G.pos[G.edges[:, 0]]), _pt(self.P, G.pos[G.edges[:, 1]])], 1)
            _emit(E, False, {"stroke": t.ghost, "width": 0.7, "fill": None, "cap": "round"})
        col = self.color or t.lilac
        if s > 1e-3 and len(self.on):
            for c in range(self.classes):
                sel = self.cls == c
                if not sel.any():
                    continue
                wd = max(0.5, self.max_width * (c + 0.5) / self.classes * s)
                _emit(np.stack([self.A[sel], self.B[sel]], 1), False,
                      {"stroke": col, "width": wd, "fill": None, "cap": "round", "opacity": 90 * min(1, 2 * s)})
            if self.chevrons:
                d = self.B - self.A
                L = np.linalg.norm(d, axis=1, keepdims=True)
                u = d / np.where(L > 0, L, 1)
                nrm = np.c_[-u[:, 1], u[:, 0]]
                m = 0.5 * (self.A + self.B)
                h = np.minimum(3.2 + 0.25 * self.max_width, 0.3 * L[:, 0])[:, None]
                tip = m + u * h * 0.5
                chev = np.stack([tip - u * h + nrm * h * 0.75, tip, tip - u * h - nrm * h * 0.75], 1)
                _emit(chev, False, {"stroke": t.bg, "width": 1.1, "fill": None, "cap": "round",
                                    "opacity": 85 * min(1, 2 * s)})
        if self.nodes:
            net = res.mu - res.nu
            for sign, colr in ((1, t.sky), (-1, t.violet)):
                sel = np.flatnonzero(sign * net > 1e-12 * max(np.abs(net).max(), 1e-300))
                if not len(sel):
                    continue
                Q = _pt(self.P, G.pos[sel])
                r = self.node_scale * np.sqrt(np.abs(net[sel]) / np.abs(net).max())
                for rr in np.unique(np.round(r, 1)):
                    k = np.round(r, 1) == rr
                    _draw.dots(Q[k], max(float(rr), 1.2), colr)

    def readout(self, x: float, y: float, size: float = 10.0):
        """A drawing function that writes the conservation check and the cost at (x, y)."""
        def draw():
            t = T()
            err = self.res.conservation_error()
            check = r"= 0" if err == 0 else r"< 10^{%d}" % int(np.ceil(np.log10(err)))
            _draw.tex(r"$\max_v\, |\operatorname{div} J - (\mu - \nu)| %s$" % check, x, y, size, t.soft)
            if self.res.method == "exact":
                line = r"$\sum_e w_e |J_e| = W_1 = %.3f$" % self.res.cost
            else:
                line = r"$\sum_e w_e |J_e| = %.3f \geq W_1 = %.3f$" % (self.res.cost, self.res.W1)
            _draw.tex(line, x, y + size * 1.8, size, t.ink)
        draw.__name__ = "BeckmannReadout"
        return draw


class MassPackets:
    """Packets of mass travelling the routes of a Beckmann solution on a plot.

    There are ``per_route`` packets per route on the heaviest ``max_routes`` routes, evenly spaced and moving at a
    common speed in length units per unit of ``phase`` (a Value; ``packets.run(k)`` advances it by $k$ loops). Each
    packet is a dot whose area is proportional to the route's mass; a packet reaching its sink starts again at its
    source."""

    def __init__(self, P, res, per_route: int = 3, max_routes: int = 60, r: float = 2.4, color=None,
                 phase: float = 0.0):
        self.P, self.res = P, res
        self.per, self.r, self.color = per_route, r, color
        G = res.G
        self.routes = []
        for i, j, m, nodes in res.routes[:max_routes]:
            Z = G.pos[nodes]
            seg = np.linalg.norm(np.diff(Z, axis=0), axis=1)
            cum = np.r_[0.0, np.cumsum(seg)]
            self.routes.append((Z, cum, m))
        self.L = max((c[-1] for _, c, _ in self.routes), default=1.0) or 1.0
        self.mmax = max((m for *_, m in self.routes), default=1.0)
        self.phase = Value(float(phase))
        self.__name__ = "MassPackets"

    def run(self, loops: float = 1.0, ease=None) -> Animation:
        """Animate ``phase`` forward by ``loops`` loops."""
        return self.phase.by(float(loops), ease)

    def positions(self, phase=None):
        """The current packets, as points (k, 2) and their masses (k,)."""
        ph = float(self.phase() if phase is None else phase)
        pts, ms = [], []
        for Z, cum, m in self.routes:
            if cum[-1] <= 0:
                continue
            for q in range(self.per):
                s = ((ph * self.L + q * self.L / self.per) % self.L)
                if s > cum[-1]:
                    continue  # shorter routes rest between trips: all packets share one speed
                pts.append([np.interp(s, cum, Z[:, 0]), np.interp(s, cum, Z[:, 1])])
                ms.append(m)
        return np.array(pts).reshape(-1, 2), np.array(ms)

    def __call__(self):
        Z, m = self.positions()
        if not len(Z):
            return
        Q = _pt(self.P, Z)
        r = self.r * np.sqrt(m / self.mmax)
        col = self.color or T().ink
        cls = np.minimum((np.sqrt(m / self.mmax) * 4).astype(int), 3)
        for c in range(4):
            k = cls == c
            if k.any():
                _draw.dots(Q[k], max(float(r[k].mean()), 1.0), col)
