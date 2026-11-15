"""Curly arrows for reaction mechanisms, showing where electrons move, drawn the textbook way.

Electron pushing is how organic chemistry explains a reaction step: each curly arrow carries a pair of electrons
(or a single electron) from a lone pair or a bond to where the new bond forms or the leaving group goes. This
module draws those arrows on a reaction placed with the reactions module, and animates them; the textbooks module
uses it for its bundled mechanisms.

``chem.curly(from_, to)`` is an arrow from a lone pair, a bond or an atom of a placed reaction to an atom, a bond
or the place between two atoms where a bond will form. It is a smooth cubic Bézier curve bulging away from the
molecules, starting at the lone pair's dots or the bond's middle and stopping just short of its target, with a
full head for an electron pair (``kind="pair"``) or a one-barbed fish-hook for a single electron
(``kind="single"``)::

    rxn = chem.reaction(["hydroxide", "bromomethane"], ["methanol", "bromide"]).place(20, 40, 560, lone_pairs=True)
    oh, mebr = rxn.reactant(0), rxn.reactant(1)
    attack = chem.curly(oh.lone_pair(0), mebr.atom(1))
    leave = chem.curly(mebr.bond(1, 0), mebr.atom(0))
    sx.play(attack.animate(), leave.animate())

A curly arrow is a drawing function too, so ``sx.Create(arrow)``, ``sx.Write(arrow)`` and ``sx.FadeOut(arrow)``
work on it.
"""
from __future__ import annotations

import numpy as np

from .. import check as _check
from .. import draw as _d
from ..anim.timeline import Animation, _Entry, _find
from .flat import _pair_angles, _pairs_right, pair_distance, trim
from .reactions import Ref

__all__ = ["Curly", "curly"]

CURLY = "#1EAAF3"   # the arrows' default colour: the palette's bright blue


def curly(from_, to, kind: str = "pair", bend: float = 1.0, side: int | None = None, color: str | None = None,
          width: float | None = None) -> "Curly":
    """A curly arrow from a lone pair, bond or atom of a placed reaction to an atom, a bond or a forming bond.

    ``from_`` is ``m.lone_pair(i)``, ``m.bond(i, j)`` or ``m.atom(i)`` of a placed molecule ``m = rxn.reactant(k)``;
    ``to`` is ``m.atom(i)``, ``m.bond(i, j)``, or a pair of atoms ``(a, b)`` meaning the place between them, where a
    bond forms. ``kind`` is "pair" (a full head: two electrons move) or "single" (a fish-hook: one electron).
    ``bend`` scales the default bulge; ``side`` (+1 or -1) picks the side it bulges to (by default away from the
    molecules); ``color`` and ``width`` (in pt; by default the bond lines' width) set its look."""
    if kind not in ("pair", "single"):
        raise ValueError(f'kind must be "pair" or "single", not {kind!r}')
    return Curly(from_, to, kind, bend, side, color, width)


def _between(to) -> bool:
    return isinstance(to, (tuple, list)) and len(to) == 2 and all(isinstance(t, Ref) for t in to)


class Curly:
    """A curly arrow on a placed reaction, made by :func:`curly`; call it to draw it.

    ``c.points()`` gives its Bézier control points (in pt) as drawn now, and ``c.animate()`` an animation drawing it
    in from its tail."""

    def __init__(self, from_, to, kind="pair", bend=1.0, side=None, color=None, width=None):
        if not isinstance(from_, Ref):
            raise TypeError("from_: a lone pair, bond or atom of a placed molecule, e.g. rxn.reactant(0).atom(1)")
        if not (isinstance(to, Ref) and to.kind in ("atom", "bond")) and not _between(to):
            raise TypeError("to: an atom or bond of a placed molecule, or a pair of atoms (a, b)")
        self.src, self.dst, self.kind = from_, to, kind
        self.bend, self.side, self.color, self.width = bend, side, color, width

    def __repr__(self):
        return f"Curly({self.src!r} → {self.dst!r}, {self.kind})"

    # ---------------------------------------------------------------- geometry
    def _scheme(self):
        return self.src.mol.rxn._placed()

    def _target(self):
        """The point aimed at, its kind ("atom" | "bond"), how far short of it the tip stops, and the atoms
        involved (for the side to bulge to)."""
        sc = self._scheme()
        if _between(self.dst):
            a, b = self.dst
            pa, pb = a.mol.xy(a.idx[0]), b.mol.xy(b.idx[0])
            return (pa + pb) / 2, "bond", 0.12 * sc.B, [(a.mol, a.idx[0]), (b.mol, b.idx[0])], (pa, pb)
        r = self.dst
        if r.kind == "atom":
            i = r.idx[0]
            S = r.mol.state()
            return S.P[i].copy(), "atom", None, [(r.mol, i)], None
        i, j = r.idx
        pa, pb = r.mol.xy(i), r.mol.xy(j)
        return (pa + pb) / 2, "bond", 0.12 * sc.B, [(r.mol, i), (r.mol, j)], (pa, pb)

    def _source(self, toward, pick=None):
        """Where the tail starts, the atoms involved and (for a bond) the bond's ends."""
        sc = self._scheme()
        r = self.src
        S = r.mol.state()
        if r.kind == "pair":
            i, k = r.idx
            k = pick if pick is not None else k
            ang = list(S.lp[i])
            if not ang:  # dots not drawn: where they would be
                F = sc.flats[r.mol.side][r.mol.index]
                n = int(F.pairs[i])
                if n == 0:
                    raise ValueError(f"atom {i} ({F.el[i]}) has no lone pair")
                ang = list(_pair_angles(S, F.nb[i], i, n))
            if k is None or k == "facing":
                d = toward - S.P[i]
                k = int(np.argmax([np.cos(a - np.arctan2(d[1], d[0])) for a in ang]))
            if not 0 <= k < len(ang):
                raise IndexError(f"atom {i} has {len(ang)} lone pairs, not {k + 1}")
            a = ang[k]
            u = np.array([np.cos(a), np.sin(a)])
            lt = sc.sz["lt"]
            return S.P[i] + u * (pair_distance(lt, a) + 0.14 * lt), [(r.mol, i)], None, u
        if r.kind == "atom":
            i = r.idx[0]
            d = toward - S.P[i]
            u = d / max(float(np.hypot(*d)), 1e-9)
            return S.P[i] + u * max(trim(S, i, u), 0.12 * sc.B), [(r.mol, i)], None, None
        i, j = r.idx
        pa, pb = S.P[i], S.P[j]
        return (pa + pb) / 2, [(r.mol, i), (r.mol, j)], (pa, pb), None

    def points(self) -> np.ndarray:
        """The cubic Bézier curve as drawn now, an array of shape (4, 2): tail, two control points, tip.

        From a lone pair not named, the pair that gives the cleanest arrow is used (facing the target, clear of letters
        and charges)."""
        r = self.src
        if r.kind == "pair" and r.idx[1] is None:  # ("facing": the pair facing the target, whatever it crosses)
            S = r.mol.state()
            i = r.idx[0]
            n = len(S.lp[i]) or int(self._scheme().flats[r.mol.side][r.mol.index].pairs[i])
            T = self._target()[0]
            best = None
            for k in range(n):
                Q, cost = self._points(k)
                d, a = T - S.P[i], Q[0] - S.P[i]
                cost += 0.5 * (1 - (d @ a) / max(np.hypot(*d) * np.hypot(*a), 1e-9))  # facing the target
                if best is None or cost < best[0]:
                    best = (cost, Q)
            if best is not None:
                return best[1]
        return self._points()[0]

    def _points(self, pick=None):
        sc = self._scheme()
        B = sc.B
        T, tkind, short, tatoms, tbond = self._target()
        P0, satoms, sbond, out0 = self._source(T, pick)
        c = T - P0
        L = max(float(np.hypot(*c)), 1e-6)
        nrm = np.array([-c[1], c[0]]) / L
        # bulge away from the molecules: the side of the chord with less of them
        mols = {(a.side, a.index) for a, _ in satoms + tatoms}
        pts = np.concatenate([m.state().P[m.state().show > 0] for m in
                              {(a.side, a.index): a for a, _ in satoms + tatoms}.values()])
        del mols
        mid = (P0 + T) / 2
        if self.side is not None:
            sgn = float(np.sign(self.side)) or 1.0
        else:
            # away from the middle of the molecules involved (outside a ring forming between them), else from
            # the atoms nearest the chord
            w = float((pts.mean(0) - mid) @ nrm)
            if abs(w) > 0.15 * B:
                score = w
            else:
                near = np.exp(-(np.linalg.norm(pts - mid, axis=1) / (1.5 * B)) ** 2)
                score = float((np.sign((pts - mid) @ nrm) * near).sum())
            if out0 is not None and abs(out0 @ nrm) > 0.3:  # from a lone pair: leave the way the dots face
                score = -float(out0 @ nrm)
            sgn = -1.0 if score > 1e-6 else 1.0 if score < -1e-6 else (-1.0 if nrm[1] > 0 else 1.0)  # else above
        P0s, Ts = P0, T

        def curve(sgn, h):
            n = nrm * sgn
            P0, T = P0s, Ts
            if sbond is not None:  # from a bond: its middle, nudged to the bulging side
                e = sbond[1] - sbond[0]
                bn = np.array([-e[1], e[0]]) / max(float(np.hypot(*e)), 1e-9)
                P0 = P0 + bn * np.sign(bn @ n or 1.0) * 0.1 * B
            if tbond is not None:
                e = tbond[1] - tbond[0]
                bn = np.array([-e[1], e[0]]) / max(float(np.hypot(*e)), 1e-9)
                T = T + bn * np.sign(bn @ n or 1.0) * short
            c = T - P0
            P1 = P0 + 0.2 * c + n * h * 1.33
            P2 = T - 0.2 * c + n * h * 1.33
            if out0 is not None and out0 @ n > -0.2:  # leave the lone pair outwards, turning to the bulge
                v = 0.55 * out0 + n
                P1 = P0 + v / np.hypot(*v) * h * 1.25 + 0.15 * c
            if tkind == "atom":  # stop short of the atom: its letter, or a corner's point
                i = tatoms[0][1]
                S = tatoms[0][0].state()
                d = T - P2
                u = d / max(float(np.hypot(*d)), 1e-9)
                back = max(trim(S, i, -u), 0.0) + 0.1 * B if S.lab[i] > 0 else 0.16 * B
                T = T - u * back
                P2 = P2 - u * back * 0.5
            return np.array([P0, P1, P2, T])

        # letters and plus signs it must clear (not its own atoms)
        own = {(a.side, a.index, i) for a, i in satoms + tatoms}
        obs = [(px, sc.y) for _, px in sc.plus]
        lt = sc.sz["lt"]
        for side in ("reactants", "products"):
            for k, st in enumerate(sc.states[side]):
                for i in np.flatnonzero((st.lab > 0) & (st.show > 0)):
                    if (side, k, int(i)) not in own:
                        obs.append(tuple(st.P[i]))
                    if st.chg[i]:  # its charge, up and right of the letter (and its hydrogens)
                        right = st.hw[i] + (0.7 * lt if st.nh[i] and st.side[i] > 0 else 0.0) + 0.3 * lt
                        right += 0.36 * lt * _pairs_right(st, i)
                        obs.append((st.P[i, 0] + right, st.P[i, 1] - 0.42 * lt))
        obs = np.array(obs) if obs else np.zeros((0, 2))

        def hits(Q):
            if not len(obs):
                return 0.0
            X = _bezier(Q, 32)[1:-3]
            return float(np.maximum(0.5 * B - np.linalg.norm(X[:, None] - obs[None], axis=-1).min(0), 0).sum())

        h0 = max(0.35 * L, 0.45 * B) * self.bend
        best = None
        for sg in ((sgn,) if self.side is not None else (sgn, -sgn)):
            for grow in (1.0, 1.4, 1.9, 2.5):
                Q = curve(sg, h0 * grow)
                cost = hits(Q) / B * 4 + (grow - 1) * 0.6 + (0.0 if sg == sgn else 0.3)
                if best is None or cost < best[0]:
                    best = (cost, Q)
                if hits(Q) == 0:
                    break
        return best[1], best[0]

    # ---------------------------------------------------------------- drawing
    def __call__(self):
        self.draw()

    def draw(self, t: float = 1.0, opacity: float = 1.0):
        """Draw the arrow; with ``t`` below 1, only its first part, with the head at the tip so far."""
        if t <= 0.002 or opacity <= 0.004:
            return
        sc = self._scheme()
        Q = self.points()
        if t < 1:
            Q = _split(Q, t)
        w0 = self.width or sc.sz["w0"]
        col = self.color or CURLY
        hl = float(np.clip(0.24 * sc.B, 3.5, 10.0)) * min(1.0, t / 0.25)
        tan = Q[3] - Q[2]
        if np.hypot(*tan) < 1e-6:
            tan = Q[3] - Q[0]
        u = tan / max(float(np.hypot(*tan)), 1e-9)
        shaft = Q.copy()
        shaft[3] = Q[3] - u * 0.6 * hl  # the shaft ends inside the head
        shaft[2] = shaft[2] - u * 0.3 * hl
        op = None if opacity >= 0.999 else 100 * opacity
        d = "M{:.2f},{:.2f} C{:.2f},{:.2f} {:.2f},{:.2f} {:.2f},{:.2f}".format(*shaft.ravel())
        look = {"fill": None, "stroke": col, "width": w0, "cap": "round", "join": "round", "dash": None}
        if op is not None:
            look["opacity"] = op
        poly = _bezier(shaft, 24)
        _check.add(_check.Item("line", (*poly.min(0) - w0 / 2, *poly.max(0) + w0 / 2), _d._origin(), pieces=[poly]))
        _d.session().queue("path.create", d=d, closed=False, appearance=look)
        # the head: full for a pair, one barb (on the outside of the curve) for a single electron
        nrm = np.array([-u[1], u[0]])
        bulge = (Q[1] + Q[2]) / 2 - (Q[0] + Q[3]) / 2
        out = 1.0 if nrm @ bulge > 0 else -1.0
        tip = Q[3]
        back = tip - u * hl
        wing = 0.38 * hl
        notch = tip - u * 0.7 * hl
        if self.kind == "pair":
            P = [tip, back + nrm * wing, notch, back - nrm * wing]
        else:
            P = [tip, back + nrm * wing * out, notch]
        _d.poly(np.array(P), closed=True, fill=col, stroke=col, width=0.3 * w0, opacity=op)

    def animate(self, ease=None) -> "CurlyIn":
        """The arrow drawn in from its tail, its head riding at the tip; it stays."""
        return CurlyIn(self, ease)


class CurlyIn(Animation):
    """The animation behind ``sx.play(c.animate())``: curly arrow ``c`` drawn from its tail to its head."""

    def __init__(self, c: Curly, ease=None):
        self.c, self.ease = c, ease

    @property
    def label(self) -> str:
        return "Curly"

    def bind(self, screen):
        e = _find(screen, self.c)
        return ([e], [e], [_Entry(self.c)]) if e is not None else ([], [], [_Entry(self.c)])

    def draw(self, u):
        self.c.draw(float(u))


def _bezier(Q, n: int) -> np.ndarray:
    t = np.linspace(0, 1, n)[:, None]
    return ((1 - t) ** 3 * Q[0] + 3 * (1 - t) ** 2 * t * Q[1] + 3 * (1 - t) * t ** 2 * Q[2] + t ** 3 * Q[3])


def _split(Q, t: float) -> np.ndarray:
    """The first part of a cubic Bézier curve, for parameters from $0$ to $t$ (de Casteljau's algorithm)."""
    a = Q[0] + (Q[1] - Q[0]) * t
    b = Q[1] + (Q[2] - Q[1]) * t
    c = Q[2] + (Q[3] - Q[2]) * t
    d = a + (b - a) * t
    e = b + (c - b) * t
    return np.array([Q[0], a, d, d + (e - d) * t])
