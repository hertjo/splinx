r"""Protein cartoons, the textbook picture of a fold, drawn as vector shapes that stay sharp in every export.

The backbone is a smooth spline through the $\mathrm{C}_\alpha$ atoms, helices are flat ribbons, strands broad
arrows pointing from N to C, and everything else a thin tube. A reader uses it through ``Protein.draw`` or by adding
a protein to a ``World``, where the cartoon is depth-sorted with ligands and side chains; ``foldview`` builds on it
for cartoons whose structure forms while they play::

    p = chem.protein("1UBQ")
    p.draw(20, 20, 400, camera=sx.Camera(-60, 20), color="rainbow")     # chain, ss, rainbow, or a function of the residue
    w = chem.World(); it = w.add(p, color="ss", ligands=True, sticks="byres (protein and within 4.5 of ligand)")
    it.upto = 40.5                                                      # grown from the N terminus to residue 40

The spline is a Catmull–Rom curve through the $\mathrm{C}_\alpha$ atoms (in strands through the averages of each
$\mathrm{C}_\alpha$'s neighbours, which irons out the pleat). Its ribbons are oriented by guide vectors from each
residue's carbonyl ($\mathrm{C} \to \mathrm{O}$) made perpendicular to the curve, each turned over when it points
against the previous one, so a ribbon never makes a half twist between residues: in a helix the broad face looks
outwards from the axis, in a sheet the ribbon lies in the sheet's plane (the C=O groups point across to the
neighbouring strands).

Cross-sections change smoothly between elements; a strand's last residue is an arrowhead. $3_{10}$ helices are
drawn as helices; ``helix="tube"`` draws helices as round tubes. A :class:`Ribbon` also takes its guides from
elsewhere (``guides``: a $\mathrm{C}_\alpha$ trace's, from :func:`~splinx.chem.foldview.ca_guides`) and blended
elements (``weights`` per residue of coil, helix and strand, ``arrow``: arrowhead strengths), for cartoons whose
structure forms while they play.

Drawing (vector, every export): the ribbon is a closed triangle mesh, one piece per residue. Per frame its
triangles facing away are dropped, the rest are cut along the light ($N \cdot L$) into a few nested bands, and each
band of each piece is outlined into one subpath. Pieces are depth-sorted (with ligands and side chains in a World)
and pieces that do not overlap on screen share their compound shapes, so a frame is a few shapes per group of
pieces, not per triangle. Fewer spline samples are used when the protein is small on screen."""
from __future__ import annotations

import numpy as np

from ..three.iso import boundary, clip
from .render import _hex, _rgb

__all__ = ["CARTOON_COLORS", "ProteinItem", "Ribbon", "cartoon_colors", "hydropathy_colors"]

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
    r"""Give each residue of a protein its cartoon colour, as an array of RGB rows.

    Returns ($n_\mathrm{res} \times 3$) RGB. ``color`` is "ss" (helix blue, strand lavender, coil pale; a dict
    {"H": …, "E": …, "C": …} overrides), "chain", "rainbow" (N to C, blues to violet, over each chain), one colour for
    all, "hydropathy" (Kyte–Doolittle: polar residues sky, hydrophobic ones violet, blended in between), or a function
    of the residue index (``p.res_num[k]``, ``p.ss[k]`` …) giving a colour."""
    n = len(p)
    if isinstance(color, str) and color == "hydropathy":
        return hydropathy_colors(p.hydropathy())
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


def hydropathy_colors(h, polar: str = SKY, hydrophobic: str = VIOLET) -> np.ndarray:
    r"""Map Kyte–Doolittle hydropathies to colours, polar residues one colour and hydrophobic ones another.

    Returns ($n \times 3$) RGB for the hydropathies ``h``: $h \le -2$ is ``polar``, $h \ge 2$ is ``hydrophobic``,
    blended (OKLab) in between."""
    from .render import _from_lab, _to_lab
    u = np.clip((np.asarray(h, float).reshape(-1) + 2.0) / 4.0, 0.0, 1.0)[:, None]
    la, lb = _to_lab(_rgb([polar, hydrophobic]))
    return np.clip(_from_lab(la + (lb - la) * u), 0, 255)


# ---------------------------------------------------------------- geometry
def _catmull(P, t):
    r"""Positions and derivatives of the Catmull–Rom curve through $P$ ($R \times 3$) at parameters $t$ (residue units)."""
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

    def __init__(self, p, S: int = 8, K: int = 12, helix: str = "ribbon", chunk: int = 1, colors=None, guides=None,
                 weights=None, arrow=None):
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
            CA = p.ca[a:b]
            ctrl = CA.copy()
            if weights is None:
                ss = np.array([("H" if c == "G" else c) for c in p.ss[a:b].tolist()])
                ss = _clean(ss)
                st = ss == "E"
                inner = np.flatnonzero(st[1:-1]) + 1
                ctrl[inner] = (CA[inner - 1] + 2 * CA[inner] + CA[inner + 1]) / 4
            else:  # blended elements (forming over frames): strand-ness irons out the pleat by degrees
                Wt = np.asarray(weights, float)[a:b]
                ctrl[1:-1] += Wt[1:-1, 2:3] * ((CA[:-2] + 2 * CA[1:-1] + CA[2:]) / 4 - CA[1:-1])
            # guides: C → O (or given, e.g. from the Cα trace), perpendicular to the curve, turned to agree with the
            # previous one
            if guides is not None:
                G = np.asarray(guides, float)[a:b].copy()
            else:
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
            if weights is None:
                prof = np.array([_TUBE if (helix == "tube" and s == "H") else _HELIX if s == "H" else
                                 _STRAND if s == "E" else _COIL for s in ss.tolist()], float)
                arrows = [k for k in range(R) if st[k] and (k == R - 1 or not st[k + 1])]
                strength = np.ones(R)
            else:  # cross-sections blended by the weights (coil, helix, strand); arrowheads by their strength
                hx = np.array(_TUBE if helix == "tube" else _HELIX, float)
                prof = Wt[:, 0:1] * np.array(_COIL) + Wt[:, 1:2] * hx + Wt[:, 2:3] * np.array(_STRAND)
                strength = np.clip(np.asarray(arrow, float)[a:b], 0, 1) if arrow is not None else np.zeros(R)
                arrows = [k for k in range(R) if strength[k] > 0.01]
            if chunk == 1:  # a piece a residue
                kk = np.arange(R)
                kk1 = kk
            else:
                ch = np.array(_chunks(R, chunk, arrows, None if colors is None else colors[a:b]), int)
                kk, kk1 = ch[:, 0], ch[:, 1]
            # every piece's samples at once: t from k − ½ to k1 + ½, clamped at the ends (as np.linspace each)
            t0 = np.maximum(kk - 0.5 - _SEAM, 0.0)
            t1 = np.minimum(kk1 + 0.5 + _SEAM, R - 1.0)
            ns = np.maximum(np.rint(S * (t1 - t0)).astype(int), 1)
            arr = np.zeros(R, bool)
            arr[arrows] = True
            shoulder = arr[kk] & (kk > 0) & (t0 > 0)  # the arrowhead's base: a shoulder facing back
            cap0, cap1 = kk == 0, kk1 == R - 1  # caps at the segment's ends
            npre = 2 * (shoulder | cap0)
            M = npre + ns + 1 + 2 * cap1  # samples per piece
            first = np.r_[0, np.cumsum(M)[:-1]]
            cid = np.repeat(np.arange(len(kk)), M)
            j = np.arange(int(M.sum())) - first[cid]
            body = j - npre[cid]
            nsc, t0c, t1c = ns[cid], t0[cid], t1[cid]
            t = body * ((t1c - t0c) / nsc) + t0c
            t[body >= nsc] = t1c[body >= nsc]
            t[body < 0] = t0c[body < 0]
            mode = np.where(body < 0, -1, np.where(body > nsc, 1, 0))  # 0 the profile's normals, −1 / +1 caps
            pre = (j == 0) & shoulder[cid]
            kc = kk[cid]
            C, D = _catmull(ctrl, t)
            T = _unit(D)
            i = np.clip(np.floor(t).astype(int), 0, R - 2)
            f = (t - i)[:, None]
            Bv = G[i] * (1 - f) + G[i + 1] * f
            Bv = _unit(Bv - (Bv * T).sum(1, keepdims=True) * T)
            Nv = np.cross(T, Bv)
            pr = prof[i] + (prof[i + 1] - prof[i]) * _smooth(f)
            pr0 = pr.copy()
            for e in arrows:  # the arrowhead: from the base (e − ½) to the tip (e + ½), down to a coil
                lo, hi = max(e - 0.5, 0.0), min(e + 0.5, R - 1.0)
                if hi <= lo:
                    continue
                m = ((kc == e) | (kc == e + 1)) & (t <= e + 1.0)
                if not m.any():
                    continue
                g = np.clip((t[m] - lo) / (hi - lo), 0, 1)
                w = _ARROW + (_COIL[0] - _ARROW) * g
                w = np.where(t[m] > hi + 1e-9, _COIL[0], w)
                th = np.where(t[m] > hi + 1e-9, _COIL[1], _STRAND[1] + (_COIL[1] - _STRAND[1]) * g ** 3)
                pw = np.where(t[m] > hi + 1e-9, 1.0, _STRAND[2])
                al = strength[e]
                pr[m] = al * np.c_[w, th, pw] + (1 - al) * pr[m]
                pm = pre & m  # the shoulder: the cross-section just before the arrowhead
                if pm.any():
                    pr[pm] = _STRAND if weights is None else pr0[pm]
            ends = first[cap0]
            pr[ends] = (0.0, 0.0, 1.0)
            ends = (first + M - 1)[cap1]
            pr[ends] = (0.0, 0.0, 1.0)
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
            # triangles: per piece the first fan of every ring then the second, as piece by piece
            g0 = np.flatnonzero(j < (M - 1)[cid])  # samples with a ring after them in their piece
            q = np.arange(K)[None]
            v00 = nv + g0[:, None] * K + q
            v01 = nv + g0[:, None] * K + (q + 1) % K
            v10, v11 = v00 + K, v01 + K
            tri = np.concatenate([np.stack([v00, v11, v10], -1), np.stack([v00, v01, v11], -1)])
            rc = cid[g0]
            order = np.argsort(np.r_[2 * rc, 2 * rc + 1], kind="stable")
            Fs.append(tri[order].reshape(-1, 3))
            Vs.append(P.reshape(-1, 3))
            Ns.append(Nn.reshape(-1, 3))
            vts.append(np.repeat(t + a, K))
            Ws.append(Bv)
            wts.append(t + a)
            vps.append(np.repeat(len(res) + np.arange(len(kk)), M * K))
            res.extend((a + kk).tolist())
            cen.extend(np.add.reduceat(C, first) / M[:, None])
            nv += int(M.sum()) * K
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
        # where each piece's vertices begin (they come piece after piece)
        self.starts = np.minimum(np.searchsorted(self.vp, np.arange(len(res))), max(len(self.vp) - 1, 0))


def _drop(F, B, keep, n):
    """(F[keep], its boundary) from F and its boundary B: the dropped triangles' edges shared with kept ones join the
    boundary, their own boundary edges leave it."""
    gone = F[~keep]
    h = gone[:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2).astype(np.int64)
    nn = np.int64(n)
    hk = h[:, 0] * nn + h[:, 1]
    rk = h[:, 1] * nn + h[:, 0]
    bk = B[:, 0] * nn + B[:, 1]
    was_b = _member(hk, bk)
    add = h[~was_b & ~_member(rk, hk)][:, ::-1]
    return F[keep], np.concatenate([B[~_member(bk, hk)], add])


def _member(a, b):
    """np.isin(a, b) for int64 keys by a sorted lookup (np.isin compares element by element when b is short,
    slow for a long a)."""
    if not len(a) or not len(b):
        return np.zeros(len(a), bool)
    s = np.sort(b)
    return s[np.minimum(np.searchsorted(s, a), len(s) - 1)] == a


def _compact(A, F, B):
    """(A, F, B) with only the rows of A that F uses, renumbered."""
    used = np.zeros(len(A), bool)
    used[F.ravel()] = True
    if used.all():
        return A, F, B
    idx = np.flatnonzero(used)
    new = np.zeros(len(A), np.int64)
    new[idx] = np.arange(len(idx))
    return A[idx], new[F], new[B]


def _off_panel(x, y, starts, box, margin: float = 8.0):
    """Per group of points (``starts``: where each group begins in x, y) whether it lies wholly beyond one side of
    the panel ``box`` (x0, y0, x1, y1) by more than ``margin`` pt; None when no group does (or no box)."""
    if box is None or not len(starts):
        return None
    off = ((np.maximum.reduceat(x, starts) < box[0] - margin) | (np.minimum.reduceat(x, starts) > box[2] + margin)
           | (np.maximum.reduceat(y, starts) < box[1] - margin) | (np.minimum.reduceat(y, starts) > box[3] + margin))
    return off if off.any() else None


class _Patches:
    """A closed or open triangle mesh cut once into patches (triangles by the cell of their centre), so the patches
    wholly off the panel can be left out per frame with their boundary found by a mask, not a search: ``F`` the
    triangles sorted by patch, ``starts`` where each patch begins, ``E`` the half edges that can become boundary
    (the mesh's own boundary and the edges between patches) with their patch ``ep`` and the patch across ``et``
    (−1: none)."""

    def __init__(self, V, F, cell: float = 6.0):
        F = np.asarray(F, np.int64)
        c = V[F].mean(1)
        key = np.floor((c - c.min(0)) / cell).astype(np.int64)
        key = (key[:, 0] * 4096 + key[:, 1]) * 4096 + key[:, 2]
        o = np.argsort(key, kind="stable")
        self.F = F[o]
        key = key[o]
        self.starts = np.flatnonzero(np.r_[True, key[1:] != key[:-1]])
        tp = np.repeat(np.arange(len(self.starts)), np.diff(np.r_[self.starts, len(F)]))
        h = self.F[:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2)
        hp = np.repeat(tp, 3)
        n = np.int64(len(V))
        fwd = h[:, 0] * n + h[:, 1]
        rev = h[:, 1] * n + h[:, 0]
        so = np.argsort(fwd)
        i = np.minimum(np.searchsorted(fwd[so], rev), len(fwd) - 1)
        twin = np.where(fwd[so][i] == rev, so[i], -1)
        tw = np.where(twin >= 0, hp[np.maximum(twin, 0)], -1)
        cand = tw != hp
        self.E, self.ep, self.et = h[cand], hp[cand], tw[cand]
        self.vstarts = self.starts * 3  # in F.ravel(): where each patch's corners begin

    def visible(self, x, y, box):
        """(F, B): the triangles of the patches not wholly off the panel and their boundary; None: all of them."""
        fx, fy = x[self.F.ravel()], y[self.F.ravel()]
        off = _off_panel(fx, fy, self.vstarts, box)
        if off is None:
            return None
        keep = np.r_[~off, False]  # [-1]: no patch across
        cnt = np.diff(np.r_[self.starts, len(self.F)])
        return self.F[np.repeat(keep[:-1], cnt)], self.E[keep[self.ep] & ~keep[self.et]]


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
    r"""A :class:`~splinx.chem.Protein` placed in a :class:`~splinx.chem.World`, drawn as its cartoon with ligands and side chains.

    Made by ``world.add(p)``. The cartoon is depth-sorted with the atoms of its ligands and side chains
    (``ligand_items``, ``stick_items``: World items that follow it).

    Change ``at``, ``turn`` (about ``pivot``), ``scale``, ``opacity`` per frame like an item; ``upto``: the cartoon
    grown from the N terminus to this residue (an index, fractional: a part of it; None: all); ``colors``
    ($n \times 3$) RGB per residue; ``detail`` "auto" (fewer samples when small on screen) or "full".

    ``highlight_strength`` (0 to 1, default 1) is how far the highlighted residues have turned to the highlight colour
    (from the colours they had under it) and how much of their highlighted side chains is there; set it per frame to
    fade or pulse a highlight (it writes those residues' entries of ``colors``)."""

    def __init__(self, p, at=(0.0, 0.0, 0.0), turn=None, scale=1.0, opacity=1.0, color="ss", helix="ribbon",
                 detail="auto", highlight=None, highlight_color=FROST):
        self.protein = p
        self.at = np.asarray(at, float)
        self.turn = np.eye(3) if turn is None else np.asarray(turn, float)
        self.scale, self.opacity, self.detail, self.helix = float(scale), float(opacity), detail, helix
        self.pivot = p.ca.mean(0) if len(p) else p.coords.mean(0)
        self.vis = 1.0
        self.colors = cartoon_colors(p, color)
        self._hl, self._hl_strength = None, 1.0
        if highlight is not None:
            r = p.residues_of(highlight) if isinstance(highlight, str) else np.asarray(highlight, int).reshape(-1)
            self._hl = (r, self.colors[r].copy(), _rgb([highlight_color])[0])  # (residues, under, highlight)
            self.colors[r] = self._hl[2]
        self.upto = None
        self.ligand_items, self.stick_items, self.highlight_items = [], [], []
        self.labels = []  # World.add(p, labels=…): their Labels
        self._lod: dict = {}
        self._geo = None  # (what the outlines depend on, the outlines) from the last frame
        self.last_pieces = 0

    @property
    def highlight_strength(self) -> float:
        return self._hl_strength

    @highlight_strength.setter
    def highlight_strength(self, u):
        u = self._hl_strength = float(np.clip(u, 0.0, 1.0))
        if self._hl is not None:
            r, under, rgb = self._hl
            self.colors[r] = under * (1 - u) + rgb * u
        for it in self.highlight_items:
            it.share = u  # drawn at opacity × the cartoon's vis × this

    def followers(self):
        return self.ligand_items + self.stick_items + self.highlight_items

    def sync(self):
        """Move the ligands and side chains with the cartoon."""
        for it in self.followers():
            it.at, it.turn, it.scale, it.pivot = self.at, self.turn, self.scale, self.pivot
            it.vis = self.vis * getattr(it, "share", 1.0)

    def transform(self):
        r"""$(R, t, s)$ with world $= s \, (\mathrm{local}\, R^\top) + t$."""
        R, s = self.turn, self.scale
        return R, self.pivot * s + self.at - (self.pivot @ R.T) * s, s

    def positions(self, atoms=None) -> np.ndarray:
        """The protein's atoms (all, indices or a query) where they are in the world now (Å): to aim an eye at a
        residue or project it (``eye.project``)."""
        p = self.protein
        idx = slice(None) if atoms is None else p.select(atoms) if isinstance(atoms, str) else \
            np.asarray(atoms, int)
        R, t, s = self.transform()
        return p.coords[idx] @ R.T * s + t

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
            rb = self._lod[key] = self._build(S, K, n)
        return rb

    def _build(self, S, K, n) -> Ribbon:
        return Ribbon(self.protein, S, K, self.helix, n, self.colors)

    def _geometry(self, world, proj, eye, box, rb, R, t, sc, kc):
        """(pieces, their depths, boxes' corners, outlines of the base, bands, shade and rim) for this eye; None:
        nothing to draw."""
        V = rb.V @ R.T * sc + t
        N = rb.N @ R.T
        ax, ay, w, kf, e = proj(V)
        Re, Ue, De = eye.axes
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
                return None
        off = _off_panel(ax, ay, rb.starts, box)  # the pieces wholly off the panel are left out
        ghosts = None
        if off is not None:  # (pieces share no vertices: what stays keeps its own boundary)
            # they stay in the order as pieces with no shapes, so the pieces drawn group exactly as before
            g = off & (np.maximum.reduceat(f, rb.starts) >= 0)
            if self.upto is not None:
                g &= np.minimum.reduceat(rb.vt, rb.starts) <= self.upto
            ghosts = np.flatnonzero(g)
            keep = ~off
            F = F[keep[np.rint(A[F[:, 0], 5]).astype(np.int64)]]
            B = B[keep[np.rint(A[B[:, 0], 5]).astype(np.int64)]]
        A1, F1, B1 = clip(F, A, 3, 0.0, B)
        if not len(F1):
            return None
        a, b, cc = A1[F1[:, 0], :2], A1[F1[:, 1], :2], A1[F1[:, 2], :2]
        ar = (b[:, 0] - a[:, 0]) * (cc[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (cc[:, 0] - a[:, 0])
        ok = ar * np.sign(ar.sum()) >= 0
        near = A1[:, 7] > 0.2 * world.near
        if not near.all():
            ok &= near[F1].all(1)
        if not ok.all():  # folds turned over on screen would cancel their neighbours' cover
            F1, B1 = _drop(F1, B1, ok, len(A1))
        mn = np.full((len(rb.res), 2), np.inf)  # each piece's box on screen
        mx = np.full((len(rb.res), 2), -np.inf)
        vp = A1[:, 5].round().astype(int)
        np.minimum.at(mn, vp, A1[:, :2])
        np.maximum.at(mx, vp, A1[:, :2])
        A1, F1, B1 = _compact(A1, F1, B1)  # only the vertices still used: the clips below copy less
        base = _loops(A1, B1)
        bands = []
        Ak, Fk, Bk = A1, F1, B1
        flat = getattr(self, "flat", False)  # a ghost: one band, no shade or rim
        crowd = flat or (len(rb.res) > 1200 and 3.8 * kc[0] * sc < 24.0)  # many small pieces: one band, no rim
        for thr, _ in (_BANDS[1:2] if crowd else _BANDS):
            Ak, Fk, Bk = clip(Fk, Ak, 4, thr, Bk)
            if not len(Fk):
                break
            bands.append(_loops(Ak, Bk))
        As, Fs, Bs = clip(F1, A1, 6, -_SHADE[0], B1) if not flat else (A1, F1[:0], B1[:0])
        shade = _loops(As, Bs) if len(Fs) else {}
        Ar, Fr, Br = clip(F1, A1, 8, -_RIM[0], B1) if not crowd else (A1, F1[:0], B1[:0])
        rim = _loops(Ar, Br) if len(Fr) else {}
        # per piece: depth, box, colour
        pid = np.array(sorted(base), int)
        if not len(pid):
            return None
        if ghosts is not None and len(ghosts):
            pid = np.union1d(pid, ghosts)
        pw_ = proj(rb.centre[pid] @ R.T * sc + t)[2]
        return pid, pw_, mn, mx, base, bands, shade, rim

    def pieces(self, world, proj, eye, box=None) -> list:
        """The entries (depth, 4, piece) of the cartoon this frame (``box``: the panel; what lies wholly outside it
        is left out)."""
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
        # the outlines are kept while nothing they depend on moves (a still eye: only colours are worked out again)
        key = (eye._vec().tobytes(), R.tobytes(), t.tobytes(), sc, self.upto, None if box is None else tuple(box),
               world.near, id(rb))
        if self._geo is None or self._geo[0] != key:
            self._geo = (key, self._geometry(world, proj, eye, box, rb, R, t, sc, kc))
        geo = self._geo[1]
        if geo is None:
            return []
        pid, pw_, mn, mx, base, bands, shade, rim = geo
        fog = world._fog(pw_)
        from .world import _fogged
        cols = _hex(_fogged(self.colors[rb.res[pid]], fog, world.bg))
        out = []
        for j, q in enumerate(pid.tolist()):
            out.append((float(pw_[j]), 4, dict(
                item=self, pid=q, seg=int(rb.seg[q]), box=(*mn[q], *mx[q]), color=cols[j], op=op,
                base=base.get(q, []), bands=[bd.get(q, []) for bd in bands], shade=shade.get(q, []), rim=rim.get(q, []))))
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
    by: dict = {}
    for g in group:
        by.setdefault((g["color"], g["op"]), []).extend(g["base"])
    gb = np.array([g["box"] for g in group])
    bb = (float(gb[:, 0].min()), float(gb[:, 1].min()), float(gb[:, 2].max()), float(gb[:, 3].max()))
    for (col, o), parts in by.items():
        _path(parts, col, o, bb)
    ink = _hex(_rgb([FROST]))[0]
    dark = _hex(world.bg[None])[0]
    kinds = {(g["op"], getattr(g["item"], "flat", False)) for g in group}
    for op, flat in sorted(kinds):  # pieces of other opacities (a translucent ghost beside a cartoon) shade apart
        sub = group if len(kinds) == 1 else [g for g in group if (g["op"], getattr(g["item"], "flat", False)) ==
                                              (op, flat)]
        for k, (_, a) in enumerate(_BANDS):
            parts = [d for g in sub if k < len(g["bands"]) for d in g["bands"][k]]
            _path(parts, ink, a * op, bb)
        if not flat:  # a ghost: no dark shading over what lies behind it
            _path([d for g in sub for d in g["shade"]], dark, _SHADE[1] * op, bb)
            _path([d for g in sub for d in g["rim"]], dark, _RIM[1] * op, bb)
