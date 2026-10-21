"""The cartoon of a protein (the textbook picture of its fold): the backbone as a smooth spline through the Cα atoms,
helices as flat ribbons, strands as broad arrows pointing from N to C, everything else as a thin tube::

    p = chem.protein("1UBQ")
    p.draw(20, 20, 400, camera=sx.Camera(-60, 20), color="rainbow")     # chain, ss, rainbow, or f(residue) → colour
    w = chem.World(); it = w.add(p, color="ss", ligands=True, sticks="byres (protein and within 4.5 of ligand)")
    it.upto = 40.5                                                      # grown from the N terminus to residue 40

The spline is a Catmull–Rom curve through the Cα atoms (in strands through the Cα's neighbour averages, which
irons out the pleat). Its ribbons are oriented by guide vectors from each residue's carbonyl (C → O) made
perpendicular to the curve, each turned over when it points against the previous one, so a ribbon never makes a
half twist between residues: in a helix the broad face looks outwards from the axis, in a sheet the ribbon lies in
the sheet's plane (the C=O groups point across to the neighbouring strands). Cross-sections change smoothly between
elements; a strand's last residue is an arrowhead. 3₁₀ helices are drawn as helices; ``helix="tube"`` draws helices
as round tubes.

Drawing (vector, every export): the ribbon is a closed triangle mesh, one piece per residue. Per frame its triangles
facing away are dropped, the rest are cut along the light (N·L) into a few nested bands, and each band of each
piece is outlined into one subpath; pieces are depth-sorted (with ligands and side chains in a World) and pieces
that do not overlap on screen share their compound shapes, so a frame is a few shapes per group of pieces, not per
triangle. Fewer spline samples are used when the protein is small on screen.
"""
from __future__ import annotations

import numpy as np

from ..three.iso import boundary, clip
from .render import _hex, _rgb

__all__ = ["CARTOON_COLORS", "ProteinItem", "cartoon_colors"]

SKY, CORNFLOWER, VIOLET, LAV, PERI, PALE, FROST, ICE = ("#1EAAF3", "#5D9CEC", "#6B67EE", "#9A93F5", "#9C9AE8",
                                                        "#C9C6FF", "#ECE9FF", "#BFDCEA")
CARTOON_COLORS = {"H": SKY, "G": SKY, "E": VIOLET, "C": PALE}  # colour by secondary structure
CHAIN_COLORS = (SKY, LAV, CORNFLOWER, PALE, VIOLET, ICE)
RAINBOW = (SKY, CORNFLOWER, VIOLET, LAV)  # N → C: blues to violet

# half widths and half thicknesses (Å) of the cross-sections, and their squareness (superellipse power: 1 an
# ellipse, small a rounded rectangle)
_HELIX = (1.3, 0.28, 1.0)
_STRAND = (1.15, 0.3, 0.45)
_ARROW = 1.9  # half width at an arrowhead's base
_COIL = (0.3, 0.3, 1.0)
_TUBE = (0.62, 0.62, 1.0)  # helix="tube"
_SEAM = 0.04  # residues by which neighbouring pieces overlap (no hairline between them)

_LIGHT = (-0.45, 0.6, 0.65)  # towards the light in the eye's frame (right, up, towards): upper left, in front
_BANDS = ((0.42, 0.17), (0.7, 0.2), (0.88, 0.26))  # (N·L above, ink opacity) highlight bands
_SHADE = (-0.05, 0.42)  # (N·L below, opacity of the background colour) the shadow side
_RIM = (0.22, 0.5)  # (facing below, opacity of the background colour): a dark rim along the outline


def cartoon_colors(p, color="ss") -> np.ndarray:
    """(n_residues, 3) RGB of the residues: ``color`` "ss" (helix blue, strand lavender, coil pale; a dict
    {"H": …, "E": …, "C": …} overrides), "chain", "rainbow" (N → C, blues to violet, over each chain), one
    colour for all, or a function of the residue index (``p.res_num[k]``, ``p.ss[k]`` …) giving a colour."""
    n = len(p)
    if callable(color):
        return _rgb([color(k) for k in range(n)])
    if isinstance(color, dict) or color == "ss":
        tab = dict(CARTOON_COLORS)
        if isinstance(color, dict):
            tab.update(color)
        return _rgb([tab.get(s, tab["C"]) for s in p.ss.tolist()])
    if color == "chain":
        ch = list(dict.fromkeys(p.res_chain.tolist()))
        return _rgb([CHAIN_COLORS[ch.index(c) % len(CHAIN_COLORS)] for c in p.res_chain.tolist()])
    if color == "rainbow":
        out = np.zeros((n, 3))
        stops = _rgb(list(RAINBOW))
        for c in dict.fromkeys(p.res_chain.tolist()):
            idx = np.flatnonzero(p.res_chain == c)
            s = np.linspace(0, 1, len(idx)) * (len(stops) - 1)
            i = np.minimum(s.astype(int), len(stops) - 2)
            f = (s - i)[:, None]
            out[idx] = stops[i] * (1 - f) + stops[i + 1] * f
        return out
    if isinstance(color, str):
        return np.repeat(_rgb([color]), n, 0)
    raise ValueError(f'color is "ss", "chain", "rainbow", a colour, a dict or a function, not {color!r}')


# ---------------------------------------------------------------- geometry
def _catmull(P, t):
    """Positions and derivatives of the Catmull–Rom curve through P (R, 3) at parameters t (residue units)."""
    R = len(P)
    Q = np.vstack([2 * P[0] - P[1], P, 2 * P[-1] - P[-2]])
    i = np.clip(np.floor(t).astype(int), 0, R - 2)
    f = (t - i)[:, None]
    p0, p1, p2, p3 = Q[i], Q[i + 1], Q[i + 2], Q[i + 3]
    a, b, c = p2 - p0, 2 * p0 - 5 * p1 + 4 * p2 - p3, -p0 + 3 * p1 - 3 * p2 + p3
    return 0.5 * (2 * p1 + a * f + b * f * f + c * f ** 3), 0.5 * (a + 2 * b * f + 3 * c * f * f)


def _unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def _smooth(f):
    return f * f * (3 - 2 * f)


class Ribbon:
    """The cartoon mesh of a protein at one level of detail: ``S`` spline samples per residue, ``K`` points around
    a cross-section. Vertices ``V`` / normals ``N`` (protein coordinates), triangles ``F``, the open edges ``B``,
    per vertex its residue parameter ``vt`` and piece (``vp``); per piece its residue ``res`` and ``centre``;
    per sample ``width_dirs`` (the ribbon's broad direction) at ``width_t``."""

    def __init__(self, p, S: int = 8, K: int = 12, helix: str = "ribbon", chunk: int = 1, colors=None):
        self.S, self.K = S, K
        Vs, Ns, Fs, vts, vps, Ws, wts = [], [], [], [], [], [], []
        res, cen = [], []
        nv = 0
        ang = 2 * np.pi * np.arange(K) / K
        cs, sn = np.cos(ang), np.sin(ang)
        for a, b in p.segments:
            R = b - a
            if R < 2:
                continue
            ss = np.array([("H" if c == "G" else c) for c in p.ss[a:b].tolist()])
            ss = _clean(ss)
            CA = p.ca[a:b]
            ctrl = CA.copy()
            st = ss == "E"
            inner = np.flatnonzero(st[1:-1]) + 1
            ctrl[inner] = (CA[inner - 1] + 2 * CA[inner] + CA[inner + 1]) / 4
            # guides: C → O, perpendicular to the curve, turned to agree with the previous one
            Cc, Oo = p._bb["C"][a:b], p._bb["O"][a:b]
            G = np.where(((Cc >= 0) & (Oo >= 0))[:, None], p.coords[Oo] - p.coords[Cc], 0.0)
            _, D0 = _catmull(ctrl, np.arange(R, dtype=float))
            T0 = _unit(D0)
            G = G - (G * T0).sum(1, keepdims=True) * T0
            bad = np.linalg.norm(G, axis=1) < 1e-6
            if bad.any():  # no carbonyl: any perpendicular
                alt = np.cross(T0, [0.31, 0.52, 0.79])
                G[bad] = alt[bad]
            G = _unit(G)
            for k in range(1, R):
                if G[k] @ G[k - 1] < 0:
                    G[k] = -G[k]
            # cross-section per residue (half width, half thickness, power)
            prof = np.array([_TUBE if (helix == "tube" and s == "H") else _HELIX if s == "H" else
                             _STRAND if s == "E" else _COIL for s in ss.tolist()], float)
            arrows = [k for k in range(R) if st[k] and (k == R - 1 or not st[k + 1])]
            for k, k1 in _chunks(R, chunk, arrows, None if colors is None else colors[a:b]):
                # one piece per residue (or a few when small on screen): t from k − ½ to k1 + ½, clamped at the ends
                t0, t1 = max(k - 0.5 - _SEAM, 0.0), min(k1 + 0.5 + _SEAM, R - 1.0)
                n_s = max(int(round(S * (t1 - t0))), 1)
                t = np.linspace(t0, t1, n_s + 1)
                mode = np.zeros(len(t), int)  # 0 the profile's normals, −1 / +1 facing back / forward (caps)
                pre = np.zeros(len(t), bool)
                if k in arrows and k > 0 and t0 > 0:  # the arrowhead's base: a shoulder facing back
                    t = np.r_[t0, t0, t]
                    mode = np.r_[-1, -1, mode]
                    pre = np.r_[True, False, pre]
                if k == 0:  # caps at the segment's ends
                    t = np.r_[t[0], t[0], t]
                    mode = np.r_[-1, -1, mode]
                    pre = np.r_[False, False, pre]
                    first_cap = True
                else:
                    first_cap = False
                if k1 == R - 1:
                    t = np.r_[t, t[-1], t[-1]]
                    mode = np.r_[mode, 1, 1]
                    pre = np.r_[pre, False, False]
                C, D = _catmull(ctrl, t)
                T = _unit(D)
                i = np.clip(np.floor(t).astype(int), 0, R - 2)
                f = (t - i)[:, None]
                Bv = G[i] * (1 - f) + G[i + 1] * f
                Bv = _unit(Bv - (Bv * T).sum(1, keepdims=True) * T)
                Nv = np.cross(T, Bv)
                pr = prof[i] + (prof[i + 1] - prof[i]) * _smooth(f)
                for e in arrows:  # the arrowhead: from the base (e − ½) to the tip (e + ½), down to a coil
                    lo, hi = max(e - 0.5, 0.0), min(e + 0.5, R - 1.0)
                    m = ((k == e) | (k == e + 1)) & (t <= e + 1.0)
                    if not m.any() or hi <= lo:
                        continue
                    g = np.clip((t[m] - lo) / (hi - lo), 0, 1)
                    w = _ARROW + (_COIL[0] - _ARROW) * g
                    w = np.where(t[m] > hi + 1e-9, _COIL[0], w)
                    th = np.where(t[m] > hi + 1e-9, _COIL[1], _STRAND[1] + (_COIL[1] - _STRAND[1]) * g ** 3)
                    pw = np.where(t[m] > hi + 1e-9, 1.0, _STRAND[2])
                    pr[m] = np.c_[w, th, pw]
                    if pre.any():
                        pr[pre & m] = _STRAND
                if first_cap:
                    pr[0] = 0.0
                    pr[0, 2] = 1.0
                if k1 == R - 1:
                    pr[-1] = 0.0
                    pr[-1, 2] = 1.0
                hw, hh, pw = pr[:, 0:1], pr[:, 1:2], pr[:, 2:3]
                c_, s_ = cs[None], sn[None]
                x = hw * np.sign(c_) * np.abs(c_) ** pw
                y = hh * np.sign(s_) * np.abs(s_) ** pw
                nx = np.sign(c_) * np.abs(c_) ** (2 - pw) / np.maximum(hw, 1e-3)
                ny = np.sign(s_) * np.abs(s_) ** (2 - pw) / np.maximum(hh, 1e-3)
                P = C[:, None] + Bv[:, None] * x[..., None] + Nv[:, None] * y[..., None]
                Nn = _unit(Bv[:, None] * nx[..., None] + Nv[:, None] * ny[..., None])
                cap = mode != 0
                if cap.any():
                    Nn[cap] = (T[cap] * mode[cap, None])[:, None, :]
                M = len(t)
                r = np.arange(M - 1)[:, None]
                q = np.arange(K)[None]
                v00 = nv + r * K + q
                v01 = nv + r * K + (q + 1) % K
                v10 = v00 + K
                v11 = v01 + K
                F = np.concatenate([np.stack([v00, v11, v10], -1).reshape(-1, 3),
                                    np.stack([v00, v01, v11], -1).reshape(-1, 3)])
                Vs.append(P.reshape(-1, 3))
                Ns.append(Nn.reshape(-1, 3))
                Fs.append(F)
                vts.append(np.repeat(t + a, K))
                Ws.append(Bv)
                wts.append(t + a)
                vps.append(np.full(M * K, len(res)))
                res.append(a + k)
                cen.append(C.mean(0))
                nv += M * K
        if not Vs:  # no chain of two or more residues: nothing to draw
            Vs, Ns, Fs, vts, vps, Ws, wts = [np.zeros((0, 3))], [np.zeros((0, 3))], [np.zeros((0, 3), int)], \
                [np.zeros(0)], [np.zeros(0, int)], [np.zeros((0, 3))], [np.zeros(0)]
            cen = np.zeros((0, 3))
        self.V, self.N = np.vstack(Vs), np.vstack(Ns)
        F = np.vstack(Fs)
        F = F[_area(self.V, F) > 1e-10]
        # orientation: the triangles' turn agreeing with the normals (outwards)
        g = np.cross(self.V[F[:, 1]] - self.V[F[:, 0]], self.V[F[:, 2]] - self.V[F[:, 0]])
        if np.sum((g * self.N[F].mean(1)).sum(1)) < 0:
            F = F[:, [0, 2, 1]]
        self.F = F
        self.B = boundary(F, len(self.V))
        self.vt, self.vp = np.concatenate(vts), np.concatenate(vps)
        self.width_dirs, self.width_t = np.vstack(Ws), np.concatenate(wts)  # per sample: the ribbon's broad way
        self.res, self.centre = np.array(res, int), np.array(cen)
        self.seg = np.zeros(len(res), int)
        for j, (a, b) in enumerate(p.segments):
            self.seg[(self.res >= a) & (self.res < b)] = j


def _drop(F, B, keep, n):
    """(F[keep], its boundary) from F and its boundary B: the dropped triangles' edges shared with kept ones join the
    boundary, their own boundary edges leave it."""
    gone = F[~keep]
    h = gone[:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2).astype(np.int64)
    nn = np.int64(n)
    hk = h[:, 0] * nn + h[:, 1]
    rk = h[:, 1] * nn + h[:, 0]
    bk = B[:, 0] * nn + B[:, 1]
    was_b = np.isin(hk, bk)
    add = h[~was_b & ~np.isin(rk, hk)][:, ::-1]
    return F[keep], np.concatenate([B[~np.isin(bk, hk)], add])


def _chunks(R: int, chunk: int, arrows, colors):
    """[(first, last)] residues of the pieces of a segment of R residues: ``chunk`` residues each at most, a new
    piece at every arrowhead and wherever the colour changes (more than a shade)."""
    out, k0 = [], 0
    arrows = set(arrows)
    for k in range(1, R):
        new = k - k0 >= chunk or k in arrows
        if not new and colors is not None:
            new = float(np.abs(colors[k] - colors[k0]).max()) > 14.0
        if new:
            out.append((k0, k - 1))
            k0 = k
    out.append((k0, R - 1))
    return out


def _area(V, F):
    return np.linalg.norm(np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]), axis=1)


def _clean(ss):
    """Elements too short to draw as such become coil: helices under 3 residues, strands under 2."""
    out = ss.copy()
    k, R = 0, len(ss)
    while k < R:
        j = k
        while j + 1 < R and ss[j + 1] == ss[k]:
            j += 1
        if (ss[k] == "H" and j - k + 1 < 3) or (ss[k] == "E" and j - k + 1 < 2):
            out[k:j + 1] = "C"
        k = j + 1
    return out


# ---------------------------------------------------------------- loops of a clipped region, per piece
def _loops(A, B, xy_cols=(0, 1), pid_col=5, tol: float = 1.0, min_area: float = 1.0, eps: float = 0.25):
    """{piece: [subpath strings]} of the outline of the region whose boundary edges are B (as clip gives them)."""
    from ..three.iso import outline
    order, starts = outline(None, len(A), B)
    if not len(order):
        return {}
    P = A[order][:, list(xy_cols)]
    pid = A[order[starts], pid_col].round().astype(int)
    ends = np.r_[starts[1:], len(order)]
    nxt = np.arange(len(P)) + 1
    nxt[ends - 1] = starts
    cr = P[:, 0] * P[nxt, 1] - P[nxt, 0] * P[:, 1]
    area = 0.5 * np.abs(np.add.reduceat(cr, starts))
    seg = np.r_[0.0, np.hypot(*np.diff(P, axis=0).T)]
    seg[starts] = 0.0
    cum = np.cumsum(seg)
    cum -= np.repeat(cum[starts], ends - starts)
    step = np.floor(cum / tol)
    keep = np.r_[True, step[1:] != step[:-1]]
    keep[starts] = True
    lab = np.repeat(np.arange(len(starts)), ends - starts)
    for parity in (1, 0, 1):  # points (every other one) within eps pt of the line through their kept neighbours
        idx = np.flatnonzero(keep)
        if len(idx) < 8:
            break
        li = lab[idx]
        first = np.r_[True, li[1:] != li[:-1]]
        last = np.r_[li[1:] != li[:-1], True]
        prv = np.r_[idx[-1], idx[:-1]]
        nxt_ = np.r_[idx[1:], idx[0]]
        prv[first] = idx[last]  # around each loop
        nxt_[last] = idx[first]
        a, b, c = P[prv], P[idx], P[nxt_]
        d = b - a
        e = c - a
        L = np.hypot(e[:, 0], e[:, 1])
        dev = np.abs(d[:, 0] * e[:, 1] - d[:, 1] * e[:, 0]) / np.maximum(L, 1e-9)
        pos = np.arange(len(idx)) - np.maximum.accumulate(np.where(first, np.arange(len(idx)), 0))
        drop = (dev < eps) & (pos % 2 == parity) & ~first & ~last & (L < 40.0)
        keep[idx[drop]] = False
    flat = P[keep].ravel().tolist()
    cnt = np.add.reduceat(keep.astype(np.int64), starts).tolist()
    out: dict = {}
    o = 0
    for c, a, q in zip(cnt, area.tolist(), pid.tolist()):
        if a >= min_area and c >= 3:
            out.setdefault(q, []).append("M" + (("%.1f,%.1fL" * c) % tuple(flat[o:o + 2 * c]))[:-1] + "Z")
        o += 2 * c
    return out


# ---------------------------------------------------------------- in a World
class ProteinItem:
    """A :class:`~splinx.chem.Protein` in a :class:`~splinx.chem.World` (``world.add(p)``): its cartoon, depth-sorted
    with the atoms of its ligands and side chains (``ligand_items``, ``stick_items``: World items that follow it).
    Change ``at``, ``turn`` (about ``pivot``), ``scale``, ``opacity`` per frame like an item; ``upto``: the cartoon
    grown from the N terminus to this residue (an index, fractional: a part of it; None: all); ``colors`` (n, 3)
    RGB per residue; ``detail`` "auto" (fewer samples when small on screen) or "full"."""

    def __init__(self, p, at=(0.0, 0.0, 0.0), turn=None, scale=1.0, opacity=1.0, color="ss", helix="ribbon",
                 detail="auto", highlight=None, highlight_color=FROST):
        self.protein = p
        self.at = np.asarray(at, float)
        self.turn = np.eye(3) if turn is None else np.asarray(turn, float)
        self.scale, self.opacity, self.detail, self.helix = float(scale), float(opacity), detail, helix
        self.pivot = p.ca.mean(0) if len(p) else p.coords.mean(0)
        self.vis = 1.0
        self.colors = cartoon_colors(p, color)
        if highlight is not None:
            r = p.residues_of(highlight) if isinstance(highlight, str) else np.asarray(highlight, int).reshape(-1)
            self.colors[r] = _rgb([highlight_color])[0]
        self.upto = None
        self.ligand_items, self.stick_items = [], []
        self._lod: dict = {}
        self.last_pieces = 0

    def followers(self):
        return self.ligand_items + self.stick_items

    def sync(self):
        """Move the ligands and side chains with the cartoon."""
        for it in self.followers():
            it.at, it.turn, it.scale, it.pivot = self.at, self.turn, self.scale, self.pivot
            it.vis = self.vis * getattr(it, "share", 1.0)

    def transform(self):
        """(R, t, s): world = local @ R.T × s + t."""
        R, s = self.turn, self.scale
        return R, self.pivot * s + self.at - (self.pivot @ R.T) * s, s

    def ribbon(self, k: float) -> Ribbon:
        """The mesh for ``k`` pt per Å on screen."""
        if self.detail == "full":
            S, K, n = 8, 12, 1
        else:  # samples about 6 pt apart; a piece a residue, or more when a residue is under 8 pt
            S = int(np.clip(round(3.8 * k / 6.0), 2, 8))
            K = 12 if k * 1.3 > 14 else 8
            n = int(np.clip(8.0 // max(3.8 * k, 1e-9), 1, 6))
            if 3.8 * k < 24.0:  # a big protein not seen close: about 1500 pieces at most
                n = int(np.clip(max(n, -(-len(self.protein) // 1500)), 1, 6))
        key = (S, K, n)
        rb = self._lod.get(key)
        if rb is None:
            rb = self._lod[key] = Ribbon(self.protein, S, K, self.helix, n, self.colors)
        return rb

    def pieces(self, world, proj, eye) -> list:
        """The entries (depth, 4, piece) of the cartoon this frame."""
        op = self.opacity * self.vis
        if op <= 0.004 or not len(self.protein):
            return []
        R, t, sc = self.transform()
        c = self.pivot * sc + self.at
        _, _, _, kc, ec = proj(c[None])
        if ec[0] <= 0.2 * world.near:
            return []
        rb = self.ribbon(float(kc[0]) * sc)
        if not len(rb.F):
            return []
        V = rb.V @ R.T * sc + t
        N = rb.N @ R.T
        ax, ay, w, kf, e = proj(V)
        Re, Ue, De = eye.axes()
        E = eye.position()
        if E is None:
            f = N @ De
        else:
            f = np.einsum("ij,ij->i", N, _unit(E - V))
        L = _unit(_LIGHT[0] * Re + _LIGHT[1] * Ue + _LIGHT[2] * De)
        lt = N @ L
        A = np.c_[ax, ay, w, f, lt, rb.vp, -lt, np.minimum(e, 1e9), -f]
        F, B = rb.F, rb.B
        if self.upto is not None:  # grown so far: the part with t ≤ upto
            A = np.c_[A, self.upto - rb.vt]
            A, F, B = clip(F, A, 9, 0.0, B)
            if not len(F):
                return []
        A1, F1, B1 = clip(F, A, 3, 0.0, B)
        if not len(F1):
            return []
        a, b, cc = A1[F1[:, 0], :2], A1[F1[:, 1], :2], A1[F1[:, 2], :2]
        ar = (b[:, 0] - a[:, 0]) * (cc[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (cc[:, 0] - a[:, 0])
        ok = ar * np.sign(ar.sum()) >= 0
        near = A1[:, 7] > 0.2 * world.near
        if not near.all():
            ok &= near[F1].all(1)
        if not ok.all():  # folds turned over on screen would cancel their neighbours' cover
            F1, B1 = _drop(F1, B1, ok, len(A1))
        base = _loops(A1, B1)
        bands = []
        Ak, Fk, Bk = A1, F1, B1
        crowd = len(rb.res) > 1200 and 3.8 * kc[0] * sc < 24.0  # many small pieces: one band, no rim
        for thr, _ in (_BANDS[1:2] if crowd else _BANDS):
            Ak, Fk, Bk = clip(Fk, Ak, 4, thr, Bk)
            if not len(Fk):
                break
            bands.append(_loops(Ak, Bk))
        As, Fs, Bs = clip(F1, A1, 6, -_SHADE[0], B1)
        shade = _loops(As, Bs) if len(Fs) else {}
        Ar, Fr, Br = clip(F1, A1, 8, -_RIM[0], B1) if not crowd else (A1, F1[:0], B1[:0])
        rim = _loops(Ar, Br) if len(Fr) else {}
        # per piece: depth, box, colour
        pid = np.array(sorted(base), int)
        if not len(pid):
            return []
        pw_ = proj(rb.centre[pid] @ R.T * sc + t)[2]
        mn = np.full((len(rb.res), 2), np.inf)
        mx = np.full((len(rb.res), 2), -np.inf)
        vp = A1[:, 5].round().astype(int)
        np.minimum.at(mn, vp, A1[:, :2])
        np.maximum.at(mx, vp, A1[:, :2])
        fog = world._fog(pw_)
        from .world import _fogged
        cols = _hex(_fogged(self.colors[rb.res[pid]], fog, world.bg))
        out = []
        for j, q in enumerate(pid.tolist()):
            out.append((float(pw_[j]), 4, dict(
                item=self, pid=q, seg=int(rb.seg[q]), box=(*mn[q], *mx[q]), color=cols[j], op=op,
                base=base[q], bands=[bd.get(q, []) for bd in bands], shade=shade.get(q, []), rim=rim.get(q, []))))
        self.last_pieces = len(out)
        return out


def _overlap(b, boxes) -> np.ndarray:
    """Which of boxes (k, 4) overlap the box b, and by what fraction of the smaller one's area."""
    x0 = np.maximum(boxes[:, 0], b[0])
    y0 = np.maximum(boxes[:, 1], b[1])
    x1 = np.minimum(boxes[:, 2], b[2])
    y1 = np.minimum(boxes[:, 3], b[3])
    inter = np.clip(x1 - x0, 0, None) * np.clip(y1 - y0, 0, None)
    a0 = (b[2] - b[0]) * (b[3] - b[1])
    a1 = (boxes[:, 2] - boxes[:, 0]) * (boxes[:, 3] - boxes[:, 1])
    return inter / np.maximum(np.minimum(a0, a1), 1e-9)


def _entry_box(kind, pay):
    if kind == 0:
        x, y, r = pay[0], pay[1], pay[2]
        return (x - r, y - r, x + r, y + r)
    if kind == 1:
        p0, p1, wA, wB = pay[0], pay[1], pay[2], pay[3]
        r = max(wA, wB)
        return (min(p0[0], p1[0]) - r, min(p0[1], p1[1]) - r, max(p0[0], p1[0]) + r, max(p0[1], p1[1]) + r)
    if kind == 2:
        it, ax, ay, rpt = pay[0], pay[1], pay[2], pay[5]
        r = float(np.max(rpt)) if len(rpt) else 0.0
        return (float(ax.min()) - r, float(ay.min()) - r, float(ax.max()) + r, float(ay.max()) + r)
    return pay["box"]


def draw_groups(world, ordered, draw_other, box):
    """Draw the ordered entries, the cartoon pieces (kind 4) gathered into groups that share their shapes: a
    piece joins the open group when it overlaps none of its pieces on screen (a chain neighbour a little), and
    any other entry overlapping the group closes it first."""
    group: list = []
    gb = np.zeros((0, 4))

    def flush():
        nonlocal group, gb
        if group:
            _emit(world, group, box)
        group, gb = [], np.zeros((0, 4))

    for depth, kind, pay in ordered:
        if kind == 4:
            if len(group):
                ov = _overlap(pay["box"], gb)
                nb = np.array([g["item"] is pay["item"] and g["seg"] == pay["seg"] and abs(g["pid"] - pay["pid"]) == 1
                               for g in group])
                if ((ov > 0) & ~nb).any() or ((ov > 0.3) & nb).any():
                    flush()
            group.append(pay)
            gb = np.vstack([gb, pay["box"]])
            continue
        if len(group) and (_overlap(_entry_box(kind, pay), gb) > 0).any():
            flush()
        draw_other(depth, kind, pay)
    flush()


def _emit(world, group, box):
    from .world import _path
    op = group[0]["op"]
    by: dict = {}
    for g in group:
        by.setdefault((g["color"], g["op"]), []).extend(g["base"])
    gb = np.array([g["box"] for g in group])
    bb = (float(gb[:, 0].min()), float(gb[:, 1].min()), float(gb[:, 2].max()), float(gb[:, 3].max()))
    for (col, o), parts in by.items():
        _path(parts, col, o, bb)
    ink = _hex(_rgb([FROST]))[0]
    for k, (_, a) in enumerate(_BANDS):
        parts = [d for g in group if k < len(g["bands"]) for d in g["bands"][k]]
        _path(parts, ink, a * op, bb)
    dark = _hex(world.bg[None])[0]
    _path([d for g in group for d in g["shade"]], dark, _SHADE[1] * op, bb)
    _path([d for g in group for d in g["rim"]], dark, _RIM[1] * op, bb)
