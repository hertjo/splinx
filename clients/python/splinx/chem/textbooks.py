"""Textbook reactions, bundled (no network): each a reaction drawn the way textbooks draw it, with its
electron-pushing arrows, ready to show and to play::

    sn2 = chem.textbook("sn2").place(20, 60, 560)
    sn2.play()                         # the arrows draw in, hold, then the reaction (with its transition state)

* ``"sn2"``: hydroxide + bromomethane → methanol + bromide. Hydroxide comes in from the back of the carbon, opposite
  the bromine; its lone pair attacks the carbon while the C–Br bond's pair leaves to bromine. The transition
  state is held in brackets (‡, partial bonds dashed, δ− on O and Br) and the three C–H bonds flip like an
  umbrella (the Walden inversion: the wedge and hash change sides).
* ``"diels-alder"``: butadiene (s-cis) + ethylene → cyclohexene. Three arrows round the ring: ethylene's π bond to
  C1, C1=C2's π bond into C2–C3, C3=C4's π bond to the far ethylene carbon.
* ``"acid-base"``: acetic acid + hydroxide → acetate + water. Hydroxide's lone pair takes the acid's proton; the O–H
  bond's pair stays on oxygen.
* ``"esterification"``: Fischer esterification, acetic acid + ethanol ⇌ ethyl acetate + water (H₂SO₄, heat): the
  scheme, with the atom mapping the labelling experiments found (the ester's oxygen is ethanol's).
"""
from __future__ import annotations

import numpy as np

from .. import draw as _d
from .mechanism import curly
from .reactions import reaction
from .sources import example
from .structures import Molecule

__all__ = ["Mechanism", "textbook"]

NAMES = ("sn2", "diels-alder", "acid-base", "esterification")


def _at(deg: float, r: float = 1.0) -> tuple:
    return (r * np.cos(np.radians(deg)), r * np.sin(np.radians(deg)))


def _drawn(name: str, xy: dict, wedges: dict | None = None) -> Molecule:
    """A bundled molecule drawn by hand: ``xy`` {atom: (x, y)} in bond lengths (the rest keep their places),
    ``wedges`` {(narrow atom, wide atom): 1 solid | 6 hashed}."""
    m = example(name)
    L = m.layout2d()
    b = float(np.median([np.linalg.norm(L[i] - L[j]) for i, j in m.bonds.tolist()
                         if m.elements[i] != "H" and m.elements[j] != "H"] or [1.0]))
    L = L / b
    for i, p in xy.items():
        L[i] = p
    stereo = np.zeros(len(m.bonds), int)
    for (c, w), kind in (wedges or {}).items():
        for k, (i, j) in enumerate(m.bonds.tolist()):
            if (i, j) == (c, w):
                stereo[k] = kind
            elif (i, j) == (w, c):
                stereo[k] = -kind
    out = Molecule(m.elements, m.coords, m.bonds, m.orders, name=m.name, coords2d=L, charges=m.charges,
                   stereo=stereo if stereo.any() else None)
    out._final2d = True  # drawn as given
    return out


class Mechanism:
    """A textbook reaction: ``reaction`` (a :class:`~splinx.chem.Reaction`), its curly ``arrows``, whether it
    holds its transition state (``ts``) and how it is placed by default. ``place`` / ``draw`` like a reaction's
    (the arrows drawn on the reactants); ``play()`` adds the whole story to the animation."""

    def __init__(self, name: str, rxn, arrows: list, look: dict, ts: bool = False, text: str = ""):
        self.name, self.reaction, self.arrows, self.ts, self.text = name, rxn, arrows, ts, text
        self._look = look
        self.before = lambda: (rxn.draw(show=("reactants",)), [a() for a in self.arrows])
        self.after = rxn.after

    def __repr__(self):
        return f"Mechanism({self.name!r}: {self.reaction!r}, {len(self.arrows)} arrows)"

    def place(self, x: float, y: float, width: float, **look) -> "Mechanism":
        """Place the reaction (:meth:`~splinx.chem.Reaction.place`; the mechanism's own look unless overridden)."""
        self.reaction.place(x, y, width, **{**self._look, **look})
        return self

    def draw(self, x: float | None = None, y: float | None = None, width: float | None = None, arrows=True,
             **look):
        """The scheme with its curly arrows on the reactants."""
        if x is not None:
            self.place(x, y, width, **look)
        S = self.reaction.draw()
        if arrows:
            for a in self.arrows:
                a()
        return S

    def animate(self, **kw):
        """The reaction's play (:meth:`~splinx.chem.Reaction.animate`), with its transition state held when the
        mechanism has one."""
        kw.setdefault("ts", self.ts)
        return self.reaction.animate(**kw)

    def unfold(self, which="products", keep_scheme: bool = False, **kw):
        """The reaction's molecules unfolding into 3D in place, from exactly the scheme its play ends on
        (:meth:`~splinx.chem.Reaction.unfold`): ``sn2.play(); sx.play(sn2.unfold(), duration=3)``."""
        return self.reaction.unfold(which, keep_scheme=keep_scheme, **kw)

    def play(self, arrows: float = 0.8, hold: float = 1.6, react: float = 5.0, end: float = 1.0):
        """Add the story to the animation (``sx.play``): the reactants, each curly arrow drawn in (``arrows``
        s), a ``hold`` to read them, the arrows fading as the reaction plays (``react`` s), a last hold."""
        rxn = self.reaction
        _d.add(rxn.before)
        for a in self.arrows:
            _d.play(a.animate(), duration=arrows)
        _d.wait(hold)
        if self.arrows:
            _d.play(*[_d.FadeOut(a) for a in self.arrows], duration=0.35)
        _d.play(self.animate(), duration=react)
        _d.wait(end)


def textbook(name: str) -> Mechanism:
    """A bundled textbook reaction with its mechanism: "sn2", "diels-alder", "acid-base" or "esterification"
    (see :mod:`splinx.chem.textbooks`)."""
    key = name.lower().replace("_", "-").replace(" ", "-")
    key = {"sn-2": "sn2", "dielsalder": "diels-alder", "fischer": "esterification",
           "fischer-esterification": "esterification", "acid-base-reaction": "acid-base"}.get(key, key)
    if key == "sn2":
        oh = _drawn("hydroxide", {0: (0.0, 0.0), 1: (-1.0, 0.0)})
        # CH3Br: carbon in the middle, Br to the right, the hydrogens an umbrella to the left (wedge, hash)
        mebr = _drawn("bromomethane", {1: (0.0, 0.0), 0: (1.0, 0.0), 2: _at(110), 3: _at(205), 4: _at(255)},
                      {(1, 3): 1, (1, 4): 6})
        # methanol after the inversion: the umbrella opened to the right (half way, the transition state's
        # hydrogens stand one up, the wedge down left, the hash down right)
        meoh = _drawn("methanol", {1: (0.0, 0.0), 0: (-1.0, 0.0), 2: _at(70), 3: _at(285), 4: _at(335),
                                   5: (-1.6, 0.4)}, {(1, 3): 1, (1, 4): 6})
        br = example("bromide")
        rxn = reaction([oh, mebr], [meoh, br], above="H₂O", name="SN2")
        o, c = rxn.reactant(0), rxn.reactant(1)
        arrows = [curly(o.lone_pair(0, "facing"), c.atom(1), bend=0.35), curly(c.bond(1, 0), c.atom(0))]
        p = rxn.product(0)
        look = dict(lone_pairs=[o.atom(0), c.atom(0), p.atom(0), rxn.product(1).atom(0)], plus=False,
                    hydrogens=[c.atom(2), c.atom(3), c.atom(4), p.atom(2), p.atom(3), p.atom(4)])
        return Mechanism("sn2", rxn, arrows, look, ts=True, text="backside attack, Walden inversion")
    if key == "diels-alder":
        diene = example("butadiene")
        ene = _drawn("ethylene", {0: (0.0, 0.5), 1: (0.0, -0.5), 2: (0.5, 1.0), 3: (-0.5, 1.0), 4: (0.5, -1.0),
                                  5: (-0.5, -1.0)})
        rxn = reaction([diene, ene], [example("cyclohexene")], above="Δ", name="Diels–Alder")
        d, e = rxn.reactant(0), rxn.reactant(1)
        # butadiene 3=1-2=4 (C1 = atom 2, C4 = atom 3); ethylene's atom 0 bonds to C1, atom 1 to C4
        arrows = [curly(e.bond(0, 1), d.atom(2)), curly(d.bond(2, 0), d.bond(0, 1)), curly(d.bond(1, 3), e.atom(1))]
        return Mechanism("diels-alder", rxn, arrows, dict(plus=False), ts=False, text="[4+2] cycloaddition")
    if key == "acid-base":
        acid = example("acetic acid")
        oh = _drawn("hydroxide", {0: (0.0, 0.0), 1: (1.0, 0.0)})
        rxn = reaction([acid, oh], [example("acetate"), example("water")], name="acid–base",
                       mapping={(0, 7): (1, 1), (1, 0): (1, 0), (0, 0): (0, 0)})
        a, h = rxn.reactant(0), rxn.reactant(1)
        arrows = [curly(h.lone_pair(0), a.atom(7)), curly(a.bond(0, 7), a.atom(0))]
        look = dict(lone_pairs=[a.atom(0), h.atom(0), rxn.product(0).atom(0), rxn.product(1).atom(0)],
                    hydrogens=[a.atom(7), h.atom(1), rxn.product(1).atom(1), rxn.product(1).atom(2)], plus=False)
        return Mechanism("acid-base", rxn, arrows, look, ts=False, text="proton transfer")
    if key == "esterification":
        rxn = reaction("acetic acid + ethanol <=> ethyl acetate + water", above="H₂SO₄", below="Δ",
                       mapping={(0, 0): (1, 0)}, name="Fischer esterification")
        return Mechanism("esterification", rxn, [], {}, ts=False, text="the ester's oxygen is the alcohol's")
    raise KeyError(f"no textbook reaction {name!r} (have: {', '.join(NAMES)})")
