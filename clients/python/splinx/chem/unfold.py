"""A molecule's 2D structure drawing unfolding into its 3D shape, and the 3D shape folding back flat.

Lecture slides and explainer videos often need to show that the flat drawing on the board is a shorthand for a
real shape in space. :class:`Unfold` animates that step for a single molecule, and :meth:`Unfold.from_drawing`
does it for a drawing already on screen, such as a molecule of a reaction scheme. It uses the same 2D renderer as
:func:`~splinx.chem.drawing` and the same 3D styles as :func:`~splinx.chem.draw`, so the first and last frames match
the still pictures.

The 3D conformer is first turned (rigidly, so its chirality stays) to lie as close as possible to the drawing laid
in the plane, scaled to the conformer's bond lengths and mirrored if that fits better (Kabsch): the drawing stays
upright on the page and every atom moves as little as it can. Then each frame interpolates the atoms from the
plane to the conformer while lines thicken into sticks, corners and letters become shaded balls, hidden
hydrogens grow out of their atoms, a ring's inner double-bond line slides into a pair of sticks and the colours
blend from ink to the elements' colours (in OKLab). The camera looks straight at the drawing, then tilts.

``Unfold.from_drawing(placed)`` starts from a drawing already on screen instead — a :class:`~splinx.chem.Drawing2D`
(a reaction scheme's molecule, a textbook reaction's product, :func:`~splinx.chem.drawing`) or a skeletal
``chem.draw`` — and its first frame is exactly that picture: the conformer is turned (never mirrored) onto the
drawing as it lies, the drawing's own lines thicken into sticks under it while its letters, lone pairs and lines
fade, written-out hydrogens move to their places in 3D, charges become small badges by their atoms, and every
molecule of a scheme turns in place (``rxn.unfold()``).
"""
from __future__ import annotations

import copy

import numpy as np

from ..anim.timeline import Animation, Camera3D, _Entry, _find
from ..three.scene import Camera, orbit
from .layout import fit_to_drawing
from .flat import _charge_tex, charge_place, paint, text
from .render import HIGHLIGHT, TOP, _Geom, _line_width, _render, _rgb, _scene, _smooth, _state
from .render import _wedges
from .structures import Molecule

__all__ = ["Unfold", "align2d", "to_2d", "to_3d"]  # DrawnUnfold: what Unfold.from_drawing returns


def align2d(mol: Molecule, mirror: bool = True) -> Molecule:
    """Return a copy of ``mol`` turned so its heavy atoms lie as close as possible to its 2D drawing.

    The drawing lies in the xy plane. ``coords`` is the turned conformer, ``coords2d`` the drawing (:meth:`Molecule.layout2d`, mirrored if that fits
    better unless ``mirror=False``, with its wedge flags), both in Å and centred on the heavy atoms."""
    L, redrawn = mol._layout()
    heavy = np.array([e != "H" for e in mol.elements], bool)
    use = heavy if heavy.sum() >= 3 else np.ones(len(mol), bool)
    Xr, Y, flip = fit_to_drawing(mol.coords, L, use, mirror)
    st = None if redrawn else mol.stereo
    if st is not None and flip < 0:  # the drawing mirrored: its wedges point the other way
        st = np.sign(st) * np.where(np.abs(st) == 1, 6, np.where(np.abs(st) == 6, 1, 0))
    out = Molecule(mol.elements, Xr, mol.bonds, mol.orders, name=mol.name, comment=mol.comment, coords2d=Y[:, :2],
                   stereo=st if st is not None and st.any() else None, charges=mol.charges)
    out._final2d = True  # already the drawing: never redrawn
    out._redrawn = redrawn or mol._redrawn
    return out


class Unfold(Animation):
    r"""An animation in which a molecule's 2D drawing turns into its 3D shape, or the reverse.

    Play it with ``sx.play(chem.Unfold(m, x, y, size))``: the 2D drawing of ``m`` (``start``: "skeletal" or
    "structural") turns into the 3D molecule (``style``: "ball-and-stick", "sticks" or "spacefill") seen from
    ``camera`` (default azimuth $-90^\circ$, elevation $50^\circ$, the drawing tilted back). ``reverse=True`` runs
    it from 3D to 2D.

    ``U.flat`` draws the 2D drawing and ``U.figure(camera=None)`` the 3D molecule, with the same placement: add
    ``U.flat`` to hold the drawing before (the play takes it over); ``U.orbit(turns=1)`` is a ``Camera3D`` turning
    the 3D molecule on from where the unfolding ends. ``U.molecule`` is the aligned copy (:func:`align2d`).

    To start from a drawing already on screen (a reaction scheme's molecule, a textbook reaction, a
    :func:`~splinx.chem.drawing`, a skeletal ``chem.draw``) use :meth:`from_drawing`."""

    def __init__(self, mol: Molecule, x: float, y: float, size: float, style: str = "ball-and-stick",
                 camera: Camera | None = None, start: str = "skeletal", reverse: bool = False, ink: str | None = None,
                 color="element", scale: float = 1.0, highlight=None, highlight_color: str = HIGHLIGHT,
                 label_size: float | None = None, res: float = 3.0, ease=None, label: str | None = None,
                 _drawn: dict | None = None):
        from .. import draw as _d

        if style not in ("ball-and-stick", "sticks", "spacefill"):
            raise ValueError(f'Unfold ends in "ball-and-stick", "sticks" or "spacefill", not {style!r}')
        if start not in ("skeletal", "structural"):
            raise ValueError(f'Unfold starts from "skeletal" or "structural", not {start!r}')
        fixed = _drawn or {}  # from_drawing(chem.draw(…)): that picture's layout (never mirrored), centre, extent
        self.molecule = m = align2d(mol, mirror=not fixed)
        self.x, self.y, self.size, self.res = x, y, size, res
        self.reverse, self.ease, self._label = reverse, ease, label
        self.cam_end = camera if camera is not None else Camera(-90, 50)
        depth = fixed["depth"] if fixed else (m.coords[:, 2] if m.is_3d() else None)
        wedges = fixed["wedges"] if fixed else _wedges(m, m.coords2d, True)
        self.G = G = _Geom(m, np.c_[m.coords2d, np.zeros(len(m))], style, scale, color, start, depth=depth,
                           wedges=wedges, deep=m._redrawn)
        shown2d = G.P2[~G.hidden]
        both = np.vstack([shown2d, G.P3]) if len(m) else np.zeros((1, 3))
        self.center = (both.min(0) + both.max(0)) / 2
        r3 = np.linalg.norm(G.P3 - self.center, axis=1) + np.maximum(G.ra1, 0.3) if len(m) else np.ones(1)
        r2 = np.linalg.norm(shown2d - self.center, axis=1) + 0.6 if len(shown2d) else np.ones(1)
        self.extent = float(max(r3.max(), r2.max()))
        if fixed:
            self.center, self.extent = np.asarray(fixed["center"], float), float(fixed["extent"])
        hl = np.zeros(len(m), bool)
        if highlight is not None:
            hl[np.asarray(highlight, int).reshape(-1)] = True
        self._opts = dict(ink=_rgb([ink or _d.INK])[0], lsize=label_size or float(np.clip(size / 30, 5.5, 11)),
                          w0=_line_width(size), hl=hl, hcol=highlight_color, labs={})
        # fixed functions, so the timeline can tell them apart on screen (a bound method is new each time)
        self.flat = lambda: self.frame(0.0)
        self.figure = lambda camera=None: self.frame(1.0, camera)

    @property
    def label(self) -> str:
        return self._label or ("Fold" if self.reverse else "Unfold")

    @classmethod
    def from_drawing(cls, placed, size: float | None = None, camera: Camera | None = None,
                     style: str = "ball-and-stick", reverse: bool = False, charges: str = "badge",
                     keep_scheme: bool | None = None, scale: float = 1.0, color="element", res: float = 3.0,
                     ease=None, label: str | None = None, scheme: bool = False) -> "Unfold":
        r"""Unfold a 2D drawing already on screen into the 3D molecule in place, starting from exactly that picture.

        Play it with ``sx.play(chem.Unfold.from_drawing(placed), duration=3)``. The drawing unfolds into the 3D
        molecule where it is, its first frame exactly that drawing (same atom positions, letters,
        lone pairs, charges, scale).

        ``placed``: a :class:`~splinx.chem.Drawing2D` (``rxn.product(0).drawing()``, :func:`~splinx.chem.drawing`)
        or a list of them, a placed molecule ``rxn.product(0)``, a reaction or textbook reaction (as
        :meth:`Reaction.unfold <splinx.chem.Reaction.unfold>`), or the scene a skeletal / structural ``chem.draw``
        returned. The conformer is turned rigidly onto the drawing as it lies (Kabsch, never mirrored); the
        drawing's lines thicken into sticks while its letters, lone pairs and lines fade, carbons and letters grow
        into balls, written-out hydrogens move to their 3D places and hidden ones grow out of their atoms;
        ``charges``: "badge" (default: the charge moves to a small sign by its atom and stays) or "fade". An atom
        alone ($\mathrm{Br^-}$) becomes one ball. The camera looks straight at the drawing, then tilts to ``camera``
        (default azimuth $-90^\circ$, elevation $50^\circ$); ``size``: the side (pt) the largest 3D molecule fills at the end (default: the
        drawing's scale). A molecule of a placed scheme unfolds alone while the rest of the scheme on screen stays
        (``keep_scheme=False``: fades). ``U.figure(camera)`` draws the end, ``U.orbit()`` turns it on."""
        from .placed import Drawing2D
        from .reactions import MolRef, Reaction
        from .textbooks import Mechanism

        if isinstance(placed, (Reaction, Mechanism)):
            return placed.unfold(size=size, camera=camera, style=style, reverse=reverse, charges=charges,
                                 keep_scheme=bool(keep_scheme), scale=scale, color=color, res=res, ease=ease,
                                 label=label)
        if getattr(placed, "drawn", None) is not None and not isinstance(placed, Drawing2D):  # chem.draw(…)
            d = placed.drawn
            cam = camera if camera is not None else Camera(-90, 50)
            if size:
                cam = Camera(cam.az, cam.el, cam.zoom * size / d["size"], cam.shift)
            return cls(d["mol"], d["x"], d["y"], d["size"], style=style, camera=cam, start=d["style"],
                       reverse=reverse, ink=d["ink"], color=color if color != "element" else d["color"],
                       scale=scale if scale != 1.0 else d["scale"], highlight=d["highlight"],
                       highlight_color=d["highlight_color"], label_size=d["label_size"], res=d["res"], ease=ease,
                       label=label, _drawn=d)
        items = placed if isinstance(placed, (list, tuple)) else [placed]
        items = [p.drawing() if isinstance(p, MolRef) else p for p in items]
        if not items or not all(isinstance(p, Drawing2D) for p in items):
            raise TypeError("from_drawing takes a Drawing2D (rxn.product(0).drawing(), chem.drawing(…)), a list of "
                            "them, rxn.product(i), a reaction, or what chem.draw(…, style=\"skeletal\") returned")
        return DrawnUnfold(items, size=size, camera=camera, style=style, reverse=reverse, charges=charges,
                           keep_scheme=keep_scheme, scale=scale, color=color, res=res, ease=ease, label=label,
                           scheme=scheme)

    def camera(self, v: float) -> Camera:
        """The camera at unfolding v (0: straight at the drawing; then tilting to ``camera``)."""
        w = float(_smooth((v - 0.2) / 0.8))
        e = self.cam_end
        if w >= 1:
            return e
        return Camera(TOP[0] + (e.az - TOP[0]) * w, TOP[1] + (e.el - TOP[1]) * w, 1 + (e.zoom - 1) * w,
                      (e.shift[0] * w, e.shift[1] * w))

    def frame(self, v: float, camera: Camera | None = None):
        """Draw the state v (0: the 2D drawing, 1: the 3D molecule); ``camera`` overrides the path's."""
        S, k = _scene(self.x, self.y, self.size, camera if camera is not None else self.camera(v), self.center,
                      self.extent, self.res)
        _render(S, self.G, v, k, **self._opts)
        return S

    def state(self, v: float) -> tuple:
        r"""Atom positions $(N, 3)$ and ball radii $(N,)$ in Å at unfolding $v$ ($0 \le v \le 1$), in ``U.molecule``'s frame."""
        _, k = _scene(self.x, self.y, self.size, self.cam_end, self.center, self.extent, 1.0)
        return _state(self.G, float(v), 0.5 * self._opts["w0"] / k)

    def bind(self, screen):
        on = [e for e in (_find(screen, self.flat), _find(screen, self.figure)) if e is not None]
        if self.reverse:
            return on, on, [_Entry(self.flat)]
        return on, on, [_Entry(self.figure, lambda: self.figure(self.cam_end))]

    def draw(self, u):
        self.frame(1.0 - u if self.reverse else u)

    def orbit(self, turns: float = 1.0, bob: float = 0.0) -> Camera3D:
        """The 3D molecule turning ``turns`` times about the drawing's normal, from where the unfolding ends."""
        e = self.cam_end
        return Camera3D(self.figure, lambda u: orbit(u, az0=e.az, turns=turns, el=e.el, bob=bob, zoom=e.zoom))


def to_3d(mol: Molecule, x: float, y: float, size: float, **kw) -> Unfold:
    """Return the animation of a molecule's 2D drawing becoming its 3D shape.

    The same as ``Unfold(mol, x, y, size, **kw)``."""
    return Unfold(mol, x, y, size, **kw)


def to_2d(mol: Molecule, x: float, y: float, size: float, **kw) -> Unfold:
    """Return the animation of a 3D molecule folding flat into its 2D drawing.

    The same as ``Unfold(mol, x, y, size, reverse=True, **kw)``."""
    return Unfold(mol, x, y, size, reverse=True, **kw)


# ---------------------------------------------------------------- from a drawing already on screen
def _kabsch(X, Y, use):
    """X $(N, 3)$ turned and moved (a rotation, never mirrored) onto Y $(N, 3)$ over the atoms ``use``."""
    if use.sum() == 0:
        return X - X.mean(0) + Y.mean(0)
    xc, yc = X[use].mean(0), Y[use].mean(0)
    if use.sum() < 2:
        return X - xc + yc
    U, _, Vt = np.linalg.svd((X[use] - xc).T @ (Y[use] - yc))
    d = np.sign(np.linalg.det(Vt.T @ U.T)) or 1.0
    R = Vt.T @ np.diag([1.0, 1.0, d]) @ U.T
    return (X - xc) @ R.T + yc


def _fade(v: float, end: float) -> float:
    return 1.0 - float(_smooth(v / end))


class _Part:
    """One placed drawing unfolding: the drawing's atoms in Å at $z = 0$ (``P2``, the page's pt scaled by ``k0``
    pt per Å about the point ``C``), the conformer turned onto them (``P3``), and the renderer's geometry."""

    def __init__(self, d, style, scale, color, res, charges):
        self.d, self.res, self.charges = d, res, charges
        st, F, mol = d.state, d.flat, d.molecule
        n = len(mol)
        el = mol.elements
        heavy = np.array([e != "H" for e in el], bool)
        shown = st.show > 0
        X = np.asarray(mol.coords, float) if mol.is_3d() else None
        bonds = mol.bonds
        b3 = 1.5
        if X is not None and len(bonds):
            hb = bonds[heavy[bonds[:, 0]] & heavy[bonds[:, 1]]]
            hb = hb if len(hb) else bonds
            b3 = float(np.median(np.linalg.norm(X[hb[:, 0]] - X[hb[:, 1]], axis=1))) or 1.5
        self.k0 = k0 = st.sz["B"] / b3  # pt per Å
        Ps = st.P[shown] if shown.any() else st.P
        self.C = C = (Ps.min(0) + Ps.max(0)) / 2 if len(Ps) else np.zeros(2)
        P2 = np.zeros((n, 3))
        P2[:, :2] = (st.P - C) * [1.0, -1.0] / k0
        hidden = ~shown
        par = F.parent
        P2[hidden & (par >= 0)] = P2[par[hidden & (par >= 0)]]
        use = shown & heavy if (shown & heavy).sum() >= 3 else shown
        P3 = _kabsch(X, P2, use) if X is not None else P2.copy()
        self.molecule = m = Molecule(el, P3, bonds, mol.orders, name=mol.name, comment=mol.comment,
                                     coords2d=P2[:, :2], charges=mol.charges)
        m._final2d = True
        wedges = [(q, int(st.narrow[q]), int(st.kind[q])) for q in range(len(bonds)) if st.kind[q] in (1, 6)]
        G = self.G = _Geom(m, P2, style, scale, color, "skeletal", wedges=wedges)
        G.hidden = hidden.copy()  # exactly what the drawing shows
        G.labelled = st.lab > 0
        G.letters, G.cross, G.cue = [], [], False  # letters are the drawing's own; no breaks or depth cues
        G.parent = par.copy()
        ext = np.linalg.norm(np.vstack([P2[shown], P3]), axis=1) if n else np.ones(1)
        self.extent = float(max(ext.max() + max(float(G.ra1.max()) if n else 0.3, 0.3), 0.8))
        self.r3 = float((np.linalg.norm(P3 - P3.mean(0), axis=1) + G.ra1).max()) if n else 0.5
        self.size = sz = 2 * self.extent * k0 + 4.0
        _, k = _scene(0, 0, sz, Camera(*TOP), np.zeros(3), self.extent, 1.0)
        self.z0 = k0 / k  # the scene's zoom giving exactly the drawing's scale
        self.ink = _rgb([st.ink])[0]
        self.w0 = st.sz["w0"]
        self.lt = st.sz["lt"]
        self.charged = [i for i in range(n) if st.chg[i] and shown[i]]

    def scene(self, cam: Camera):
        c = Camera(cam.az, cam.el, cam.zoom * self.z0, cam.shift)
        return _scene(self.C[0] - self.size / 2, self.C[1] - self.size / 2, self.size, c, np.zeros(3), self.extent,
                      self.res)

    def state(self, v: float, k: float):
        return _state(self.G, float(v), 0.5 * self.w0 / k)

    def frame(self, v: float, cam: Camera):
        st = self.d.state
        if v <= 0:  # exactly the drawing
            paint(st)
            return
        S, k = self.scene(cam)
        _render(S, self.G, v, k, ink=self.ink, lsize=self.lt, w0=self.w0, hl=np.zeros(self.G.n, bool),
                hcol=HIGHLIGHT, labs={})
        P, ra = self.state(v, k)
        ax, ay, _ = S.proj(P[:, 0], P[:, 1], P[:, 2])
        T = copy.copy(st)
        T.P = np.stack([ax, ay], 1)
        places = {i: charge_place(T, i) for i in self.charged}  # from the letters as drawn, moving with them
        lines, letters, pairs = _fade(v, 0.5), _fade(v, 0.45), _fade(v, 0.3)
        if max(lines, letters, pairs) > 0.004:
            T.alpha = st.alpha * lines
            T.lab = st.lab * letters
            shrink = 0.45 + 0.55 * letters  # letters shrink into their balls as they fade
            T.sz = dict(st.sz, lt=st.sz["lt"] * shrink)
            T.hw = st.hw * shrink
            T.chg_a = np.zeros(len(st.chg))
            T.lp_a = [np.asarray(a) * pairs for a in st.lp_a]
            paint(T)
        self._badges(v, T, places, ax, ay, ra * k)

    def _badges(self, v, T, places, ax, ay, rpt):
        """Charges: from where the drawing writes them to a small sign at each atom's upper right (or fading)."""
        from .. import draw as _d

        for i in self.charged:
            x, y, anchor, cs, col = places[i]
            s = _charge_tex(int(T.chg[i]))
            cx = x + 0.5 * _d.texw(s, cs) if anchor == "left" else x
            if self.charges == "fade":
                a = _fade(v, 0.5)
                if a > 0.004:
                    text(s, cx, y, cs, col, alpha=a)
                continue
            w = float(_smooth(v / 0.6))
            cs1 = float(np.clip(max(0.5 * self.lt, 0.9 * rpt[i]), 5.0, 20.0))
            off = 0.72 * rpt[i] + 0.45 * cs1
            bx, by = ax[i] + off, ay[i] - off
            text(s, cx + (bx - cx) * w, y + (by - y) * w, cs + (cs1 - cs) * w, col)


class DrawnUnfold(Unfold):
    """Drawings on screen unfolding into 3D in place, as :meth:`Unfold.from_drawing` returns them.

    ``U.parts`` one
    per drawing (``.molecule`` its turned conformer); ``U.molecule`` the first's."""

    def __init__(self, drawings, size=None, camera=None, style="ball-and-stick", reverse=False, charges="badge",
                 keep_scheme=None, scale=1.0, color="element", res=3.0, ease=None, label=None, scheme=False):
        if style not in ("ball-and-stick", "sticks", "spacefill"):
            raise ValueError(f'Unfold ends in "ball-and-stick", "sticks" or "spacefill", not {style!r}')
        if charges not in ("badge", "fade"):
            raise ValueError(f'charges: "badge" or "fade", not {charges!r}')
        self.drawings = list(drawings)
        self.parts = [_Part(d, style, scale, color, res, charges) for d in self.drawings]
        self.molecule, self.G = self.parts[0].molecule, self.parts[0].G
        self.reverse, self.ease, self._label = reverse, ease, label
        e = camera if camera is not None else Camera(-90, 50)
        if size:
            z = size / max(2 * max(p.r3 * p.k0 for p in self.parts), 1e-6)
            e = Camera(e.az, e.el, e.zoom * z, e.shift)
        self.cam_end = e
        owners = {id(d.owner[0]): d.owner[0] for d in self.drawings if d.owner}
        self.rxn = next(iter(owners.values())) if len(owners) == 1 else None
        self.keep = (not scheme) if keep_scheme is None else bool(keep_scheme)
        self.show = None  # the parts of the scheme on screen (None: the drawings alone)
        if scheme and self.rxn is not None:
            self.show = ("reactants", "arrow", "products")
        self.key = {}
        for p in self.parts:
            o = p.d.owner
            if o is not None and o[0] is self.rxn:
                self.key[(o[1], o[2])] = p
        self.flat = lambda: self.frame(0.0)
        self.figure = lambda camera=None: self.frame(1.0, camera)

    def frame(self, v: float, camera: Camera | None = None):
        """Draw the state v (0: the drawings as on screen, 1: the 3D molecules); ``camera`` overrides the path's."""
        v = float(v)
        cam = camera if camera is not None else self.camera(v)
        if self.show is None:
            for p in self.parts:
                p.frame(v, cam)
            return
        from .reactions import _plus
        sc = self.rxn._placed()
        rest = 1.0 if self.keep else _fade(v, 0.5)
        for side in ("reactants", "products"):
            if side == "products" and "arrow" in self.show and rest > 0.004:
                sc.paint_arrow(self.rxn.arrow, alpha=rest)
            if side not in self.show:
                continue
            for k, st in enumerate(sc.states[side]):
                p = self.key.get((side, k))
                if p is not None:
                    p.frame(v, cam)
                elif rest > 0.004:
                    paint(st, rest)
            for s, px in sc.plus:
                if s == side and rest > 0.004:
                    _plus(px, sc.y, sc.sz, sc.ink, rest)
        for p in self.parts:  # drawings of no scheme part shown
            o = p.d.owner
            if o is None or o[1] not in self.show:
                p.frame(v, cam)

    def state(self, v: float, part: int = 0) -> tuple:
        """Atom positions $(N, 3)$ and ball radii $(N,)$ in Å at unfolding $v$, in ``U.parts[part].molecule``'s frame."""
        p = self.parts[part]
        _, k = p.scene(self.cam_end)
        return p.state(v, k)

    def bind(self, screen):
        rx = self.rxn
        whole = [e for e in ((_find(screen, rx.after), ("reactants", "arrow", "products")),
                             (_find(screen, rx.result), ("arrow", "products")),
                             (_find(screen, rx.before), ("reactants",))) if e[0] is not None] if rx else []
        own = [e for e in (_find(screen, d) for d in self.drawings) if e is not None]
        if whole:  # the scheme is on screen: it stays (or fades) round the molecules unfolding
            self.show = whole[0][1]
        on = [e for e, _ in whole] + own
        start = self.flat
        if self.show == ("reactants", "arrow", "products"):
            start = rx.after
        elif self.show == ("arrow", "products"):
            start = rx.result
        elif self.show is None and len(self.drawings) == 1:
            start = self.drawings[0]
        if self.reverse:
            return on, on, [_Entry(start)]
        return on, on, [_Entry(self.figure, lambda: self.figure(self.cam_end))]
