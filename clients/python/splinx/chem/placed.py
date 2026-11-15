"""A molecule's 2D structure drawing as placed on the page, the representation every textbook-style drawing uses.

Use this module when a molecule should appear the way a textbook or a reaction scheme draws it, and when that
picture is later to be animated, faded or unfolded into 3D. Reaction schemes (:mod:`splinx.chem.reactions`), the
bundled textbook reactions and :class:`~splinx.chem.Unfold` all build on the same placed drawing.

A :class:`Drawing2D` holds where each atom is (pt), its bonds (orders, wedges and hashes, which lines show), each
atom's label (a letter or a corner, its written-out hydrogens), charges, lone pairs, colours and the line width and
letter size of its bond length. It is drawn by one renderer (:func:`splinx.chem.flat.paint`), so a molecule drawn
by :func:`drawing`, a reaction scheme's molecule (``rxn.product(0).drawing()``) and a textbook reaction's look the
same for the same inputs, and the unfolding into 3D (:meth:`Drawing2D.unfold`) starts from exactly the picture on
screen::

    d = chem.drawing(chem.molecule("caffeine"), 20, 20, 200, lone_pairs=True)
    sx.add(d)                     # a drawing function: sx.add, sx.FadeIn, transitions
    sx.play(d.unfold(), duration=3)
"""
from __future__ import annotations

import numpy as np

from .flat import Flat, State, paint
from .structures import Molecule

__all__ = ["Drawing2D", "drawing"]


class Drawing2D:
    """One molecule drawn flat and placed on the page, ready to be drawn, animated or unfolded into 3D.

    Call it (or ``d.draw()``) to draw it. ``molecule``; ``positions`` an $(N, 2)$ array in pt, page coordinates (y down); ``bond`` the bond length (pt); ``shown``,
    ``letters`` (atoms written as letters), ``hydrogens`` (implicit hydrogens written with each letter),
    ``charges``, ``lone_pairs`` (the directions of each atom's pairs, radians) and ``box`` (x, y, w, h).
    ``state`` is the full description :func:`~splinx.chem.flat.paint` draws; ``owner`` is (reaction, side, index)
    for a molecule of a placed reaction scheme, else None."""

    def __init__(self, molecule: Molecule, flat: Flat, state: State, origin=(0.0, 0.0), owner=None):
        self.molecule, self.flat, self.state = molecule, flat, state
        self.origin = (float(origin[0]), float(origin[1]))  # where the flat drawing's (0, 0) lies, pt
        self.owner = owner

    def __repr__(self):
        m = self.molecule
        where = f" ({self.owner[1][:-1]} {self.owner[2]})" if self.owner else ""
        return f"<Drawing2D {m.name or m.formula()}{where}, bond {self.bond:.1f} pt>"

    def __call__(self):
        paint(self.state)

    def draw(self, opacity: float = 1.0):
        """Draw it (at ``opacity``, 0–1)."""
        paint(self.state, opacity)

    # ---------------------------------------------------------------- what it shows
    @property
    def bond(self) -> float:
        return float(self.state.sz["B"])

    @property
    def positions(self) -> np.ndarray:
        return self.state.P.copy()

    @property
    def shown(self) -> np.ndarray:
        return self.state.show > 0

    @property
    def letters(self) -> np.ndarray:
        return self.state.lab > 0

    @property
    def hydrogens(self) -> np.ndarray:
        return self.state.nh.copy()

    @property
    def charges(self) -> np.ndarray:
        return self.state.chg.copy()

    @property
    def lone_pairs(self) -> list:
        return [np.asarray(a).copy() for a in self.state.lp]

    @property
    def box(self) -> tuple:
        """(x, y, w, h) pt: the drawing with its letters, charges and lone pairs."""
        F, B = self.flat, self.bond
        lp = [i for i in range(F.n) if len(self.state.lp[i])]
        x0, y0, x1, y1 = F.box(lp)
        ox, oy = self.origin
        return (ox + B * x0, oy - B * y1, B * (x1 - x0), B * (y1 - y0))

    def unfold(self, **kw):
        """:meth:`Unfold.from_drawing(self, **kw) <splinx.chem.Unfold.from_drawing>`: this drawing unfolding into
        the 3D molecule, starting from exactly this picture."""
        from .unfold import Unfold
        return Unfold.from_drawing(self, **kw)


def drawing(mol: Molecule, x: float, y: float, size: float, style: str = "skeletal", lone_pairs=False,
            hydrogens=(), ink: str | None = None, color: bool = True, bond: float | None = None,
            turn=None) -> Drawing2D:
    r"""Lay out a molecule the way reaction schemes draw it, centred in a square on the page.

    ``mol`` is centred in the square (x, y, size, size): skeletal (or
    ``style="structural"``: every atom written out) in ``ink``, heteroatoms as letters in their colours
    (``color=False``: in ink too) with their hydrogens, charges, ``lone_pairs`` as dots (True, or atom indices),
    ``hydrogens``: atoms (indices) written out with their bond. ``bond``: the bond length in pt (default: the
    drawing fills the square, at most $\mathit{size}/2.5$); ``turn``: a $2 \times 2$ rotation of the layout. Returns the
    :class:`Drawing2D` (call it to draw it; ``.unfold()`` turns it into 3D)."""
    if not isinstance(mol, Molecule):
        raise TypeError(f"drawing() takes a Molecule, not {type(mol).__name__}")
    F = Flat(mol, style, turn=turn, explicit=tuple(int(i) for i in hydrogens))
    lp = lone_pairs if lone_pairs in (True, False, None) else [int(i) for i in np.asarray(lone_pairs).reshape(-1)]
    x0, y0, x1, y1 = F.box(lp)
    w, h = max(x1 - x0, 1e-6), max(y1 - y0, 1e-6)
    B = float(bond) if bond is not None else min(size / max(w, h), size / 2.5)
    ox = x + size / 2 - (x0 + x1) / 2 * B
    oy = y + size / 2 + (y0 + y1) / 2 * B
    return Drawing2D(mol, F, F.state(ox, oy, B, ink, lp, color), (ox, oy))
