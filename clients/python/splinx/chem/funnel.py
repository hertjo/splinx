r"""The energy landscape of a folding run, drawn as a 3D surface with the path the run took across it.

A folding trajectory (:func:`~splinx.chem.fold`) is reduced to two progress coordinates, the fraction of native
contacts $Q$ and the RMSD to the native structure, and its potential energy is drawn as a height over them. The
path of the run and its current state (a glowing ball) sit on that surface, so a reader sees the protein roll down
the funnel as the trajectory plays. It pairs with the folding views and plots of the protein block::

    fun = chem.FoldFunnel(f)                    # energy over (Q, RMSD to native), smoothed from the run's frames
    fun.draw(x, y, W, H, k, az=-120, el=28)     # frame k (fractional): the surface, its axes, the path, the ball

What the surface is: each frame of the run is a point $(Q, \mathrm{RMSD}, E)$ with $E$ its potential energy in the
model, in units of $\varepsilon$. The height over a grid of $(Q, \mathrm{RMSD})$ is those energies smoothed by a
Gaussian kernel (Nadaraya–Watson, ``bandwidth`` times each axis's range), drawn back towards a smooth quadratic fit
of all the points where no frames were sampled; those unsampled parts are faded. It is a picture of the energies
the run went through, not a computed free-energy surface (that would need equilibrium sampling, for example many
runs or replica exchange). Energies outside the 1st–99th percentile (the hot coil's first frames) are left out of
the fit.

Drawn as vectors (every export) on :func:`~splinx.three.ThreeDAxes` (ticks, numbers and names in plain fonts):
the surface's grid cells are shaded by their slope to a light that turns with the camera and coloured by height
(low: sky, high: violet into the background), drawn back to front in a few depth slabs with the cells of one colour
in a slab as one shape; a coarse z-buffer (low resolution, never placed as an image) hides the axes, grid lines and
path where the surface is in front of them.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _d
from ..plaintext import text as _text
from ..plaintext import textbox as _textbox
from .render import _hex, _rgb

__all__ = ["FoldFunnel"]

BG, INK, SOFT, SKY, VIOLET, LILAC = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#C9C6FF"


def _gauss1(a, sigma):
    a = np.asarray(a, float)
    if sigma <= 0 or len(a) < 3:
        return a
    r = int(np.ceil(3 * sigma))
    w = np.exp(-0.5 * (np.arange(-r, r + 1) / sigma) ** 2)
    w /= w.sum()
    return np.convolve(np.r_[[a[0]] * r, a, [a[-1]] * r], w, "valid")


def _nice(lo, hi, n=4):
    """A round step giving about n ticks over lo … hi."""
    raw = (hi - lo) / max(n, 1)
    p = 10 ** np.floor(np.log10(max(raw, 1e-12)))
    for m in (1, 2, 2.5, 5, 10):
        if m * p >= raw:
            return m * p
    return 10 * p


class _Plain:
    """Plain-font text for :func:`~splinx.three.ThreeDAxes` (``text=``): centred on (x, y)."""

    def __init__(self, font=None, weight="regular"):
        self.font, self.weight = font, weight

    def measure(self, s, size):
        b = _textbox(s, size, font=self.font, weight=self.weight)
        return b["w"], b["ascent"] + b["descent"]

    def __call__(self, s, x, y, size, col):
        op = getattr(self, "opacity", 100.0)
        over = getattr(self, "over", None)
        if over is not None and over(x, y):  # lying over the surface on screen: an occluded axis's text, faint
            op *= 0.28
        _text(s, x, y, size, col, "center", valign="middle", font=self.font, weight=self.weight, opacity=op)


def _clip(P, col: int, level: float, keep_above: bool):
    r"""Polygon P (k, m) clipped to where its linear attribute ``col`` is $\ge$ ``level`` (``keep_above``) or
    below it (Sutherland–Hodgman; every attribute interpolated)."""
    if not np.isfinite(level) or not len(P):
        return P
    v = P[:, col] - level
    ins = v >= 0 if keep_above else v < 0
    if ins.all():
        return P
    if not ins.any():
        return P[:0]
    out = []
    k = len(P)
    for i in range(k):
        j = (i + 1) % k
        if ins[i]:
            out.append(P[i])
        if ins[i] != ins[j]:
            u = v[i] / (v[i] - v[j])
            out.append(P[i] + (P[j] - P[i]) * u)
    return np.array(out)


class FoldFunnel:
    r"""The energy surface of a folding run over its fraction of native contacts and RMSD, with the run's path.

    The surface is a height over $(Q, \mathrm{RMSD})$ (see the module). ``grid``: cells per axis; ``bandwidth``: the
    kernel's width as a share of each axis's range; ``smooth``: frames of smoothing for the path.

    ``Q``, ``R`` (grid, grid) are the grid and ``E`` its heights (in $\varepsilon$); ``support`` (grid, grid), from
    0 to 1, says how much of the height comes from sampled frames. Cells below ``trim`` are left out, so the
    surface covers where the run went, with a faded margin. ``zlim`` (lo, hi) clips the heights, for example to
    (0, the frames' highest) for a free energy whose fit would run below its minimum where nothing was sampled.
    ``path`` (F, 3) is the run's $(Q, \mathrm{RMSD}, E)$ on the surface per frame."""

    def __init__(self, f, grid: int = 40, bandwidth: float = 0.07, smooth: float = 2.0, rmsd_max: float | None = None,
                 trim: float = 0.0, zlim=None):
        q, r, e = np.asarray(f.q, float), np.asarray(f.rmsd, float), np.asarray(f.energy, float)
        self.zlim = None if zlim is None else (float(zlim[0]), float(zlim[1]))
        lo, hi = np.percentile(e, [1, 99])
        keep = (e >= lo) & (e <= hi)
        self.folding = f
        rmax = float(rmsd_max) if rmsd_max is not None else float(np.ceil(np.percentile(r[keep], 99.5) / 2) * 2)
        qs, rs = np.linspace(0, 1, grid), np.linspace(0, rmax, grid)
        self.Q, self.R = np.meshgrid(qs, rs, indexing="xy")
        hq, hr = bandwidth, bandwidth * rmax
        dq = (self.Q.reshape(-1, 1) - q[keep][None]) / hq
        dr = (self.R.reshape(-1, 1) - r[keep][None]) / hr
        w = np.exp(-0.5 * (dq * dq + dr * dr))
        ws = w.sum(1)
        # where no frames were sampled: a quadratic fit of all of them
        A = np.c_[np.ones(keep.sum()), q[keep], r[keep] / rmax, q[keep] ** 2, (r[keep] / rmax) ** 2,
                  q[keep] * r[keep] / rmax]
        coef, *_ = np.linalg.lstsq(A, e[keep], rcond=None)
        self._fit = (q[keep], r[keep], e[keep], hq, hr, rmax, coef)
        Qf, Rf = self.Q.reshape(-1), self.R.reshape(-1) / rmax
        quad = np.c_[np.ones_like(Qf), Qf, Rf, Qf ** 2, Rf ** 2, Qf * Rf] @ coef
        lam = 0.6
        E = (w @ e[keep] + lam * quad) / (ws + lam)
        if self.zlim is not None:
            E = np.clip(E, *self.zlim)
        self.E = E.reshape(self.Q.shape)
        self.support = (ws / (ws + lam)).reshape(self.Q.shape)
        self.rmsd_max = rmax
        self.trim = float(trim)
        shown = self.support >= self.trim
        e0, e1 = float(self.E[shown].min()), float(self.E[shown].max())
        self.estep = _nice(e0, e1, 4)
        self.elim = (float(np.floor(e0 / self.estep) * self.estep), float(np.ceil(e1 / self.estep) * self.estep))
        qp, rp = _gauss1(q, smooth), np.clip(_gauss1(r, smooth), 0, rmax)
        self.path = np.c_[qp, rp, self.energy_at(qp, rp)]

    def field(self, q, r):
        """(heights, support) of the estimator (see the module) at points (q, r) (any shape): the surface at any
        resolution."""
        qk, rk, ek, hq, hr, rmax, coef = self._fit
        Qf, Rf = np.asarray(q, float).reshape(-1), np.asarray(r, float).reshape(-1)
        E, sup = np.empty(len(Qf)), np.empty(len(Qf))
        lam = 0.6
        step = max(1, 2_000_000 // max(len(qk), 1))
        for a in range(0, len(Qf), step):
            qa, ra = Qf[a:a + step], Rf[a:a + step]
            dq = (qa[:, None] - qk[None]) / hq
            dr = (ra[:, None] - rk[None]) / hr
            w = np.exp(-0.5 * (dq * dq + dr * dr))
            ws = w.sum(1)
            rr = ra / rmax
            quad = np.c_[np.ones_like(qa), qa, rr, qa ** 2, rr ** 2, qa * rr] @ coef
            E[a:a + step] = (w @ ek + lam * quad) / (ws + lam)
            if self.zlim is not None:
                E[a:a + step] = np.clip(E[a:a + step], *self.zlim)
            sup[a:a + step] = ws / (ws + lam)
        shp = np.shape(q)
        return E.reshape(shp), sup.reshape(shp)

    # -------------------------------------------------------- the smooth surface: iso-energy bands
    def _bands(self, fine: int = 64, bands: int = 28, every: int = 4):
        """View-independent geometry of the smooth surface, made once: the fine grid's triangles cut along
        iso-energy levels and support levels (a linear field per triangle, so the cuts are the exact piecewise
        linear contours), as polygons with their band and ring; the iso-lines as segments."""
        got = getattr(self, "_bands_cache", None)
        if got is not None and got["key"] == (fine, bands, every):
            return got
        qs, rs = np.linspace(0, 1, fine), np.linspace(0, self.rmsd_max, fine)
        Qg, Rg = np.meshgrid(qs, rs, indexing="xy")
        Eg, Sg = self.field(Qg, Rg)
        shown = Sg >= self.trim
        e0, e1 = float(Eg[shown].min()), float(Eg[shown].max())
        lev = np.linspace(e0, e1, bands + 1)
        lev[0], lev[-1] = -np.inf, np.inf
        t0 = self.trim + 0.04
        ring = np.r_[self.trim, t0 + (0.75 - self.trim) * np.array([0.0, 1 / 3, 2 / 3, 1.0]), np.inf]
        ring[0] = -np.inf if self.trim <= 0 else self.trim
        mids = np.r_[0.0, 1 / 6, 0.5, 5 / 6, 1.0]
        alpha = 0.1 + 0.9 * mids * mids * (3 - 2 * mids)
        V4 = np.stack([Qg, Rg, Eg, Sg], -1)
        # the cells' two triangles (corners 00-01-11, 00-11-10)
        a, b, c, d = V4[:-1, :-1], V4[:-1, 1:], V4[1:, 1:], V4[1:, :-1]
        T = np.concatenate([np.stack([a, b, c], 2), np.stack([a, c, d], 2)], 0).reshape(-1, 3, 4)
        bi = np.digitize(T[..., 2], lev[1:-1])
        ri = np.digitize(T[..., 3], ring[1:-1])
        whole = (bi.min(1) == bi.max(1)) & (ri.min(1) == ri.max(1))
        if self.trim > 0:
            gone = (T[..., 3] < self.trim).all(1)
            whole &= ~((T[..., 3] < self.trim).any(1))
        else:
            gone = np.zeros(len(T), bool)
        polys, pb, pr = [P for P in T[whole, :, :3]], bi[whole, 0].tolist(), ri[whole, 0].tolist()
        for k in np.flatnonzero(~whole & ~gone).tolist():
            P = T[k]
            for bb in range(int(bi[k].min()), int(bi[k].max()) + 1):
                Pb = _clip(_clip(P, 2, lev[bb], True), 2, lev[bb + 1], False)
                if len(Pb) < 3:
                    continue
                lo_r = max(int(ri[k].min()), 0)
                for rr in range(lo_r, int(ri[k].max()) + 1):
                    Pr = _clip(_clip(Pb, 3, ring[rr], True), 3, ring[rr + 1], False)
                    if len(Pr) >= 3 and (self.trim <= 0 or rr >= 0):
                        polys.append(Pr[:, :3])
                        pb.append(bb)
                        pr.append(rr)
        n = np.array([len(P) for P in polys], int)
        V = np.concatenate(polys) if polys else np.zeros((0, 3))
        # iso-lines: per triangle, the segment where it crosses each inner level (where the run went)
        seg = []
        for L in lev[every:-1:every]:
            e = T[..., 2] - L
            s_ = np.sign(e)
            cross = (s_.min(1) < 0) & (s_.max(1) > 0) & (T[..., 3] >= max(self.trim, 0.0)).all(1)
            for k in np.flatnonzero(cross).tolist():
                P, ek = T[k], e[k]
                pts = []
                for i, j in ((0, 1), (1, 2), (2, 0)):
                    if (ek[i] < 0) != (ek[j] < 0):
                        u = ek[i] / (ek[i] - ek[j])
                        pts.append(P[i, :3] + (P[j, :3] - P[i, :3]) * u)
                if len(pts) == 2:
                    seg.append(np.r_[pts[0], pts[1]])
        got = dict(key=(fine, bands, every), V=V, n=n, start=np.r_[0, np.cumsum(n)[:-1]].astype(int),
                   band=np.array(pb, int), ring=np.array(pr, int), alpha=alpha, nb=bands,
                   levels=lev, seg=np.array(seg).reshape(-1, 6), grid=(Qg, Rg, Eg, Sg), view=None)
        self._bands_cache = got
        return got

    def _smooth(self, S, opacity, view, light=(-0.35, 0.65, 0.65), slabs: int = 7, low=SKY, high=VIOLET,
                lines: bool = True, line_color: str = SOFT):
        """The smooth surface: iso-energy bands as compound shapes per depth slab (back to front), each band one
        colour lit by its mean slope, the support's rings fading it smoothly towards where the run never went, the
        iso-lines over it. The shapes' outlines are cached per view (``view``: everything the projection depends
        on): a still camera costs only their drawing."""
        B = self._bands()
        if B["view"] is None or B["view"][0] != view:
            V = B["V"]
            px, py, d = S.proj(V[:, 0], V[:, 1], V[:, 2])
            st, n = B["start"], B["n"]
            depth = np.add.reduceat(d, st) / n if len(st) else np.zeros(0)
            lo, hi = (float(depth.min()), float(depth.max())) if len(depth) else (0.0, 1.0)
            slab = np.minimum(((depth - lo) / max(hi - lo, 1e-9) * slabs).astype(int), slabs - 1)
            XY = np.c_[px, py]
            parts = {}
            for k in range(len(n)):
                key = (int(slab[k]), int(B["band"][k]), int(B["ring"][k]))
                pts = XY[st[k]:st[k] + n[k]]
                parts.setdefault(key, []).append(("M%.2f,%.2f" + "L%.2f,%.2f" * (len(pts) - 1) + "Z")
                                                 % tuple(pts.ravel().tolist()))
            # lighting per band: the mean of its cells' (normal · light), the light turning with the camera
            Qg, Rg, Eg, Sg = B["grid"]
            Pn = S.norm(Qg, Rg, Eg)
            a_, b_ = Pn[1:, 1:] - Pn[:-1, :-1], Pn[:-1, 1:] - Pn[1:, :-1]
            N = np.cross(a_, b_)
            N /= np.maximum(np.linalg.norm(N, axis=-1, keepdims=True), 1e-12)
            N *= np.where(N @ S.D < 0, -1.0, 1.0)[..., None]
            L = light[0] * S.R + light[1] * S.U + light[2] * S.D
            L /= np.linalg.norm(L)
            lam = np.clip(N @ L, 0, 1).reshape(-1)
            Ec = 0.25 * (Eg[1:, 1:] + Eg[:-1, :-1] + Eg[:-1, 1:] + Eg[1:, :-1]).reshape(-1)
            cb = np.digitize(Ec, B["levels"][1:-1])
            cnt = np.bincount(cb, minlength=B["nb"])
            lam_b = np.bincount(cb, lam, minlength=B["nb"]) / np.maximum(cnt, 1)
            lam_b[cnt == 0] = float(lam.mean()) if len(lam) else 0.6
            sx_, sy_, sd = S.proj(B["seg"][:, 0], B["seg"][:, 1], B["seg"][:, 2])
            ex_, ey_, ed = S.proj(B["seg"][:, 3], B["seg"][:, 4], B["seg"][:, 5])
            sslab = np.minimum((((sd + ed) / 2 - lo) / max(hi - lo, 1e-9) * slabs).astype(int), slabs - 1)
            segs = {}
            for k in range(len(sx_)):
                segs.setdefault(int(np.clip(sslab[k], 0, slabs - 1)), []).append(
                    "M%.2f,%.2fL%.2f,%.2f" % (sx_[k], sy_[k], ex_[k], ey_[k]))
            bb = (float(px.min()), float(py.min()), float(px.max()), float(py.max())) if len(px) else (0, 0, 0, 0)
            B["view"] = (view, parts, lam_b, segs, bb)
        _, parts, lam_b, segs, bb = B["view"]
        c_lo, c_hi, bg, ln = _rgb([low, high, BG, line_color])
        top = c_hi + (bg - c_hi) * 0.45
        nb = B["nb"]
        t = (np.arange(nb) + 0.5) / nb
        base = np.where((t < 0.5)[:, None], c_lo + (c_hi - c_lo) * (t / 0.5)[:, None],
                        c_hi + (top - c_hi) * ((t - 0.5) / 0.5)[:, None])
        col = base * (0.42 + 0.58 * lam_b[:, None]) + 255 * 0.14 * lam_b[:, None] ** 12
        o = float(np.clip(opacity, 0, 1))
        alpha = B["alpha"]
        lcol = _hex((bg + (ln - bg) * 0.3 * o)[None])[0]
        s = _d.session()
        from .. import check as _check
        _check.add(_check.Item("shape", tuple(float(v) for v in bb), _d._origin()))
        for sl in range(slabs):
            keys = sorted(k for k in parts if k[0] == sl)
            for key in keys:
                _, b_, r_ = key
                c = bg + (col[b_] - bg) * alpha[max(r_, 0)] * o
                h = _hex(c[None])[0]
                P = parts[key]
                for i in range(0, len(P), 600):
                    s.queue("path.create", d="".join(P[i:i + 600]), closed=True,
                            appearance={"fill": h, "stroke": h, "width": 0.5, "cap": "round", "join": "round"})
            if lines and sl in segs:
                P = segs[sl]
                for i in range(0, len(P), 800):
                    s.queue("path.create", d="".join(P[i:i + 800]), closed=False,
                            appearance={"fill": None, "stroke": lcol, "width": 0.4, "cap": "round",
                                        "join": "round"})

    def energy_at(self, q, r) -> np.ndarray:
        """The surface's height at (q, r) (bilinear in the grid)."""
        q, r = np.atleast_1d(np.asarray(q, float)), np.atleast_1d(np.asarray(r, float))
        n, m = self.E.shape
        fx = np.clip(q, 0, 1) * (m - 1)
        fy = np.clip(r / self.rmsd_max, 0, 1) * (n - 1)
        i, j = np.minimum(fy.astype(int), n - 2), np.minimum(fx.astype(int), m - 2)
        ty, tx = fy - i, fx - j
        E = self.E
        return (E[i, j] * (1 - tx) * (1 - ty) + E[i, j + 1] * tx * (1 - ty) + E[i + 1, j] * (1 - tx) * ty
                + E[i + 1, j + 1] * tx * ty)

    def scene(self, x, y, W, H, az=-120.0, el=28.0, zoom=1.0, shift=(0.0, 0.0), res: float = 0.6, margin=40):
        """The :func:`~splinx.three.ThreeDAxes` the surface is drawn on (its z-buffer filled at ``res``)."""
        from ..three import Camera, ThreeDAxes
        S = ThreeDAxes(W, H, x_range=(0, 1, 0.25), y_range=(0, self.rmsd_max, _nice(0, self.rmsd_max)),
                       z_range=(*self.elim, self.estep), unit_aspect=False, aspect=(1.0, 1.0, 0.8),
                       camera=Camera(az, el, zoom, tuple(shift)), ox=x, oy=y, res=res, margin=margin)
        sx_, sy_, d = S.proj_local(self.Q, self.R, np.where(self.support >= self.trim, self.E, np.nan))
        S._opaque(*S._grid_arrays(sx_, sy_, d, np.zeros(self.Q.shape + (3,))))
        return S

    def _cells(self, S, opacity, light=(-0.35, 0.65, 0.65), slabs: int = 7, low=SKY, high=VIOLET):
        """The surface's cells as compound shapes, back to front."""
        Pn = S.norm(self.Q, self.R, self.E)
        sx_, sy_, d = S.proj(self.Q, self.R, self.E)
        a, b = Pn[1:, 1:] - Pn[:-1, :-1], Pn[:-1, 1:] - Pn[1:, :-1]
        N = np.cross(a, b)
        N /= np.maximum(np.linalg.norm(N, axis=-1, keepdims=True), 1e-12)
        N *= np.where(N @ S.D < 0, -1.0, 1.0)[..., None]
        L = light[0] * S.R + light[1] * S.U + light[2] * S.D
        L /= np.linalg.norm(L)
        lam = np.clip(N @ L, 0, 1)
        Ec = 0.25 * (self.E[1:, 1:] + self.E[:-1, :-1] + self.E[:-1, 1:] + self.E[1:, :-1])
        sup = 0.25 * (self.support[1:, 1:] + self.support[:-1, :-1] + self.support[:-1, 1:] + self.support[1:, :-1])
        t = np.clip((Ec - self.elim[0]) / (self.elim[1] - self.elim[0]), 0, 1)[..., None]
        c_lo, c_hi, bg = _rgb([low, high, BG])
        top = c_hi + (bg - c_hi) * 0.45
        base = np.where(t < 0.5, c_lo + (c_hi - c_lo) * (t / 0.5), c_hi + (top - c_hi) * ((t - 0.5) / 0.5))
        col = base * (0.42 + 0.58 * lam[..., None]) + 255 * 0.14 * lam[..., None] ** 12
        # towards the unsampled: faded out, over a wide margin (blurred, smoothstep): small steps from cell to cell
        sb = sup.copy()
        sb[1:-1, 1:-1] = (sup[:-2, :-2] + sup[:-2, 1:-1] + sup[:-2, 2:] + sup[1:-1, :-2] + 2 * sup[1:-1, 1:-1]
                          + sup[1:-1, 2:] + sup[2:, :-2] + sup[2:, 1:-1] + sup[2:, 2:]) / 10.0
        fade = np.clip((sb - self.trim - 0.04) / max(0.75 - self.trim, 1e-6), 0, 1)
        fade = fade * fade * (3 - 2 * fade)
        col = bg + (col - bg) * (0.1 + 0.9 * fade[..., None])
        col = bg + (col - bg) * float(np.clip(opacity, 0, 1))  # faded as a colour: opaque cells, no seams
        col = np.clip(np.round(col / 14) * 14, 0, 255).reshape(-1, 3)
        hexes = np.array(_hex(col))
        # the cells' corners on screen, grown 0.4 pt from their centres (no hairlines between them)
        n, m = self.Q.shape
        X = np.stack([sx_[:-1, :-1], sx_[:-1, 1:], sx_[1:, 1:], sx_[1:, :-1]], -1).reshape(-1, 4)
        Y = np.stack([sy_[:-1, :-1], sy_[:-1, 1:], sy_[1:, 1:], sy_[1:, :-1]], -1).reshape(-1, 4)
        cx, cy = X.mean(1, keepdims=True), Y.mean(1, keepdims=True)
        dx, dy = X - cx, Y - cy
        ln = np.maximum(np.hypot(dx, dy), 1e-9)
        X, Y = X + 0.4 * dx / ln, Y + 0.4 * dy / ln
        depth = 0.25 * (d[:-1, :-1] + d[:-1, 1:] + d[1:, 1:] + d[1:, :-1]).reshape(-1)
        Q = np.stack([X[:, 0], Y[:, 0], X[:, 1], Y[:, 1], X[:, 2], Y[:, 2], X[:, 3], Y[:, 3]], 1)
        from .world import _quad_d
        ds = np.array(_quad_d(Q), dtype=object)
        lo, hi = float(depth.min()), float(depth.max())
        slab = np.minimum(((depth - lo) / max(hi - lo, 1e-9) * slabs).astype(int), slabs - 1)
        slab[(sup < self.trim).reshape(-1)] = -1  # where the run never went: no surface
        bb = (float(X.min()), float(Y.min()), float(X.max()), float(Y.max()))
        from .world import _path
        for s in range(slabs):  # far (small depth) first
            sel = np.flatnonzero(slab == s)
            if not len(sel):
                continue
            for h in np.unique(hexes[sel]):
                pick = sel[hexes[sel] == h]
                _path(list(ds[pick]), h, 1.0, bb)

    def draw(self, x: float, y: float, W: float, H: float, k: float, az: float = -120.0, el: float = 28.0,
             zoom: float = 1.0, shift=(0.0, 0.0), opacity: float = 1.0, axes: bool = True, mesh: bool = True,
             path: bool = True, ball: bool = True, font: str | None = None, size: float = 8.5,
             labels=None, color: str = SKY,
             glow: float = 1.0, style: str = "smooth", margin: float = 40.0):
        """The surface in the panel (x, y, W, H) seen from (``az``, ``el``, ``zoom``), at frame ``k``: its axes
        (``labels``), faint grid lines (``mesh``), the run's path (bright up to now, faint after) and the state now
        as a glowing ball (``glow``: its halo's strength, e.g. a flash on lock-in). ``opacity`` 0–1. ``style``
        "smooth" (iso-energy bands with smooth contours, a smooth fade to the unsampled, iso-lines as the mesh) or
        "cells" (the grid's cells shaded one by one); ``margin`` (pt) kept free around the axes inside the panel
        (smaller for an inset). Returns the ball's (x, y) on the panel."""
        if style not in ("smooth", "cells"):
            raise ValueError(f'style is "smooth" or "cells", not {style!r}')
        if labels is None:
            f = self.folding
            unit = getattr(f, "energy_unit", "ε")
            name = getattr(f, "energy_label", "energy")
            labels = ("Q  (native contacts)", "RMSD to native  (Å)", f"{name}  ({unit})" if unit else name)
        S = self.scene(x, y, W, H, az, el, zoom, shift, margin=margin)
        o = float(opacity)
        if o <= 0.004:
            return None
        soft = _hex(_rgb([BG])[0] + (_rgb([SOFT])[0] - _rgb([BG])[0]) * 0.35 * o)[0]
        if style == "smooth":
            self._smooth(S, o, (round(x, 2), round(y, 2), round(W, 2), round(H, 2), round(az, 3), round(el, 3),
                                round(zoom, 4), tuple(round(v, 2) for v in shift), round(margin, 2)), lines=mesh)
        else:
            self._cells(S, o)
        if mesh and style == "cells":
            n, m = self.Q.shape
            step = max(n // 6, 1)
            on = self.support >= self.trim
            curves = []
            for sl in [np.s_[i, :] for i in range(0, n, step)] + [np.s_[:, j] for j in range(0, m, step)]:
                q, r, e, ok = self.Q[sl], self.R[sl], self.E[sl], on[sl]
                edges = np.flatnonzero(np.diff(np.r_[0, ok.astype(int), 0]))
                for a_, b_ in zip(edges[::2], edges[1::2]):  # the stretches over the surface
                    if b_ - a_ >= 2:
                        curves.append((q[a_:b_], r[a_:b_], e[a_:b_]))
            if curves:
                S.lines(curves, soft, 0.35, eps=0.03)
        if axes:
            txt = _Plain(font)
            txt.opacity = 100 * o
            ink = _hex(_rgb([BG])[0] + (_rgb([INK])[0] - _rgb([BG])[0]) * 0.85 * o)[0]
            grid = _hex(_rgb([BG])[0] + (_rgb([SOFT])[0] - _rgb([BG])[0]) * 0.3 * o)[0]
            kw = dict(origin=(0.0, 0.0, self.elim[0]), color=ink, size=size, label_size=size + 0.5,
                      fmt=lambda v: f"{v:g}", text=txt, exclude_origin=False)
            # the lines where the surface doesn't hide them; then the numbers and names: faint where they lie over
            # the surface on screen (an axis running under it), as they are elsewhere
            S.axes(numbers=False, labels=("", "", ""), grid_color=grid, width=0.6, tip=5.0, tip_width=3.6, **kw)
            zb, r = S.zb, S.res

            def over(px, py):
                h, w_ = zb.shape
                i, j = int((py - S.oy) * r), int((px - S.ox) * r)
                win = zb[max(i - 2, 0):min(i + 3, h), max(j - 2, 0):min(j + 3, w_)]
                return bool(win.size) and bool(np.isfinite(win).any())

            txt.over = over
            S.axes(labels=labels, width=0.0, tips=False, tick=0.0, hidden=False, **kw)
        F = len(self.path)
        k = float(np.clip(k, 0, F - 1))
        lift = 0.012 * (self.elim[1] - self.elim[0])
        P = self.path
        if path:
            S.lines([(P[:, 0], P[:, 1], P[:, 2] + lift)], soft, 0.6, eps=0.03)
            m = int(np.floor(k)) + 1
            now = self.at(k)
            seg = np.r_[P[:m], [now]]
            col = _hex(_rgb([BG])[0] + (_rgb([color])[0] - _rgb([BG])[0]) * o)[0]
            S.lines([(seg[:, 0], seg[:, 1], seg[:, 2] + lift)], col, 1.5, eps=0.03)
        if not ball:
            return None
        now = self.at(k)
        bx, by, _ = S.proj(now[0], now[1], now[2] + 2 * lift)
        vis = bool(S.visible(now[0], now[1], now[2] + 2 * lift, eps=0.05)[0])
        a = o * (1.0 if vis else 0.35)
        g = float(np.clip(glow, 0, 3))
        for rr, op in ((13 * (0.8 + 0.2 * g), 0.07 * g), (8 * (0.8 + 0.2 * g), 0.16 * g), (5.2, 0.35)):
            _d.circle(float(bx), float(by), rr, fill=LILAC, stroke=None, opacity=round(100 * a * min(op, 1), 1))
        _d.circle(float(bx), float(by), 3.4, fill=INK, stroke=None, opacity=round(100 * a, 1))
        return float(bx), float(by)

    def at(self, k: float) -> np.ndarray:
        r"""The point $(Q, \mathrm{RMSD}, E)$ on the surface at the fractional frame $k$."""
        F = len(self.path)
        k = float(np.clip(k, 0, F - 1))
        i = min(int(np.floor(k)), max(F - 2, 0))
        t = k - i
        return self.path[i] + (self.path[min(i + 1, F - 1)] - self.path[i]) * t
