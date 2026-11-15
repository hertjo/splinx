"""A reaction scheme animated the way a lecture animates it, the reaction in place and then the product across.

This module is the machinery behind :meth:`splinx.chem.Reaction.animate`: it turns a placed scheme into an
animation in which the reactants become the product where they are drawn, and the product then moves to its side
of the arrow. Most users call ``rxn.animate()`` rather than this module directly. The animation runs in two parts.

1. **In place.** The reactants slide together where they are drawn (each along a small arc) while the bonds that
   break shrink back to their atoms, the bonds that form grow out of theirs, a double bond's second line slides
   into the first (or out of it), hydrogens on one atom swing about it, letters whose hydrogens or charge change
   cross-fade and lone pairs used up fade. The transformation itself is what the eye sees, and it ends in the
   product drawn where the reactants were, left of the arrow.
2. **Across.** The product rises into a lane below the arrow (or above it, whichever side has no conditions),
   glides along it past the arrow, never crossing the arrow, its conditions or the reactants, and settles into
   its place. The arrow draws in as it passes and its conditions fade in; the reactants (``keep``) come back in
   their place once the product has left it, so no letter is ever drawn twice at one spot.

Atoms are paired by the reaction's atom mapping (:mod:`splinx.chem.atommap`); atoms with no partner drift off
fading (or drift in). Every frame is a :class:`~splinx.chem.flat.State` painted like the still schemes, so the
first frame is the reactants' drawing and the last the whole scheme.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _d
from ..anim.timeline import Animation, _Entry, _find
from .flat import State, paint, text
from .reactions import _plus

__all__: list = []  # Reaction.animate builds these

# windows of the play (0–1). In place: bonds breaking, atoms moving, orders changing, letters swapping, bonds
# forming, lone pairs going and coming. Across: the product rising into its lane, gliding, settling.
BREAK, TRAVEL, ORDER, LABEL, FORM = (0.04, 0.28), (0.0, 0.48), (0.16, 0.4), (0.2, 0.38), (0.22, 0.46)
PAIRS_OUT, PAIRS_IN = (0.14, 0.32), (0.3, 0.46)
RISE, GLIDE, SETTLE = (0.5, 0.64), (0.58, 0.9), (0.86, 1.0)
ARROW, CONDITIONS, BACK = (0.6, 0.92), (0.84, 1.0), (0.64, 1.0)
PLAIN = dict(BREAK=BREAK, FORM=FORM, ORDER=ORDER, LABEL=LABEL, CHG_OUT=(0.0, 0.1), CHG_IN=(0.34, 0.48), PAIRS_OUT=PAIRS_OUT,
             PAIRS_IN=PAIRS_IN, RISE=RISE, GLIDE=GLIDE, SETTLE=SETTLE, ARROW=ARROW, CONDITIONS=CONDITIONS,
             BACK=BACK, PLUS_IN=(0.34, 0.48), PLUS_OUT=(0.0, 0.14))
# with the transition state held in place: bonds half made and half broken (dashed), partial charges, brackets
TS = dict(BREAK=(0.36, 0.44), FORM=(0.11, 0.19), ORDER=(0.12, 0.44), LABEL=(0.36, 0.46), CHG_OUT=(0.08, 0.18),
          CHG_IN=(0.4, 0.5), PAIRS_OUT=(0.08, 0.18), PAIRS_IN=(0.38, 0.5), RISE=(0.56, 0.68), GLIDE=(0.62, 0.9),
          SETTLE=(0.86, 1.0), ARROW=(0.64, 0.92), CONDITIONS=(0.84, 1.0), BACK=(0.68, 1.0), PLUS_IN=(0.42, 0.54),
          PLUS_OUT=(0.0, 0.1), DASH_IN=(0.1, 0.18), DASH_OUT=(0.36, 0.46), HOLD=(0.18, 0.4), MARKS=(0.17, 0.23),
          MARKS_OUT=(0.34, 0.4))


def _win(m: float, w) -> float:
    x = min(max((m - w[0]) / (w[1] - w[0]), 0.0), 1.0)
    return x * x * (3 - 2 * x)


def _pair_lines(A: list, B: list) -> list:
    """Lines of a bond at its two ends paired: [(lat0, lat1, inner0, inner1, alpha0, alpha1)]. A line without a
    partner slides into its nearest line, fading (a double bond's second line merging into the first), or out of
    it."""
    A = sorted(A, key=lambda t: t[0])
    B = sorted(B, key=lambda t: t[0])
    if len(A) == len(B):
        return [(a[0], b[0], float(a[1]), float(b[1]), a[2], b[2]) for a, b in zip(A, B)]
    flip = len(A) < len(B)
    long, short = (B, A) if flip else (A, B)
    claimed, out = set(), []
    for ln in sorted(long, key=lambda t: min(abs(t[0] - s[0]) for s in short)):
        k = min(range(len(short)), key=lambda q: abs(short[q][0] - ln[0]))
        s = short[k]
        keep = k not in claimed
        claimed.add(k)
        if flip:  # a line appears
            out.append((s[0], ln[0], float(s[1]), float(ln[1]), s[2] if keep else 0.0, ln[2]))
        else:
            out.append((ln[0], s[0], float(ln[1]), float(s[1]), ln[2], s[2] if keep else 0.0))
    return out


def _turn(a0: float, a1: float, t: float) -> float:
    d = (a1 - a0 + np.pi) % (2 * np.pi) - np.pi
    return a0 + d * t


class ReactionMorph(Animation):
    """The animation of a placed reaction scheme, made by ``rxn.animate()`` and played with ``sx.play``.

    See :meth:`splinx.chem.Reaction.animate` for its options and the module for how it moves."""

    def __init__(self, rxn, keep: bool = True, arrow: bool = True, arc: float = 1.0, ease=None,
                 label: str | None = None, lane: str | None = None, ts: bool = False):
        self.rxn, self.keep, self.arrow, self.arc = rxn, keep, arrow, arc
        self.ts, self.W = ts, (TS if ts else PLAIN)
        self.ease = "linear" if ease is None else ease
        self._label = label
        self.scheme = sc = rxn._placed()
        S0 = State.merge(sc.states["reactants"])
        S1 = State.merge(sc.states["products"])
        self.S0, self.S1 = S0, S1
        off0 = np.cumsum([0] + [len(s.P) for s in sc.states["reactants"]])
        off1 = np.cumsum([0] + [len(s.P) for s in sc.states["products"]])
        frag0 = np.repeat(np.arange(len(off0) - 1), np.diff(off0))
        frag1 = np.repeat(np.arange(len(off1) - 1), np.diff(off1))
        g0 = lambda nm: int(off0[nm[0]] + nm[1])  # noqa: E731
        g1 = lambda nm: int(off1[nm[0]] + nm[1])  # noqa: E731
        pair = {g0(k): g1(v) for k, v in rxn.mapping.items()}
        n0, n1 = len(S0.P), len(S1.P)
        r_of, p_of = [], []
        for r in range(n0):
            r_of.append(r)
            p_of.append(pair.get(r, -1))
        taken = set(pair.values())
        for p in range(n1):
            if p not in taken:
                r_of.append(-1)
                p_of.append(p)
        r_of, p_of = np.array(r_of, int), np.array(p_of, int)
        self.r_of, self.p_of = r_of, p_of
        U = self.U = len(r_of)
        u_of_r = {int(r): k for k, r in enumerate(r_of) if r >= 0}
        u_of_p = {int(p): k for k, p in enumerate(p_of) if p >= 0}
        B = sc.B
        # positions at both ends; partners missing: drift (away from their molecule, down a little)
        P0, P1 = np.zeros((U, 2)), np.zeros((U, 2))
        for k in range(U):
            r, p = r_of[k], p_of[k]
            if r >= 0:
                P0[k] = S0.P[r]
            if p >= 0:
                P1[k] = S1.P[p]
        # the product first forms in place: the products' drawing moved left by D, onto the reactants (and left
        # of the arrow), then carried by D along a lane to its place
        both = (r_of >= 0) & (p_of >= 0)
        heavy = np.array([e != "H" for e in (S0.el[r] if r >= 0 else S1.el[p] for r, p in zip(r_of, p_of))])
        use = both & heavy if (both & heavy).any() else both
        Dx = float(P1[use, 0].mean() - P0[use, 0].mean()) if use.any() else 0.0
        prod = p_of >= 0
        shown1 = np.array([S1.show[p] > 0 if p >= 0 else False for p in p_of])
        bx1 = float(P1[shown1, 0].max()) + 0.6 * B if shown1.any() else 0.0
        Dx = max(Dx, bx1 - sc.x0 + 0.4 * B)  # formed clear of the arrow
        self.D = np.array([Dx, 0.0])
        self.Pslot = P1.copy()
        P1[prod] -= self.D
        for k in range(U):
            r, p = r_of[k], p_of[k]
            if p < 0:
                c = S0.P[frag0 == frag0[r]].mean(0)
                d = S0.P[r] - c
                d = d / np.hypot(*d) if np.hypot(*d) > 1e-6 else np.array([0.0, 1.0])
                P1[k] = S0.P[r] + (d + np.array([0.0, 0.6])) * 0.9 * B
            if r < 0:
                c = S1.P[frag1 == frag1[p]].mean(0)
                d = S1.P[p] - c
                d = d / np.hypot(*d) if np.hypot(*d) > 1e-6 else np.array([0.0, -1.0])
                P0[k] = P1[k] + (d - np.array([0.0, 0.6])) * 0.9 * B
        show0 = np.array([S0.show[r] if r >= 0 else 0.0 for r in r_of])
        show1 = np.array([S1.show[p] if p >= 0 else 0.0 for p in p_of])
        # parents (the one neighbour) of hydrogens, as union atoms; hidden ones sit on their parent
        def parent(S, i, u_of):
            for q in range(len(S.a)):
                if S.a[q] == i:
                    return u_of.get(int(S.b[q]), -1)
                if S.b[q] == i:
                    return u_of.get(int(S.a[q]), -1)
            return -1
        el = [S0.el[r] if r >= 0 else S1.el[p] for r, p in zip(r_of, p_of)]
        par0 = np.array([parent(S0, r, u_of_r) if r >= 0 and el[k] == "H" else -1 for k, r in enumerate(r_of)])
        par1 = np.array([parent(S1, p, u_of_p) if p >= 0 and el[k] == "H" else -1 for k, p in enumerate(p_of)])
        for k in range(U):
            if el[k] == "H" and show0[k] == 0 and par0[k] >= 0:
                P0[k] = P0[par0[k]]
            if el[k] == "H" and show1[k] == 0 and par1[k] >= 0:
                P1[k] = P1[par1[k]]
        self.P0, self.P1, self.show0, self.show1, self.el = P0, P1, show0, show1, el
        # the lane: below the arrow unless conditions are written there (and not above)
        if lane is None:
            lane = "above" if sc.below and not sc.above else "below"
        if lane not in ("above", "below"):
            raise ValueError(f'lane must be "above" or "below", not {lane!r}')
        sgn = 1.0 if lane == "below" else -1.0
        text_h = sum(_d.texbox(t, sc.cs)["h"] for t in (sc.below if sgn > 0 else sc.above))
        y = sc.y
        prod_y = (self.Pslot[shown1, 1] - y) * sgn if shown1.any() else np.zeros(1)
        shown0 = S0.show > 0
        reac_y = (S0.P[shown0, 1] - y) * sgn if shown0.any() else np.zeros(1)
        pad = 0.55 * B   # letters and dots around the atoms
        clear = max(float(reac_y.max()) + pad, sc.lift + text_h + 0.1 * B)  # below the reactants and the text
        self.rise = sgn * (clear + 0.3 * B - (float(prod_y.min()) - pad))
        # letters: the same at both ends, or cross-faded (ghost atoms carry the old and the new letter)
        def key(S, i):
            return (S.lab[i] > 0, S.el[i], int(S.nh[i]), int(S.side[i]) if S.nh[i] else 0)
        # partial charges at the transition state: where a charge comes or goes
        self.delta = [(k, int(np.sign(S0.chg[r] if S0.chg[r] else S1.chg[p]))) for k, (r, p) in
                      enumerate(zip(r_of, p_of)) if r >= 0 and p >= 0 and S0.chg[r] != S1.chg[p]]
        self.ghosts = []   # (union atom, which end 0 | 1)
        self.lab_mode = np.zeros(U, int)  # 0 steady, 1 cross-fade (via ghosts)
        self.chg = np.zeros(U, int)
        self.chg_fade = np.zeros(U)    # +1 a charge appears, -1 it goes, 0 steady
        for k in range(U):
            r, p = r_of[k], p_of[k]
            if r < 0 or p < 0:
                c = S0.chg[r] if r >= 0 else S1.chg[p]
                self.chg[k] = c
                continue
            same = key(S0, r) == key(S1, p)
            c0, c1 = int(S0.chg[r]), int(S1.chg[p])
            if same and (c0 == c1 or c0 == 0 or c1 == 0):
                self.chg[k] = c0 or c1
                self.chg_fade[k] = 0 if c0 == c1 else (1 if c0 == 0 else -1)
            else:
                self.lab_mode[k] = 1
                self.ghosts += [(k, 0), (k, 1)]
        # lone pairs at both ends, paired by direction
        self.lps = []
        for k in range(U):
            a0 = list(S0.lp[r_of[k]]) if r_of[k] >= 0 else []
            a1 = list(S1.lp[p_of[k]]) if p_of[k] >= 0 else []
            pairs = []
            free1 = list(range(len(a1)))
            for x in a0:
                if free1:
                    j = min(free1, key=lambda q: abs((a1[q] - x + np.pi) % (2 * np.pi) - np.pi))
                    free1.remove(j)
                    pairs.append((x, a1[j], 1.0, 1.0))
                else:
                    pairs.append((x, x, 1.0, 0.0))
            for j in free1:
                pairs.append((a1[j], a1[j], 0.0, 1.0))
            self.lps.append(pairs)
        # bonds of both ends, by their union atoms
        bonds = {}
        for q in range(len(S0.a)):
            u, v = u_of_r[int(S0.a[q])], u_of_r[int(S0.b[q])]
            bonds.setdefault((min(u, v), max(u, v)), [None, None])[0] = q
        for q in range(len(S1.a)):
            u, v = u_of_p[int(S1.a[q])], u_of_p[int(S1.b[q])]
            bonds.setdefault((min(u, v), max(u, v)), [None, None])[1] = q
        self.bonds = []
        for (u, v), (q0, q1) in sorted(bonds.items()):
            if q0 is not None and q1 is not None:
                # lines as seen from u to v at both ends (a bond's own direction may be reversed)
                s0 = 1.0 if u_of_r[int(S0.a[q0])] == u else -1.0
                s1 = 1.0 if u_of_p[int(S1.a[q1])] == u else -1.0
                A = [(lat * s0, inn, al) for lat, inn, al in S0.lines[q0]]
                Bl = [(lat * s1, inn, al) for lat, inn, al in S1.lines[q1]]
                kind = (int(S0.kind[q0]), int(S1.kind[q1]))
                nar = (u_of_r[int(S0.narrow[q0])], u_of_p[int(S1.narrow[q1])])
                changed = S0.order[q0] != S1.order[q1]
                self.bonds.append(("keep", u, v, _pair_lines(A, Bl), kind, nar, changed))
            elif q0 is not None:
                s0 = 1.0 if u_of_r[int(S0.a[q0])] == u else -1.0
                lines = [(lat * s0, lat * s0, float(inn), float(inn), al, al) for lat, inn, al in S0.lines[q0]]
                self.bonds.append(("break", u, v, lines, (int(S0.kind[q0]),) * 2,
                                   (u_of_r[int(S0.narrow[q0])],) * 2, True))
            else:
                s1 = 1.0 if u_of_p[int(S1.a[q1])] == u else -1.0
                lines = [(lat * s1, lat * s1, float(inn), float(inn), al, al) for lat, inn, al in S1.lines[q1]]
                self.bonds.append(("form", u, v, lines, (int(S1.kind[q1]),) * 2,
                                   (u_of_p[int(S1.narrow[q1])],) * 2, True))
        self.hw = np.array([S0.hw[r] if r >= 0 else S1.hw[p] for r, p in zip(r_of, p_of)])
        self.col = [S0.col[r] if r >= 0 else S1.col[p] for r, p in zip(r_of, p_of)]
        self._rigid(arc, B)
        self.start = rxn.before if arrow else (lambda: rxn.draw(show=("reactants", "arrow")))
        self.end = rxn.after if keep else rxn.result

    def _rigid(self, arc: float, B: float):
        """Pieces whose bonds all stay (an ethyl group, a methyl's hydrogens and their carbon) move as one: turned
        and carried rigidly, only what doesn't fit a rigid move (an umbrella flipping) bending on the way. Pieces
        whose paths would run into each other arc apart, one over, the other under."""
        U, P0, P1 = self.U, self.P0, self.P1
        root = list(range(U))

        def find(x):
            while root[x] != x:
                root[x] = root[root[x]]
                x = root[x]
            return x
        for typ, u, v, *_ in self.bonds:
            if typ == "keep":
                root[find(u)] = find(v)
        blk = np.array([find(k) for k in range(U)])
        self.blk = np.unique(blk, return_inverse=True)[1]
        nb = self.blk.max() + 1 if U else 0
        self.c0, self.c1 = np.zeros((U, 2)), np.zeros((U, 2))
        self.theta, self.res = np.zeros(U), np.zeros((U, 2))
        for b in range(nb):
            on = self.blk == b
            c0, c1 = P0[on].mean(0), P1[on].mean(0)
            X, Y = P0[on] - c0, P1[on] - c1
            th = float(np.arctan2((X[:, 0] * Y[:, 1] - X[:, 1] * Y[:, 0]).sum(), (X * Y).sum())) if on.sum() > 1 \
                else 0.0
            R = np.array([[np.cos(th), -np.sin(th)], [np.sin(th), np.cos(th)]])
            if ((Y - X @ R.T) ** 2).sum() > 0.35 * ((Y - X) ** 2).sum():  # not a turn (an umbrella flipping)
                th, R = 0.0, np.eye(2)
            self.c0[on], self.c1[on], self.theta[on] = c0, c1, th
            self.res[on] = Y - X @ R.T
        self.lift = np.zeros(U)
        on = np.flatnonzero((self.show0 > 0) | (self.show1 > 0))
        if len(on) < 2:
            return
        ss = np.linspace(0, 1, 25)
        for _ in range(4):
            X = np.stack([self.path(t)[on] for t in ss])
            d = np.linalg.norm(X[:, :, None] - X[:, None, :], axis=-1)  # (time, i, j)
            ends = np.minimum(d[0], d[-1])
            other = self.blk[on][:, None] != self.blk[on][None, :]
            close = other & (d.min(0) < 0.75 * B) & (d.min(0) < 0.6 * ends)
            if not close.any():
                return
            moved = set()
            for i, j in zip(*np.nonzero(np.triu(close))):
                a, b = self.blk[on[i]], self.blk[on[j]]
                if (a, b) in moved:
                    continue
                moved.add((a, b))
                up, dn = (a, b) if self.c0[on[i], 1] <= self.c0[on[j], 1] else (b, a)  # the higher one goes over
                self.lift[self.blk == up] += 0.55 * B * arc
                self.lift[self.blk == dn] -= 0.55 * B * arc

    def path(self, s: float) -> np.ndarray:
        """Atom positions in pt at travel ``s`` (from 0 to 1) of the in-place part, before the product is carried away."""
        th = self.theta * s
        c, sn = np.cos(th), np.sin(th)
        X = self.P0 - self.c0
        P = np.stack([c * X[:, 0] - sn * X[:, 1], sn * X[:, 0] + c * X[:, 1]], 1)
        P += self.c0 + (self.c1 - self.c0) * s + self.res * s
        P[:, 1] -= self.lift * np.sin(np.pi * s)
        return P

    @property
    def label(self) -> str:
        return self._label or "Reaction"

    # ---------------------------------------------------------------- frames
    def state(self, m: float) -> State:
        """The moving molecules at progress ``m`` as one State (0: the reactants; about 0.5: the product
        formed in their place; 1: the product in its place)."""
        S0, S1, W = self.S0, self.S1, self.W
        s = self.travel(m)
        U = self.U
        P = self.path(s)
        P[self.p_of >= 0] += self.carry(m)
        fade_out = _win(m, W["BREAK"])
        fade_in = _win(m, W["FORM"])
        show = np.empty(U)
        for k in range(U):
            a, b = self.show0[k], self.show1[k]
            if a == b:
                show[k] = a
            elif self.r_of[k] < 0 or self.p_of[k] < 0:
                show[k] = (1 - fade_out) if a > b else fade_in
            else:  # a hydrogen written out at one end only
                show[k] = a + (b - a) * _win(m, W["LABEL"])
        c = _win(m, W["LABEL"])
        S = State()
        S.sz, S.ink = S0.sz, S0.ink
        G = len(self.ghosts)
        n = U + G
        S.P = np.vstack([P, P[[g[0] for g in self.ghosts]]]) if G else P
        S.el = self.el + [self.el[g[0]] for g in self.ghosts]
        S.col = self.col + [self.col[g[0]] for g in self.ghosts]
        S.hw = np.r_[self.hw, self.hw[[g[0] for g in self.ghosts]]] if G else self.hw.copy()
        S.show = np.r_[show, np.ones(G)]
        lab, trim = np.zeros(n), np.zeros(n)
        nh, side = np.zeros(n, int), np.ones(n, int)
        chg, chg_a = np.zeros(n, int), np.zeros(n)
        for k in range(U):
            r, p = self.r_of[k], self.p_of[k]
            src, i = (S0, r) if r >= 0 else (S1, p)
            if self.lab_mode[k] == 0:
                lab[k] = trim[k] = src.lab[i] * (show[k] if (r < 0 or p < 0) else 1.0)
                if r >= 0 and p >= 0 and S0.show[r] != S1.show[p]:
                    lab[k] = trim[k] = S0.lab[r] + (S1.lab[p] - S0.lab[r]) * c
                nh[k], side[k], chg[k] = src.nh[i], src.side[i], self.chg[k]
                f = self.chg_fade[k]
                chg_a[k] = (1.0 if f == 0 else (_win(m, W["CHG_IN"]) if f > 0 else 1 - _win(m, W["CHG_OUT"]))) * \
                    (1.0 if chg[k] else 0.0)
                if r < 0 or p < 0:
                    chg_a[k] *= show[k]
            else:
                trim[k] = S0.lab[r] + (S1.lab[p] - S0.lab[r]) * c
        for g, (k, end) in enumerate(self.ghosts):
            S_, i = (S0, self.r_of[k]) if end == 0 else (S1, self.p_of[k])
            w = (1 - c) if end == 0 else c
            j = U + g
            lab[j] = S_.lab[i] * w
            nh[j], side[j], chg[j] = S_.nh[i], S_.side[i], S_.chg[i]
            cw = (1 - _win(m, W["CHG_OUT"])) if end == 0 else _win(m, W["CHG_IN"])
            chg_a[j] = min(w, cw) if S_.chg[i] else 0.0
        S.lab, S.trim, S.nh, S.side, S.chg, S.chg_a = lab, trim, nh, side, chg, chg_a
        S.lp, S.lp_a = [], []
        for k in range(U):
            ang, al = [], []
            for x0, x1, a0, a1 in self.lps[k]:
                ang.append(_turn(x0, x1, s))
                al.append(a0 if a0 == a1 else (1 - _win(m, W["PAIRS_OUT"]) if a0 > a1 else _win(m, W["PAIRS_IN"])))
            S.lp.append(np.array(ang))
            S.lp_a.append(np.array(al))
        S.lp += [np.zeros(0)] * G
        S.lp_a += [np.zeros(0)] * G
        a, b, lines, kind, narrow, alpha, grow, order, dash = [], [], [], [], [], [], [], [], []
        o = _win(m, W["ORDER"])
        d_in, d_out = (_win(m, W["DASH_IN"]), _win(m, W["DASH_OUT"])) if self.ts else (0.0, 0.0)
        for typ, u, v, ln, kd, nar, changed in self.bonds:
            t = (o if changed else s) if typ == "keep" else s
            a.append(u)
            b.append(v)
            lines.append([(l0 + (l1 - l0) * t, i0 + (i1 - i0) * t, a0 + (a1 - a0) * t)
                          for l0, l1, i0, i1, a0, a1 in ln])
            kind.append(kd[0] if (kd[0] == kd[1] or t < 0.5) else kd[1])
            narrow.append(nar[0] if t < 0.5 else nar[1])
            alpha.append(min(show[u], show[v]))
            grow.append(1.0 - fade_out if typ == "break" else fade_in if typ == "form" else 1.0)
            order.append(1)
            dash.append(d_in if typ == "break" else (1 - d_out) if typ == "form" and self.ts else 0.0)
        S.a, S.b = np.array(a, int), np.array(b, int)
        S.lines, S.kind, S.narrow = lines, np.array(kind, int), np.array(narrow, int)
        S.alpha, S.grow, S.order = np.array(alpha), np.array(grow), np.array(order, int)
        S.dash = np.array(dash)
        S.keys = None
        return S

    def travel(self, m: float) -> float:
        """How far, from 0 to 1, the atoms are on their way in place; with the transition state, half way while it holds."""
        if not self.ts:
            return _win(m, TRAVEL)
        h = self.W["HOLD"]
        return 0.5 * _win(m, (0.0, h[0])) + 0.5 * _win(m, (h[1], h[1] + 0.12))

    def marks(self, m: float, S: State):
        r"""The transition state's marks: brackets with $\ddagger$ round it, $\delta^-$ and $\delta^+$ where charges come and go."""
        W = self.W
        al = _win(m, W["MARKS"]) * (1 - _win(m, W["MARKS_OUT"]))
        if al <= 0.004:
            return
        sz = S.sz
        lt, B = sz["lt"], sz["B"]
        on = np.flatnonzero(S.show[:self.U] > 0)
        P = S.P[on]
        x0, y0 = P.min(0) - 0.75 * B
        x1, y1 = P.max(0) + 0.75 * B
        serif = 0.22 * B
        op = None if al >= 0.999 else 100 * al
        ink = S.ink
        _d.multi([np.array([[x0 + serif, y0], [x0, y0], [x0, y1], [x0 + serif, y1]]),
                  np.array([[x1 - serif, y0], [x1, y0], [x1, y1], [x1 - serif, y1]])], stroke=ink,
                 width=sz["w0"], fill=None, cap="butt", opacity=op)
        text(r"$\ddagger$", x1 + 0.08 * B, y0, 0.8 * lt, ink, anchor="left", valign="middle", alpha=al)
        for k, sg in self.delta:
            x, y = S.P[k]
            dx = S.hw[k] if S.lab[k] > 0 else 0.25 * B
            if S.nh[k] and S.side[k] > 0 and S.lab[k] > 0:
                dx += _d.texw(r"\textsf{H}", lt)
            text(r"$\delta%s$" % ("-" if sg < 0 else "+"), x + dx, y - 0.78 * lt, 0.6 * lt, S.col[k], anchor="left",
                 alpha=al)

    def carry(self, m: float) -> np.ndarray:
        """How far the formed product has been carried at m (pt): up (or down) into its lane, along it, down."""
        W = self.W
        return np.array([self.D[0] * _win(m, W["GLIDE"]), self.rise * (_win(m, W["RISE"]) - _win(m, W["SETTLE"]))])

    def frame(self, u: float):
        """Draw the animation at time ``u``, from 0 to 1."""
        m = float(u)
        if m <= 0:
            self.start()
            return
        if m >= 1:
            self.end()
            return
        sc = self.scheme
        if self.arrow:
            sc.paint_arrow(self.rxn.arrow, grow=_win(m, self.W["ARROW"]), text_alpha=_win(m, self.W["CONDITIONS"]))
        else:
            sc.paint_arrow(self.rxn.arrow)
        back = _win(m, self.W["BACK"]) if self.keep else 0.0  # the reactants return once the product has left their place
        if back > 0.004:
            sc.paint_side("reactants", back)
        c = self.carry(m)
        for side, px in sc.plus:
            if side == "reactants":  # the molecules close in over it
                al = (1 - _win(m, self.W["PLUS_OUT"])) if back <= 0.004 else 0.0
                if al > 0.004:
                    _plus(px, sc.y, sc.sz, sc.ink, al)
            else:  # the products' plus signs come with them
                al = _win(m, self.W["PLUS_IN"])
                if al > 0.004:
                    _plus(px - self.D[0] + c[0], sc.y + c[1], sc.sz, sc.ink, al)
        S = self.state(m)
        paint(S)
        if self.ts:
            self.marks(m, S)

    def bind(self, screen):
        on = [e for e in (_find(screen, self.rxn.before), _find(screen, self.rxn.after),
                          _find(screen, self.rxn.result)) if e is not None]
        return on, on, [_Entry(self.end)]

    def draw(self, u):
        self.frame(u)
