"""A reaction scheme animated: the arrow draws in, then the reactants turn into the products.

Atoms are paired by the reaction's atom mapping (:mod:`splinx.chem.atommap`). Each paired atom glides from its
place in the reactants to its place in the products (eased, each reactant along its own gentle arc so they don't
run into each other); a hydrogen on the same atom at both ends swings about it (an umbrella flipping, a wedge
turning). Bonds that break shrink back to their atoms, bonds that form grow out of theirs, a double bond's second
line slides into the first (or out of it), letters whose hydrogens or charge change cross-fade, lone pairs
consumed fade, atoms with no partner drift off fading (or drift in). Every frame is a :class:`~splinx.chem.flat.
State` painted like the still schemes, so the first frame is the reactants' drawing and the last the products'.
"""
from __future__ import annotations

import numpy as np

from ..anim.timeline import Animation, _Entry, _find
from .flat import State, paint
from .reactions import _plus

__all__: list = []  # Reaction.animate builds these

# windows of the morph (0–1): bonds breaking, atoms travelling, orders changing, letters swapping, bonds forming
BREAK, TRAVEL, ORDER, LABEL, FORM = (0.04, 0.42), (0.1, 0.9), (0.38, 0.72), (0.4, 0.62), (0.56, 0.96)
ARROW = 0.2   # the part of the play the arrow takes to draw in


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
    """``sx.play(rxn.animate())``: see :meth:`splinx.chem.Reaction.animate`."""

    def __init__(self, rxn, keep: bool = True, arrow: bool = True, arc: float = 1.0, ease=None,
                 label: str | None = None):
        self.rxn, self.keep, self.arrow, self.arc = rxn, keep, arrow, arc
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
                P0[k] = S1.P[p] + (d - np.array([0.0, 0.6])) * 0.9 * B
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
        self.rel = (par0 >= 0) & (par0 == par1)  # swings about the same atom
        self.par = par0
        self.R0 = np.where(self.rel[:, None], P0 - P0[np.maximum(par0, 0)], 0.0)
        self.R1 = np.where(self.rel[:, None], P1 - P1[np.maximum(par0, 0)], 0.0)
        self.P0, self.P1, self.show0, self.show1, self.el = P0, P1, show0, show1, el
        # each reactant along its own arc: the first over, the next under, …
        frag = np.array([frag0[r] if r >= 0 else -1 for r in r_of])
        self.lift = np.zeros(U)
        for f in range(len(off0) - 1):
            on = frag == f
            if on.any():
                travel = float(np.hypot(*(P1[on].mean(0) - P0[on].mean(0))))
                self.lift[on] = (1 if f % 2 == 0 else -1) * min(0.08 * travel, 0.8 * B) * arc
        # letters: the same at both ends, or cross-faded (ghost atoms carry the old and the new letter)
        def key(S, i):
            return (S.lab[i] > 0, S.el[i], int(S.nh[i]), int(S.side[i]))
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
        self.start = rxn.before if arrow else (lambda: rxn.draw(show=("reactants", "arrow")))
        self.end = rxn.after if keep else rxn.result

    @property
    def label(self) -> str:
        return self._label or "Reaction"

    # ---------------------------------------------------------------- frames
    def state(self, m: float) -> State:
        """The moving molecules at morph progress m (0: the reactants, 1: the products) as one State."""
        S0, S1 = self.S0, self.S1
        s = _win(m, TRAVEL)
        U = self.U
        P = self.P0 + (self.P1 - self.P0) * s
        P[:, 1] -= self.lift * np.sin(np.pi * s)
        if self.rel.any():
            k = np.flatnonzero(self.rel)
            P[k] = P[self.par[k]] + self.R0[k] + (self.R1[k] - self.R0[k]) * s
        fade_out = _win(m, BREAK)
        fade_in = _win(m, FORM)
        show = np.empty(U)
        for k in range(U):
            a, b = self.show0[k], self.show1[k]
            if a == b:
                show[k] = a
            elif self.r_of[k] < 0 or self.p_of[k] < 0:
                show[k] = (1 - fade_out) if a > b else fade_in
            else:  # a hydrogen written out at one end only
                show[k] = a + (b - a) * _win(m, LABEL)
        c = _win(m, LABEL)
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
                    lab[k] = trim[k] = S0.lab[r] + (S1.lab[p] - S0.lab[r]) * _win(m, LABEL)
                nh[k], side[k], chg[k] = src.nh[i], src.side[i], self.chg[k]
                f = self.chg_fade[k]
                chg_a[k] = (1.0 if f == 0 else (c if f > 0 else 1 - c)) * (1.0 if chg[k] else 0.0)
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
            chg_a[j] = w if S_.chg[i] else 0.0
        S.lab, S.trim, S.nh, S.side, S.chg, S.chg_a = lab, trim, nh, side, chg, chg_a
        S.lp, S.lp_a = [], []
        for k in range(U):
            ang, al = [], []
            for x0, x1, a0, a1 in self.lps[k]:
                ang.append(_turn(x0, x1, s))
                al.append(a0 if a0 == a1 else (1 - _win(m, (0.3, 0.6)) if a0 > a1 else _win(m, (0.62, 0.92))))
            S.lp.append(np.array(ang))
            S.lp_a.append(np.array(al))
        S.lp += [np.zeros(0)] * G
        S.lp_a += [np.zeros(0)] * G
        a, b, lines, kind, narrow, alpha, grow, order = [], [], [], [], [], [], [], []
        o = _win(m, ORDER)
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
        S.a, S.b = np.array(a, int), np.array(b, int)
        S.lines, S.kind, S.narrow = lines, np.array(kind, int), np.array(narrow, int)
        S.alpha, S.grow, S.order = np.array(alpha), np.array(grow), np.array(order, int)
        S.keys = None
        return S

    def frame(self, u: float):
        """Draw the play at u (0–1)."""
        u = float(u)
        if u <= 0:
            self.start()
            return
        if u >= 1:
            self.end()
            return
        sc = self.scheme
        if self.arrow:
            sc.paint_arrow(self.rxn.arrow, grow=_win(u, (0.0, ARROW)), text_alpha=_win(u, (0.6 * ARROW, 1.4 * ARROW)))
            m = min(max((u - 0.9 * ARROW) / (1 - 0.9 * ARROW), 0.0), 1.0)
        else:
            sc.paint_arrow(self.rxn.arrow)
            m = u
        if self.keep:  # the reactants stay, dimmed while their copy moves
            sc.paint_side("reactants", 1 - 0.6 * _win(m, (0.0, 0.15)) * (1 - _win(m, (0.85, 1.0))))
        for side, px in sc.plus:  # the products' plus signs come in last (the reactants' go first)
            if side == "products" or not self.keep:
                al = _win(m, (0.75, 1.0)) if side == "products" else 1 - _win(m, (0.0, 0.3))
                if al > 0.004:
                    _plus(px, sc.y, sc.sz, sc.ink, al)
        if m <= 0 and self.keep:
            return
        paint(self.state(m))

    def bind(self, screen):
        on = [e for e in (_find(screen, self.rxn.before), _find(screen, self.rxn.after),
                          _find(screen, self.rxn.result)) if e is not None]
        return on, on, [_Entry(self.end)]

    def draw(self, u):
        self.frame(u)
