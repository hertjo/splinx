"""A molecule's 2D structure drawing unfolding into its 3D shape (and back).

The 3D conformer is first turned (rigidly, so its chirality stays) to lie as close as possible to the drawing laid
in the plane, scaled to the conformer's bond lengths and mirrored if that fits better (Kabsch): the drawing stays
upright on the page and every atom moves as little as it can. Then each frame interpolates the atoms from the
plane to the conformer while lines thicken into sticks, corners and letters become shaded balls, hidden
hydrogens grow out of their atoms, a ring's inner double-bond line slides into a pair of sticks and the colours
blend from ink to the elements' colours (in OKLab). The camera looks straight at the drawing, then tilts.
"""
from __future__ import annotations

import numpy as np

from ..anim.timeline import Animation, Camera3D, _Entry, _find
from ..three.scene import Camera, orbit
from .layout import fit_to_drawing
from .render import HIGHLIGHT, TOP, _Geom, _line_width, _render, _rgb, _scene, _smooth, _state
from .render import _wedges
from .structures import Molecule

__all__ = ["Unfold", "align2d", "to_2d", "to_3d"]


def align2d(mol: Molecule) -> Molecule:
    """A copy of ``mol`` turned so its heavy atoms lie as close as possible to its 2D drawing in the xy plane:
    ``coords`` the turned conformer, ``coords2d`` the drawing (:meth:`Molecule.layout2d`, mirrored if that fits
    better, with its wedge flags), both in Å and centred on the heavy atoms."""
    L, redrawn = mol._layout()
    heavy = np.array([e != "H" for e in mol.elements], bool)
    use = heavy if heavy.sum() >= 3 else np.ones(len(mol), bool)
    Xr, Y, flip = fit_to_drawing(mol.coords, L, use)
    st = None if redrawn else mol.stereo
    if st is not None and flip < 0:  # the drawing mirrored: its wedges point the other way
        st = np.sign(st) * np.where(np.abs(st) == 1, 6, np.where(np.abs(st) == 6, 1, 0))
    out = Molecule(mol.elements, Xr, mol.bonds, mol.orders, name=mol.name, comment=mol.comment, coords2d=Y[:, :2],
                   stereo=st if st is not None and st.any() else None, charges=mol.charges)
    out._final2d = True  # already the drawing: never redrawn
    out._redrawn = redrawn or mol._redrawn
    return out


class Unfold(Animation):
    """``sx.play(chem.Unfold(m, x, y, size))``: the 2D drawing of ``m`` (``start``: "skeletal" or "structural")
    turns into the 3D molecule (``style``: "ball-and-stick", "sticks" or "spacefill") seen from ``camera``
    (default az -90°, el 50°: the drawing tilted back). ``reverse=True``: 3D → 2D.

    ``U.flat`` draws the 2D drawing and ``U.figure(camera=None)`` the 3D molecule, with the same placement: add
    ``U.flat`` to hold the drawing before (the play takes it over); ``U.orbit(turns=1)`` is a ``Camera3D`` turning
    the 3D molecule on from where the unfolding ends. ``U.molecule`` is the aligned copy (:func:`align2d`)."""

    def __init__(self, mol: Molecule, x: float, y: float, size: float, style: str = "ball-and-stick",
                 camera: Camera | None = None, start: str = "skeletal", reverse: bool = False, ink: str | None = None,
                 color="element", scale: float = 1.0, highlight=None, highlight_color: str = HIGHLIGHT,
                 label_size: float | None = None, res: float = 3.0, ease=None, label: str | None = None):
        from .. import draw as _d

        if style not in ("ball-and-stick", "sticks", "spacefill"):
            raise ValueError(f'Unfold ends in "ball-and-stick", "sticks" or "spacefill", not {style!r}')
        if start not in ("skeletal", "structural"):
            raise ValueError(f'Unfold starts from "skeletal" or "structural", not {start!r}')
        self.molecule = m = align2d(mol)
        self.x, self.y, self.size, self.res = x, y, size, res
        self.reverse, self.ease, self._label = reverse, ease, label
        self.cam_end = camera if camera is not None else Camera(-90, 50)
        self.G = G = _Geom(m, np.c_[m.coords2d, np.zeros(len(m))], style, scale, color, start,
                           depth=m.coords[:, 2] if m.is_3d() else None, wedges=_wedges(m, m.coords2d, True),
                           deep=m._redrawn)
        shown2d = G.P2[~G.hidden]
        both = np.vstack([shown2d, G.P3]) if len(m) else np.zeros((1, 3))
        self.center = (both.min(0) + both.max(0)) / 2
        r3 = np.linalg.norm(G.P3 - self.center, axis=1) + np.maximum(G.ra1, 0.3) if len(m) else np.ones(1)
        r2 = np.linalg.norm(shown2d - self.center, axis=1) + 0.6 if len(shown2d) else np.ones(1)
        self.extent = float(max(r3.max(), r2.max()))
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
        """Atom positions (N, 3) and ball radii (N,) in Å at unfolding v (0 ≤ v ≤ 1), in ``U.molecule``'s frame."""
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
    """``Unfold(mol, x, y, size, **kw)``: the 2D drawing becomes the 3D molecule."""
    return Unfold(mol, x, y, size, **kw)


def to_2d(mol: Molecule, x: float, y: float, size: float, **kw) -> Unfold:
    """``Unfold(mol, x, y, size, reverse=True, **kw)``: the 3D molecule folds flat into its 2D drawing."""
    return Unfold(mol, x, y, size, reverse=True, **kw)
