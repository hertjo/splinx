"""Molecules drawn in 3D (ball and stick, space filling, sticks, wireframe) or as 2D structure drawings (skeletal,
structural), and every state between the two (:class:`~splinx.chem.Unfold`).

:func:`draw` is the everyday way to put a molecule on a page or slide: give it a molecule from
:func:`~splinx.chem.molecule` or a file, a square to fill and a style. The same renderer draws the frames of
:class:`~splinx.chem.Unfold` and of trajectories, so a still and an animation of the same molecule
look alike.

Everything is vector shapes drawn back to front: each atom a shaded disc, each half bond a shaded band in its
atom's colour, double and triple bonds two or three thinner sticks. So drawings work in transitions
(``sx.FadeIn``) and every export. ``render="image"`` rasterizes true spheres and cylinders into a
:class:`~splinx.three.Scene3D` z-buffer instead (one placed image).

One renderer draws a frame $u$ between a 2D drawing ($u = 0$: lines in ink, carbons as corners, heteroatoms as
letters, hydrogens on carbon hidden) and the 3D molecule ($u = 1$); the static styles are its two ends.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _d
from .layout import crossings as _crossings
from .layout import ring_through as _ring_through
from .structures import Molecule, _element

__all__ = ["draw"]

STYLES = ("ball-and-stick", "spacefill", "sticks", "wireframe", "skeletal", "structural")
FLAT = ("skeletal", "structural")
HIGHLIGHT = "#9C9AE8"  # the palette's lavender
TOP = (-90.0, 90.0)  # the camera looking straight down at the xy plane, x right and y up: a 2D drawing


def _rgb(colors) -> np.ndarray:
    return np.array([[int(c[i:i + 2], 16) for i in (1, 3, 5)] for c in colors], float).reshape(-1, 3)


def _hex(rgb) -> list:
    v = np.clip(np.rint(rgb), 0, 255).astype(int).reshape(-1, 3)
    return ["#%02X%02X%02X" % tuple(c) for c in v]


def _smooth(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3 - 2 * x)


# OKLab (Björn Ottosson): colours blend through it without going grey or dark halfway
_M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566],
                [0.0883024619, 0.2817188376, 0.6299787005]])
_M2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099],
                [0.0259040371, 0.7827717662, -0.8086757660]])
_M1I, _M2I = np.linalg.inv(_M1), np.linalg.inv(_M2)


def _to_lab(rgb):
    c = np.asarray(rgb, float) / 255
    lin = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    return np.cbrt(lin @ _M1.T) @ _M2.T


def _from_lab(lab):
    lin = ((lab @ _M2I.T) ** 3) @ _M1I.T
    c = np.where(lin <= 0.0031308, 12.92 * lin, 1.055 * np.clip(lin, 0, None) ** (1 / 2.4) - 0.055)
    return np.clip(c * 255, 0, 255)


def _blend(a, b, t: float):
    r"""RGB blended from a to b at $t$, through OKLab; exactly a at $t \le 0$ and b at $t \ge 1$."""
    b = np.asarray(b, float)
    if t <= 0:
        return np.broadcast_to(np.asarray(a, float), b.shape)
    if t >= 1:
        return b
    la = _to_lab(a)
    return _from_lab(la + (_to_lab(b) - la) * t)


def _radii(mol: Molecule, style: str, scale: float):
    """Atom radii and the bond radius (Å) of a 3D style."""
    tab = [_element(e) for e in mol.elements]
    if style == "spacefill":
        return np.array([t[1] for t in tab]) * scale, 0.0
    if style == "sticks":
        return np.full(len(tab), 0.16 * scale), 0.16 * scale
    if style == "wireframe":
        return np.zeros(len(tab)), 0.0
    return (0.16 + 0.25 * np.array([t[0] for t in tab])) * scale, 0.11 * scale


def _colors(mol: Molecule, color) -> np.ndarray:
    if isinstance(color, str) and color != "element":
        from .structures import COLOR_SCHEMES
        tab = COLOR_SCHEMES.get(color)
        if tab is not None:  # a named scheme ("palette")
            return _rgb([tab.get(e, tab["*"]) for e in mol.elements])
        return _rgb([color] * len(mol))
    over = color if isinstance(color, dict) else {}
    return _rgb([over.get(e) or over.get("*") or _element(e)[2] for e in mol.elements])


def _label_set(mol: Molecule, labels) -> dict:
    """{atom index: text} from labels = None | "heavy" | "all" | indices | {index: text}."""
    if labels is None or labels is False:
        return {}
    if isinstance(labels, dict):
        return {int(k): str(v) for k, v in labels.items()}
    idx = mol.select("heavy") if labels == "heavy" else mol.select() if labels in ("all", True) else \
        np.asarray(labels, int).reshape(-1)
    return {int(i): mol.elements[i] for i in idx}


def _sticks(bonds, orders, rb):
    """Half bonds as sticks: from atom a towards b, radius, offset across the bond (in units of the radius), bond index and
    the bond's number of sticks."""
    i, j = bonds[:, 0], bonds[:, 1]
    o = np.where(orders == 4, 2, np.clip(orders, 1, 3))
    a, b, oo = np.r_[i, j], np.r_[j, i], np.r_[o, o]
    rep = np.repeat(np.arange(len(a)), oo)
    k = np.arange(len(rep)) - np.repeat(np.cumsum(oo) - oo, oo)  # which stick of its bond
    on = oo[rep]
    sub = np.select([on == 1, on == 2], [1.0, 0.62], 0.5)
    off = (k - (on - 1) / 2) * 2.4 * sub
    return a[rep], b[rep], rb * sub, off, rep % max(len(i), 1), on


class _Geom:
    """What the frames of one molecule share: positions in 2D (embedded at $z = 0$) and 3D, radii, colours, which
    atoms the 2D drawing writes as letters or hides (``start``: "skeletal", "structural", None for 3D only), the
    sticks with their 2D offsets, and the 2D drawing's textbook marks: ``wedges`` [(bond, narrow-end atom, 1 solid |
    6 hashed)], the crossing bonds (the one behind by ``depth``, the conformer's z after the alignment, drawn
    broken) and, when bonds cross or the drawing was redrawn from the conformer (``deep``), depth cues (bonds
    further back a little thinner and dimmer)."""

    def __init__(self, mol: Molecule, P2, style: str, scale: float, color, start, depth=None, wedges=(),
                 deep: bool = False):
        n = self.n = len(mol)
        el = mol.elements
        self.P3 = mol.coords
        self.P2 = self.P3 if P2 is None else np.asarray(P2, float)
        self.ra1, rb = _radii(mol, style, scale)
        self.wire = style == "wireframe"
        self.base = _colors(mol, color)
        bonds, orders = mol.bonds, mol.orders
        isH = np.array([e == "H" for e in el], bool)
        heavy = ~isH
        nb = [[] for _ in range(n)]
        for a, b in bonds.tolist():
            nb[a].append(b)
            nb[b].append(a)
        self.parent = np.array([next((j for j in nb[i] if heavy[j]), -1) if isH[i] else -1 for i in range(n)], int)
        wedges = list(wedges) if start else []
        wedged = {}  # bond: (narrow-end atom, kind)
        shown_h = np.zeros(n, bool)  # a hydrogen at a wedge's wide end is written out, as textbooks do
        for k, c, kind in wedges:
            wedged[int(k)] = (int(c), int(kind))
            w = int(bonds[k, 1] if bonds[k, 0] == c else bonds[k, 0])
            shown_h[w] |= isH[w]
        self.hidden = isH & (self.parent >= 0) & ~shown_h if start == "skeletal" else np.zeros(n, bool)
        nheavy = np.array([sum(heavy[j] for j in nb[i]) for i in range(n)], int)
        if start == "skeletal":
            self.labelled = (heavy & ((np.array(el) != "C") | (nheavy == 0))) | shown_h
        else:
            self.labelled = np.full(n, start == "structural")
        self.letters = []  # (atom, element, implicit hydrogens, side of the H: +1 right, -1 left)
        for i in np.flatnonzero(self.labelled):
            nh = sum(self.hidden[j] for j in nb[i])
            hv = [j for j in nb[i] if heavy[j]]
            dx = float(np.mean(self.P2[hv, 0] - self.P2[i, 0])) if hv else 0.0
            self.letters.append((int(i), el[i], int(nh), -1 if dx > 0.05 else 1))
        self.ink_letter = np.isin(np.array(el), ["C", "H"])  # written in ink; heteroatoms in their colours
        if len(bonds) and (rb > 0 or start or self.wire):
            a, b, r1, off, bi, on = _sticks(bonds, orders, max(rb, 0.1 * scale))
            if rb == 0 and not self.wire:
                r1 = np.zeros_like(r1)  # space filling: the 2D drawing's lines thin away
        else:
            a = b = bi = on = np.zeros(0, int)
            r1 = off = np.zeros(0)
        self.a, self.b, self.r1, self.off, self.on, self.bi = a, b, r1, off, on, bi
        # 2D offsets (× the double-bond spacing): centred pairs and triples; a ring's double bond has its second
        # line inside the ring (chosen each frame), the other on the bond
        self.lat0 = np.where(on == 3, np.sign(off), np.sign(off) * 0.5)
        self.ring = [None] * len(a)
        rings = {}
        for s in np.flatnonzero(on == 2):
            q = int(bi[s])
            if q not in rings:
                i, j = bonds[q]
                rings[q] = _ring_through(nb, int(i), int(j), heavy) if heavy[i] and heavy[j] else None
            self.ring[s] = rings[q]
        self.ringed = np.array([r is not None for r in self.ring], bool)
        hb = bonds[heavy[bonds[:, 0]] & heavy[bonds[:, 1]]] if len(bonds) else bonds
        hb = hb if len(hb) else bonds
        L = np.linalg.norm(self.P2[hb[:, 0]] - self.P2[hb[:, 1]], axis=1) if len(hb) else np.ones(1)
        self.spacing = 0.18 * float(np.median(L)) if np.median(L) > 1e-6 else 0.25  # Å
        # wedges: per stick its kind (0 plain, 1 solid, 6 hashed) and whether its own atom is the narrow end
        self.wk = np.zeros(len(a), int)
        self.wn = np.zeros(len(a), bool)
        for s in range(len(a)):
            q = int(bi[s])
            if q in wedged and on[s] == 1:
                self.wk[s] = wedged[q][1]
                self.wn[s] = a[s] == wedged[q][0]
        # crossings: (bond behind, bond in front), from the conformer's depth there, else the drawing order
        self.cross, self.cue, self.back = [], False, np.zeros(n)
        self.sticks_of = {}
        if start and len(bonds) and len(a):
            z = np.zeros(n) if depth is None else np.asarray(depth, float)
            pairs, T = _crossings(self.P2, bonds, skip=self.hidden, near=1.3 * self.spacing)
            real, _ = _crossings(self.P2, bonds, skip=self.hidden)
            for (p, q), (tp, tq) in zip(pairs.tolist(), T.tolist()):
                zp = z[bonds[p, 0]] + tp * (z[bonds[p, 1]] - z[bonds[p, 0]])
                zq = z[bonds[q, 0]] + tq * (z[bonds[q, 1]] - z[bonds[q, 0]])
                behind = (p, q) if (zp < zq if abs(zp - zq) > 0.1 else p < q) else (q, p)
                self.cross.append(behind)
            for s in range(len(a)):
                self.sticks_of.setdefault(int(bi[s]), []).append(s)
            shown = ~self.hidden
            if (len(real) or deep) and shown.any() and np.ptp(z[shown]) > 0.3:  # can't be drawn flat: cue the depth
                self.cue = True
                self.back = np.clip((z[shown].max() - z) / np.ptp(z[shown]), 0.0, 1.0)
        if start == "structural" and P2 is not None:  # written-out hydrogens a whole bond out, clear of letters
            hs = np.flatnonzero(isH & (self.parent >= 0))
            if len(hs):
                self.P2 = self.P2.copy()
                d = self.P2[hs] - self.P2[self.parent[hs]]
                d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
                self.P2[hs] = self.P2[self.parent[hs]] + d * (self.spacing / 0.18)


def _scene(x, y, size, camera, c, R, res):
    from ..three.scene import Scene3D

    h = R / np.sqrt(3)  # fit="sphere" frames the box's bounding sphere: radius √3 h = R
    S = Scene3D(size, size, camera=camera, box=tuple((c[i] - h, c[i] + h) for i in range(3)), aspect=(1, 1, 1),
                fit="sphere", ox=x, oy=y, margin=max(2.0, size * 0.03), res=res)
    return S, S.s / (2 * h)


def _line_width(size):
    return float(np.clip(size / 170, 0.7, 1.8))


def draw(mol: Molecule, x: float, y: float, size: float, style: str = "ball-and-stick", camera=None,
         highlight=None, labels=None, color="element", scale: float = 1.0, extent: float | None = None,
         center=None, render: str = "vector", highlight_color: str = HIGHLIGHT, label_size: float | None = None,
         ink: str | None = None, res: float = 3.0):
    r"""Draw ``mol`` in the square (x, y, size, size), centred and fitted at every angle.

    ``style``: "ball-and-stick", "spacefill", "sticks" or "wireframe" (3D, seen from ``camera``: an
    ``sx.Camera``, e.g. ``sx.orbit(t)``; default azimuth $-60^\circ$, elevation $20^\circ$), or "skeletal" / "structural" (the 2D drawing,
    :meth:`Molecule.layout2d`, in ``ink``: carbons as corners and heteroatoms as letters with their hydrogens, or
    every atom written out). ``highlight``: atom indices (``m.select("N")``) haloed; ``labels`` (3D): "heavy",
    "all", indices or ``{index: text}`` (``label_size`` pt; on a badge where the atom is small); ``color``:
    "element", "palette" (:data:`~splinx.chem.PALETTE_ELEMENTS`: the palette's blues, violets and lilacs, carbon in
    ink, no warm tints), "cpk" (:data:`~splinx.chem.CPK_ELEMENTS`: the conventional CPK / Jmol colours), a dict ``{element: "#rrggbb"}`` overriding some (``"*"``: every other), or one colour for
    every atom; ``scale``: a factor on
    the radii; ``extent`` / ``center``: the radius in Å the square shows and its centre (fix them for the frames of a
    trajectory). ``render="image"`` (3D): true shaded spheres and cylinders in a z-buffer (``res`` pixels per pt),
    placed as one image (not for transitions that capture shapes). Returns the :class:`~splinx.three.Scene3D`; for
    "skeletal" / "structural" its ``.unfold(**kw)`` unfolds exactly this picture into 3D
    (:meth:`Unfold.from_drawing <splinx.chem.Unfold.from_drawing>`). Lone pairs, charges and written-out hydrogens
    the way reaction schemes draw them: :func:`~splinx.chem.drawing`."""
    from ..three.scene import Camera

    if style not in STYLES:
        raise ValueError(f"style must be one of {STYLES}, not {style!r}")
    if render not in ("vector", "image"):
        raise ValueError(f'render must be "vector" or "image", not {render!r}')
    flat = style in FLAT
    if flat:
        L, redrawn = mol._layout()
        dep = _depth(mol, L)
        G = _Geom(mol, np.c_[L, np.zeros(len(L))], "ball-and-stick", scale, color, style, depth=dep,
                  wedges=_wedges(mol, L, not redrawn), deep=redrawn or mol._redrawn)
        P, pad, u, cam = G.P2[~G.hidden], 0.6, 0.0, Camera(*TOP)
    else:
        G = _Geom(mol, None, style, scale, color, None)
        P, pad, u = mol.coords, (max(G.ra1.max(), 0.3) if len(mol) else 0.3), 1.0
        cam = camera if camera is not None else Camera(-60, 20)
    if len(P):
        c = np.asarray(center, float) if center is not None else (P.min(0) + P.max(0)) / 2
        R = extent or float(np.linalg.norm(P - c, axis=1).max() + pad)
    else:
        c, R = np.zeros(3), extent or 1.0
    S, k = _scene(x, y, size, cam, c, R, res)
    hl = np.zeros(len(mol), bool)
    if highlight is not None:
        hl[np.asarray(highlight, int).reshape(-1)] = True
    opts = dict(ink=_rgb([ink or _d.INK])[0], lsize=label_size or float(np.clip(size / 30, 5.5, 11)),
                w0=_line_width(size), hl=hl, hcol=highlight_color, labs=_label_set(mol, labels))
    if flat:  # what unfolding from exactly this picture needs (Unfold.from_drawing(S), S.unfold())
        S.drawn = dict(mol=mol, x=x, y=y, size=size, style=style, extent=R, center=c, depth=dep,
                       wedges=_wedges(mol, L, not redrawn), ink=ink, color=color, scale=scale, highlight=highlight,
                       highlight_color=highlight_color, label_size=label_size, res=res)
        S.unfold = lambda **kw: _unfold_from(S, **kw)
    if render == "image" and not flat and style != "wireframe":
        hb = _rgb([highlight_color])[0]
        sticks = (G.a, G.b, G.r1, G.off) if G.r1.any() else None
        _image(S, G.P3, G.ra1, sticks, np.where(hl[:, None], (G.base + hb) / 2, G.base))
        S.place("molecule")
        opts["hl"] = np.zeros(len(mol), bool)
        _render(S, G, 1.0, k, balls=False, **opts)
    else:
        _render(S, G, u, k, **opts)
    return S


def _unfold_from(S, **kw):
    from .unfold import Unfold
    return Unfold.from_drawing(S, **kw)


def _depth(mol: Molecule, L):
    """Each atom's depth (Å, larger nearer) under the 2D drawing L: the conformer turned onto the drawing as the
    unfolding turns it (zeros for a flat record)."""
    if not mol.is_3d():
        return np.zeros(len(mol))
    from .layout import fit_to_drawing

    heavy = np.array([e != "H" for e in mol.elements], bool)
    use = heavy if heavy.sum() >= 3 else np.ones(len(mol), bool)
    return fit_to_drawing(mol.coords, L, use)[0][:, 2]


def _wedges(mol: Molecule, L, flags: bool) -> list:
    """The drawing L's wedges: the record's (``flags``: L is its depiction), else from the conformer's chirality."""
    from .layout import stereo_bonds

    return stereo_bonds(mol.elements, mol.bonds, mol.orders, L, mol.coords if mol.is_3d() else None,
                        mol.stereo if flags else None)


def _dim(ink, back):
    r"""Ink further back (back $\in [0, 1]$): its lightness eased towards the middle, so it recedes on light and dark
    pages alike."""
    lab = np.broadcast_to(_to_lab(np.asarray(ink, float)), (len(back), 3)).copy()
    lab[:, 0] += (0.6 - lab[:, 0]) * 0.5 * np.asarray(back)
    return _from_lab(lab)


def _keep(gaps, sliver):
    """$[0, 1]$ without the gaps $(s_0, s_1)$, pieces shorter than sliver dropped."""
    out, at = [], 0.0
    for g0, g1 in sorted(gaps):
        if g0 > at + sliver:
            out.append((at, min(g0, 1.0)))
        at = max(at, g1)
        if at >= 1:
            break
    if at < 1 - sliver:
        out.append((at, 1.0))
    return out


def _clip(pieces, keep):
    out = []
    for a0, a1 in pieces:
        for b0, b1 in keep:
            lo, hi = max(a0, b0), min(a1, b1)
            if hi > lo:
                out.append((lo, hi))
    return out


# ---------------------------------------------------------------- one frame: shaded discs and bands, back to front
_LIGHT2D = np.array([-0.6, -0.8])  # towards the light on the page (y down: upper left)
# atom layers: (radius, shift towards the light, both × the atom's radius; shade: 0 dark, 1 the colour, 2 white)
_LAYERS = np.array([(1.0, 0.0, 0.15), (0.9, 0.05, 0.85), (0.76, 0.12, 1.05), (0.58, 0.2, 1.25), (0.38, 0.29, 1.5),
                    (0.18, 0.4, 1.85)])
# bond bands: (centre offset towards the light, half width, both × the stick's radius; shade as above)
_BANDS = np.array([(0.0, 1.0, 0.25), (0.12, 0.72, 1.0), (0.34, 0.3, 1.45)])


def _shade(rgb, k: float):
    r"""$k \in [0, 2]$: 0 dark, 1 the colour, 2 white."""
    return rgb * (0.5 + 0.5 * k) if k <= 1 else rgb + (255.0 - rgb) * (k - 1) * 0.75


def _state(G: _Geom, u: float, r0: float):
    """Atom positions and ball radii (Å) at u: atoms move from the plane to the conformer; carbons grow from a 2D
    line's corner (``r0``), lettered atoms from nothing; hydrogens hidden in 2D grow out of their atoms late."""
    g = float(_smooth((u - 0.25) / 0.75))
    P = G.P2 + (G.P3 - G.P2) * u
    ra = np.where(G.labelled, G.ra1 * u, r0 + (G.ra1 - r0) * u)
    h = G.hidden
    if h.any():
        pa = G.parent[h]
        P[h] = P[pa] + g * (G.P3[h] - G.P3[pa])
        ra[h] = G.ra1[h] * g
    return P, ra


_HASHES = 6  # stripes of a hashed wedge


def _pieces(G: _Geom, u: float, p0, p1, wA, wB, tl, w0) -> dict:
    """{stick: [(s0, s1), …]}: the parts of a stick drawn ($s$ along it, 0 at its atom) where it isn't whole — broken
    around the bonds crossing in front of it (the gap fading as the molecule rises), or a hashed wedge's stripes
    (widening into a stick)."""
    out = {}
    if u >= 1:
        return out
    fade = 1 - float(_smooth(u / 0.4))
    if fade > 0 and G.cross:
        clear = 1.4 * w0
        gaps: dict = {}
        for back, front in G.cross:
            for sb in G.sticks_of.get(back, ()):
                A0, r = p0[sb], p1[sb] - p0[sb]
                la = float(np.hypot(*r))
                if la < 1e-6:
                    continue
                for sf in G.sticks_of.get(front, ()):
                    B0, sv = p0[sf], p1[sf] - p0[sf]
                    lb = float(np.hypot(*sv))
                    den = r[0] * sv[1] - r[1] * sv[0]
                    if lb < 1e-6 or abs(den) < 1e-9:
                        continue
                    d = B0 - A0
                    t = (d[0] * sv[1] - d[1] * sv[0]) / den
                    v = (d[0] * r[1] - d[1] * r[0]) / den
                    if not -0.02 <= v <= 1.02:
                        continue
                    sin = abs(den) / (la * lb)
                    half = fade * (wA[sf] + (wB[sf] - wA[sf]) * min(max(v, 0), 1) + clear) / max(sin, 0.35) / la
                    if t + half > 0 and t - half < 1:
                        gaps.setdefault(sb, []).append((t - half, t + half))
        for sb, g in gaps.items():
            out[sb] = _keep(g, 0.5 * w0 / max(float(np.hypot(*(p1[sb] - p0[sb]))), 1e-6))
    fill = float(_smooth(u / 0.5))
    if fill < 1:
        for s in np.flatnonzero(G.wk == 6):
            Lpt = 2 * max(float(tl[s]), 1e-6)  # the whole bond, pt
            th = w0 / Lpt + (1.0 / _HASHES - w0 / Lpt) * fill  # a stripe's thickness, fraction of the bond
            stripes = []
            for h in range(_HASHES):
                f0, f1 = (h + 0.5) / _HASHES - th / 2, (h + 0.5) / _HASHES + th / 2  # from the narrow end
                if G.wn[s]:
                    lo, hi = 2 * f0, 2 * min(f1, 0.5)
                else:
                    lo, hi = 2 * (1 - f1), 2 * (1 - max(f0, 0.5))
                if hi > lo:
                    stripes.append((max(lo, 0.0), min(hi, 1.0)))
            out[s] = _clip(stripes, out.get(s, [(0.0, 1.0)]))
    return out


def _render(S, G: _Geom, u: float, k: float, ink, lsize, w0, hl, hcol, labs, balls=True):
    """The frame $u$ of G (0: the 2D drawing, 1: the 3D molecule) into scene S ($k$ pt per Å)."""
    n = G.n
    if n == 0:
        return
    u = float(u)
    r0 = 0.5 * w0 / k  # a 2D line's half width, Å
    P, ra = _state(G, u, r0)
    lt = float(np.clip(0.45 * G.spacing / 0.18 * k, 5.0, 16.0))  # the 2D drawing's letters: ~0.45 of a bond
    ax, ay, ad = S.proj(P[:, 0], P[:, 1], P[:, 2])
    cue = G.cue and u < 1
    if cue:  # further back: thinner and dimmer, fading as the molecule rises
        thin = 1 - 0.35 * G.back * (1 - u)
        ra = np.where(G.labelled, ra, ra * thin)
        ink = _dim(ink, G.back * (1 - u))
    rpt = ra * k
    cen = np.stack([ax, ay], 1)[:, None, :] + (rpt[:, None, None] * _LAYERS[None, :, 1, None]) * _LIGHT2D
    rad = rpt[:, None] * _LAYERS[None, :, 0]
    nl = 1 if u <= 0 else len(_LAYERS)
    acol = [_hex(_blend(ink, _shade(G.base, lv), u)) for lv in _LAYERS[:nl, 2]]
    flat = _hex(G.base)
    items = [(ad[i], 0, i) for i in range(n)]
    bonded = np.zeros(n, bool)
    a = G.a
    if balls and len(a):
        b = G.b
        bonded[a] = True
        r = r0 + (G.r1 - r0) * u
        v = P[b] - P[a]
        dist = np.linalg.norm(v, axis=1, keepdims=True)
        start = P[a] + v / np.maximum(dist, 1e-9) * np.sqrt(np.maximum(ra[a] ** 2 - r**2, 0))[:, None]
        sx0, sy0, d0 = S.proj(*start.T)
        sx1, sy1, d1 = S.proj(*((P[a] + P[b]) / 2).T)
        p0, p1 = np.stack([sx0, sy0], 1), np.stack([sx1, sy1], 1)
        t = p1 - np.stack([ax[a], ay[a]], 1)
        tl = np.linalg.norm(t, axis=1, keepdims=True)
        tc = np.where((a < b)[:, None], t, -t)  # from the lower atom index to the higher: one side for both halves
        nrm = np.stack([-tc[:, 1], tc[:, 0]], 1) / np.maximum(tl, 1e-9)
        lit = nrm * np.where(nrm @ _LIGHT2D < 0, -1.0, 1.0)[:, None]  # facing the light: the bands' highlight
        w = (r * k)[:, None]
        wA = wB = w
        if not G.wire and u < 1 and (cue or G.wk.any()):  # 2D widths at each end: depth cues, wedges
            n2d = r0 * k * (thin[a] if cue else np.ones(len(a)))
            m2d = r0 * k * ((thin[a] + thin[b]) / 2 if cue else np.ones(len(a)))
            e0, e1 = n2d.copy(), m2d.copy()
            wd = G.wk > 0
            if wd.any():
                wide = 0.45 * G.spacing * k
                e0[wd] = np.where(G.wn[wd], r0 * k, wide)
                e1[wd] = (r0 * k + wide) / 2
            w3 = G.r1 * k
            wA = (e0 + (w3 - e0) * u)[:, None]
            wB = (e1 + (w3 - e1) * u)[:, None]
        if G.wire:
            lat = G.off * 1.6
            w = np.full_like(w, 1.6)
        else:
            lat1 = G.off * G.r1 * k
            lat0 = G.lat0 * G.spacing * k
            if G.ringed.any() and u < 1:
                for s in np.flatnonzero(G.ringed):
                    rg = G.ring[s]
                    mid = (np.array([ax[a[s]], ay[a[s]]]) + np.array([ax[b[s]], ay[b[s]]])) / 2
                    side = np.sign(nrm[s] @ (np.array([ax[rg].mean(), ay[rg].mean()]) - mid)) or 1.0
                    lat0[s] = side * G.spacing * k if np.sign(G.off[s]) == side else 0.0
            lat = lat0 + (lat1 - lat0) * u
        if u < 1:  # 2D: lines stop short of letters; a ring's inner line is shorter
            trim = np.where(G.labelled[a], 0.6 * lt, 0.0)
            inner = G.ringed & (np.abs(lat0) > 0)
            trim = np.where(inner, np.maximum(trim, 0.3 * tl[:, 0]), trim)
            p0 = p0 + t / np.maximum(tl, 1e-9) * ((1 - u) * trim)[:, None]
        shift = nrm * lat[:, None]
        p0, p1 = p0 + shift, p1 + shift
        if G.wire:
            segs = np.stack([p0, p1], 1)
        else:
            nb_ = 1 if u <= 0 else len(_BANDS)
            o0 = _BANDS[None, :nb_, 0, None] * wA[:, :, None] * lit[:, None, :]
            hw0 = _BANDS[None, :nb_, 1, None] * wA[:, :, None] * lit[:, None, :]
            o1 = _BANDS[None, :nb_, 0, None] * wB[:, :, None] * lit[:, None, :]
            hw1 = _BANDS[None, :nb_, 1, None] * wB[:, :, None] * lit[:, None, :]
            q0, q1 = p0[:, None, :] + o0, p1[:, None, :] + o1
            quads = np.stack([q0 - hw0, q1 - hw1, q1 + hw1, q0 + hw0], 2)
            ink_b = ink[a] if cue else ink
            bcol = [_hex(_blend(ink_b, _shade(G.base[a], lv), u)) for lv in _BANDS[:nb_, 2]]
            pieces = _pieces(G, u, p0, p1, wA[:, 0], wB[:, 0], tl[:, 0], w0)
        dep = (d0 + d1) / 2
        items += [(dep[q], 1, q) for q in np.flatnonzero((tl[:, 0] > 0.05) & (w[:, 0] > 0.02))]
    items.sort(key=lambda it: (it[0], it[1]))
    circle, poly = _d.circle, _d.poly
    for _, kind, q in items:
        if kind == 1:
            if G.wire:
                poly(segs[q], stroke=flat[a[q]], width=1.1, cap="butt")
            elif q in pieces:  # broken around a bond in front, or a hashed wedge's stripes
                for s0, s1 in pieces[q]:
                    c0, c1 = p0[q] + (p1[q] - p0[q]) * s0, p0[q] + (p1[q] - p0[q]) * s1
                    wa, wb = wA[q, 0] + (wB[q, 0] - wA[q, 0]) * s0, wA[q, 0] + (wB[q, 0] - wA[q, 0]) * s1
                    for m in range(len(bcol)):
                        oa, ob = _BANDS[m, 0] * wa * lit[q], _BANDS[m, 0] * wb * lit[q]
                        ha, hb = _BANDS[m, 1] * wa * lit[q], _BANDS[m, 1] * wb * lit[q]
                        poly(np.array([c0 + oa - ha, c1 + ob - hb, c1 + ob + hb, c0 + oa + ha]), closed=True,
                             fill=bcol[m][q], stroke=None)
            else:
                for m in range(len(bcol)):
                    poly(quads[q, m], closed=True, fill=bcol[m][q], stroke=None)
            continue
        if hl[q]:
            rh = max(rpt[q] * 1.4, rpt[q] + 3, 4.5)
            circle(ax[q], ay[q], rh, fill=hcol, stroke=None, opacity=35)
            circle(ax[q], ay[q], rh, fill=None, stroke=hcol, width=1.3)
        if balls and rpt[q] > 0.02:
            for m in range(nl):
                circle(cen[q, m, 0], cen[q, m, 1], rad[q, m], fill=acol[m][q], stroke=None)
        elif G.wire and not bonded[q]:
            circle(ax[q], ay[q], 1.6, fill=flat[q], stroke=None)
    sz = lt * (1 - float(_smooth(u / 0.45)))  # the 2D drawing's letters shrink into the balls
    if sz > 0.3:
        inkhex = _hex(ink)
        for i, el, nh, side in G.letters:
            col = (inkhex[i] if cue else inkhex[0]) if G.ink_letter[i] else flat[i]
            _d.tex(rf"\textsf{{{el}}}", ax[i], ay[i] + 0.04 * sz, sz, col, anchor="center", valign="middle")
            if nh:
                hs = r"\textsf{H}" if nh == 1 else rf"\textsf{{H\textsubscript{{{nh}}}}}"
                half = 0.5 * _d.texw(rf"\textsf{{{el}}}", sz)
                _d.tex(hs, ax[i] + side * half, ay[i] + 0.04 * sz, sz, col, anchor="left" if side > 0 else "right",
                       valign="middle")
    for q in sorted(labs, key=lambda i: ad[i]):  # 3D labels over everything, back to front
        if rpt[q] < 0.75 * lsize:  # a badge in the atom's colour under the label
            circle(ax[q], ay[q], 0.75 * lsize, fill=flat[q], stroke=None)
        light = G.base[q] @ [0.299, 0.587, 0.114] > 150
        _d.tex(rf"\textsf{{\textbf{{{labs[q]}}}}}", ax[q], ay[q] + 0.04 * lsize, lsize,
               "#1F1F1F" if light else "#FFFFFF", anchor="center", valign="middle")


# ---------------------------------------------------------------- image: true spheres and cylinders, one z-buffer
def _template_tris(n, m):
    f = (np.arange(n - 1)[:, None] * m + np.arange(m - 1)[None, :]).ravel()
    a, b, c, e = f, f + m, f + m + 1, f + 1
    return np.stack([np.stack([a, b, c], -1), np.stack([a, c, e], -1)], 1).reshape(-1, 3)


def _lit(S, N, rgb, shade=0.6):
    L = -0.45 * S.R + 0.6 * S.U + 0.65 * S.D
    L /= np.linalg.norm(L)
    H = (L + S.D) / np.linalg.norm(L + S.D)
    lam = np.clip(N @ L, 0, 1)
    spec = np.clip(N @ H, 0, 1) ** 24
    return np.clip(rgb * ((1 - shade) + shade * lam)[..., None] + 255 * 0.22 * spec[..., None], 0, 255)


def _grids(S, X, N, rgb):
    """Triangles of $K$ grids X $(K, n, m, 3)$ with normals N and colours rgb $(K, 3)$, as Scene3D._opaque takes them."""
    K, n, m, _ = X.shape
    tris = (_template_tris(n, m)[None] + (np.arange(K) * n * m)[:, None, None]).reshape(-1, 3)
    col = _lit(S, N, np.broadcast_to(rgb[:, None, None, :], X.shape)).reshape(-1, 3)
    X = X.reshape(-1, 3)
    sx, sy, d = S.proj_local(X[:, 0], X[:, 1], X[:, 2])
    r = S.res
    return sx[tris] * r, sy[tris] * r, d[tris], col[tris]


def _image(S, P, ra, sticks, base):
    n = 18
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, 2 * n), np.linspace(0, np.pi, n))
    T = np.stack([np.cos(u) * np.sin(v), np.sin(u) * np.sin(v), np.cos(v)], -1)  # (n, 2n, 3): the unit sphere
    parts = [_grids(S, P[:, None, None, :] + ra[:, None, None, None] * T[None], np.broadcast_to(T, (len(P),) + T.shape),
                    base)]
    if sticks is not None and len(sticks[0]):
        a, b, r, off = sticks
        w = (P[b] - P[a]) / 2
        d = w / np.maximum(np.linalg.norm(w, axis=1, keepdims=True), 1e-9)
        side = np.cross(d, S.D)  # across the bond as seen: where double bonds' sticks go
        side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-9)
        ref = np.where(np.abs(d[:, 2:3]) < 0.9, [[0, 0, 1.0]], [[1.0, 0, 0]])
        e1 = np.cross(d, ref)
        e1 /= np.linalg.norm(e1, axis=1, keepdims=True)
        e2 = np.cross(d, e1)
        ang = np.linspace(0, 2 * np.pi, 20)
        Nr = np.cos(ang)[None, :, None] * e1[:, None, :] + np.sin(ang)[None, :, None] * e2[:, None, :]  # (S, m, 3)
        t = np.array([0.0, 1.0])
        p0 = P[a] + side * (off * r)[:, None]
        X = p0[:, None, None, :] + t[None, :, None, None] * w[:, None, None, :] + r[:, None, None, None] * Nr[:, None]
        parts.append(_grids(S, X, np.broadcast_to(Nr[:, None], X.shape), base[a]))
    S._opaque(*(np.concatenate(c) for c in zip(*parts)))
