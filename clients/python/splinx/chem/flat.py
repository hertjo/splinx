"""Molecules drawn flat on the page, the way reaction schemes draw them.

This is the renderer behind every 2D structure drawing in the pack: skeletal (or structural) formulas in one ink,
heteroatoms as letters in their colours with their hydrogens, charges, lone pairs as dots, wedges and hashes. Most
readers reach it through :func:`~splinx.chem.drawing`, reaction schemes and :class:`~splinx.chem.Unfold`; the
functions here are for building or inspecting a drawing piece by piece.

A :class:`Flat` is one molecule's drawing in units of its bond length (topology, labels, wedges); ``Flat.state``
places it on the page as a :class:`State`, the arrays :func:`paint` draws. Reaction animations build a State for
every frame between two of them, so a still and a frame are drawn by the same code.

Proportions follow the usual journal style for structure drawings: line width about 4 % of the bond length,
letters a little over half of it, the second line of a double bond 18 % of it away and shortened at ring and
chain sides, wedges about 15 % wide at their wide end.
"""
from __future__ import annotations

import numpy as np

from .. import check as _check
from .. import draw as _d
from ..tex import render as _tex_render
from ..tex import xform as _xform
from .layout import neighbours, ring_through, stereo_bonds
from .structures import Molecule, _element

__all__: list = []  # helpers of the reaction drawings: chem.flat.<name>, not sx.<name>

VALENCE = {"B": 3, "C": 4, "N": 5, "O": 6, "S": 6, "Se": 6, "P": 5, "F": 7, "Cl": 7, "Br": 7, "I": 7}
SPACING = 0.18   # a double bond's second line, × the bond length
LETTER = 0.55    # letter size, × the bond length
WIDE = 0.15      # a wedge's wide end, × the bond length
HASHES = 6


def sizes(B: float) -> dict:
    """Return the line width, letter size and double-bond spacing (pt) for a bond length ``B`` (pt)."""
    return {"w0": float(np.clip(0.042 * B, 0.6, 2.4)), "lt": float(np.clip(LETTER * B, 5.0, 22.0)),
            "sp": SPACING * B, "B": float(B)}


def _sf(s: str) -> str:
    return rf"\textsf{{{s}}}"


def _hgroup(nh: int) -> str:
    return _sf("H") if nh == 1 else rf"\textsf{{H\textsubscript{{{nh}}}}}"


def _charge_tex(c: int) -> str:
    sign = "+" if c > 0 else "-"
    return f"${abs(c) if abs(c) > 1 else ''}{sign}$"


class Flat:
    """One molecule's flat drawing in units of its bond length, before it is placed on the page.

    ``L`` is an $(N, 2)$ array, y up. It records which atoms show, which are
    letters (with how many hydrogens), charges, wedges, lone pairs, and the bonds' lines."""

    def __init__(self, mol: Molecule, style: str = "skeletal", L=None, turn=None, explicit=()):
        if style not in ("skeletal", "structural"):
            raise ValueError(f'reactions are drawn "skeletal" or "structural", not {style!r}')
        self.mol, self.style = mol, style
        n = self.n = len(mol)
        el = self.el = list(mol.elements)
        if L is None:
            L, redrawn = mol._layout()
        else:
            L, redrawn = np.asarray(L, float), True
        if turn is not None:  # turned (a rotation keeps its wedges' meaning)
            L = L @ np.asarray(turn, float).T
        bonds, orders = mol.bonds, mol.orders
        isH = np.array([e == "H" for e in el], bool)
        heavy = ~isH
        hb = bonds[heavy[bonds[:, 0]] & heavy[bonds[:, 1]]] if len(bonds) else bonds
        hb = hb if len(hb) else bonds
        b = float(np.median(np.linalg.norm(L[hb[:, 0]] - L[hb[:, 1]], axis=1))) if len(hb) else 1.0
        self.L = L / (b if b > 1e-9 else 1.0)  # in bond lengths
        nb = self.nb = neighbours(n, bonds)
        self.bonds, self.orders = bonds, orders
        flags = mol.stereo if not redrawn or mol._final2d else None
        if flags is not None and flags.any():  # the drawing's own wedges, as drawn
            wedges = stereo_bonds(el, bonds, orders, L, None, flags)
        else:
            wedges = stereo_bonds(el, bonds, orders, L, mol.coords if mol.is_3d() else None, None)
        self.kind = np.zeros(len(bonds), int)
        self.narrow = bonds[:, 0].copy() if len(bonds) else np.zeros(0, int)
        shown_h = np.zeros(n, bool)
        for k, c, kind in wedges:
            self.kind[k], self.narrow[k] = kind, c
            w = int(bonds[k, 1] if bonds[k, 0] == c else bonds[k, 0])
            shown_h[w] |= isH[w]
        parent = np.array([next((j for j in nb[i] if heavy[j]), -1) if isH[i] else -1 for i in range(n)], int)
        if style == "skeletal":
            shown_h[list(explicit)] = True  # written out on request
            self.hidden = isH & (parent >= 0) & ~shown_h
        else:
            self.hidden = np.zeros(n, bool)
        self.parent = parent
        L = L.copy()
        for h in np.flatnonzero(isH & ~self.hidden & (parent >= 0)):  # a hydrogen written out: a whole bond out
            d = L[h] - L[parent[h]]
            n_ = float(np.hypot(*d))
            if 1e-9 < n_ < 0.9 * b:
                L[h] = L[parent[h]] + d / n_ * b
        self.L = L / (b if b > 1e-9 else 1.0)
        nheavy = np.array([sum(heavy[j] for j in nb[i]) for i in range(n)], int)
        nshownh = np.array([sum(isH[j] and not self.hidden[j] for j in nb[i]) for i in range(n)], int)
        if style == "skeletal":
            carbon = np.array(el) == "C"
            self.labelled = (heavy & (~carbon | (nheavy == 0) | (nshownh >= 2))) | (isH & ~self.hidden)
        else:
            self.labelled = np.ones(n, bool)
        self.nh = np.array([sum(self.hidden[j] for j in nb[i]) if self.labelled[i] else 0 for i in range(n)], int)
        self.charges = mol.charges.copy()
        # lone pairs: valence electrons not in bonds or charge, on heteroatoms (and on carbanions)
        bo = np.zeros(n)
        for (i, j), o in zip(bonds.tolist(), orders.tolist()):
            w = 1.5 if o == 4 else float(o)
            bo[i] += w
            bo[j] += w
        self.pairs = np.zeros(n, int)
        for i in range(n):
            v = VALENCE.get(el[i])
            if v is None or (el[i] == "C" and self.charges[i] >= 0):
                continue
            self.pairs[i] = max(0, int(v - self.charges[i] - bo[i])) // 2
        self.ring = {}
        for k, (i, j) in enumerate(bonds.tolist()):
            if orders[k] in (2, 4) and heavy[i] and heavy[j]:
                self.ring[k] = ring_through(nb, i, j, heavy)
        self.color = [_element(e)[2] for e in el]
        self.ink_letter = np.isin(np.array(el), ["C", "H"])

    # ---------------------------------------------------------------- extents (bond lengths)
    def box(self, lone_pairs=False) -> tuple:
        """(x0, y0, x1, y1) of the drawing in bond lengths, y up, letters, charges and dots included."""
        shown = ~self.hidden
        if not shown.any():
            return (0.0, 0.0, 0.0, 0.0)
        P = self.L[shown]
        x0, y0 = P.min(0)
        x1, y1 = P.max(0)
        lt = LETTER
        pad = 0.05
        for i in np.flatnonzero(self.labelled & shown):
            x, y = self.L[i]
            half = 0.5 * _d.texw(_sf(self.el[i]), lt)
            right = left = half
            if self.nh[i]:
                hw = _d.texw(_hgroup(int(self.nh[i])), lt)
                if self._side(i) > 0:
                    right += hw
                else:
                    left += hw
            if self.charges[i]:
                right += 0.45 * lt + (0.36 * lt if _shows(lone_pairs, i) and self.pairs[i] else 0.0)
            r = 0.62 * lt + 0.1 if _shows(lone_pairs, i) and self.pairs[i] else 0.0
            x0, x1 = min(x0, x - max(left, r) - pad), max(x1, x + max(right, r) + pad)
            y0, y1 = min(y0, y - max(0.38 * lt, r) - pad), max(y1, y + max(0.38 * lt, r, 0.5 * lt if
                                                                         self.charges[i] else 0) + pad)
        return (float(x0), float(y0), float(x1), float(y1))

    def _side(self, i) -> int:
        """Which side a letter's hydrogens go: +1 right, -1 left (away from its bonds)."""
        hv = [j for j in self.nb[i] if not self.hidden[j]]
        if not hv:
            return -1 if self.el[i] in ("O", "S") else 1
        return -1 if float(np.mean(self.L[hv, 0] - self.L[i, 0])) > 0.05 else 1

    # ---------------------------------------------------------------- on the page
    def state(self, x0: float, y0: float, B: float, ink=None, lone_pairs=False, color=True) -> "State":
        """The drawing on the page: its bond-length origin at (x0, y0) pt, bond length B pt."""
        P = np.c_[x0 + B * self.L[:, 0], y0 - B * self.L[:, 1]]
        return State.of(self, P, B, ink, lone_pairs, color)


class State:
    """The arrays :func:`paint` draws for one frame, its placed atoms and bonds each with an opacity.

    Atoms (positions in pt, letters, charges, lone pairs, each with an opacity) and
    bonds (lines across them, wedges, opacities, how much of each is drawn)."""

    __slots__ = ("P", "el", "col", "show", "lab", "nh", "side", "chg", "chg_a", "lp", "lp_a", "a", "b",
                 "lines", "kind", "narrow", "alpha", "grow", "sz", "ink", "keys", "order", "hw", "trim", "dash")

    @classmethod
    def of(cls, F: Flat, P, B, ink=None, lone_pairs=False, color=True) -> "State":
        S = cls()
        n = F.n
        S.P = np.asarray(P, float)
        S.sz = sizes(B)
        S.ink = ink or _d.INK
        S.el = list(F.el)
        S.col = [S.ink if (F.ink_letter[i] or not color) else F.color[i] for i in range(n)]
        S.show = (~F.hidden).astype(float)
        S.lab = F.labelled.astype(float) * S.show
        S.trim = S.lab.copy()
        S.dash = np.zeros(len(F.bonds))
        S.hw = np.array([0.5 * _d.texw(_sf(e), S.sz["lt"]) for e in S.el])
        S.nh = F.nh.copy()
        S.side = np.array([_page_side(F, i, S.P) for i in range(n)], int)
        S.chg = F.charges.copy()
        S.chg_a = (S.chg != 0).astype(float) * S.show
        want = _which(lone_pairs, F)
        S.lp, S.lp_a = [], []
        for i in range(n):
            k = int(F.pairs[i]) if want[i] and S.show[i] else 0
            ang = _pair_angles(S, F.nb[i], i, k) if k else np.zeros(0)
            S.lp.append(ang)
            S.lp_a.append(np.ones(len(ang)))
        bonds = F.bonds
        S.a = bonds[:, 0].copy() if len(bonds) else np.zeros(0, int)
        S.b = bonds[:, 1].copy() if len(bonds) else np.zeros(0, int)
        S.order = F.orders.copy()
        S.kind, S.narrow = F.kind.copy(), F.narrow.copy()
        S.alpha = np.array([1.0 if S.show[i] and S.show[j] else 0.0 for i, j in bonds.tolist()])
        S.grow = np.ones(len(bonds))
        S.lines = [[(lat, inner, 1.0) for lat, inner in bond_lines(F, S.P, k)] for k in range(len(bonds))]
        S.keys = None
        return S

    @classmethod
    def merge(cls, states) -> "State":
        """Several states as one (atom and bond indices offset)."""
        states = [s for s in states if s is not None]
        S = cls()
        off = np.cumsum([0] + [len(s.P) for s in states])[:-1]
        S.P = np.concatenate([s.P for s in states]) if states else np.zeros((0, 2))
        S.sz, S.ink = states[0].sz, states[0].ink
        for f in ("el", "col", "lp", "lp_a", "lines"):
            setattr(S, f, [x for s in states for x in getattr(s, f)])
        for f in ("dash", "show", "lab", "trim", "hw", "nh", "side", "chg", "chg_a", "kind", "alpha", "grow", "order"):
            setattr(S, f, np.concatenate([getattr(s, f) for s in states]))
        S.a = np.concatenate([s.a + o for s, o in zip(states, off)]).astype(int)
        S.b = np.concatenate([s.b + o for s, o in zip(states, off)]).astype(int)
        S.narrow = np.concatenate([s.narrow + o for s, o in zip(states, off)]).astype(int)
        S.keys = None
        return S


def _shows(lone_pairs, i: int) -> bool:
    if lone_pairs is True:
        return True
    if not lone_pairs:
        return False
    return i in set(np.asarray(list(lone_pairs), int).reshape(-1).tolist())


def _which(lone_pairs, F: Flat) -> np.ndarray:
    """Which atoms show their lone pairs: True (all that have them), False / None, or atom indices."""
    if lone_pairs is True:
        return np.ones(F.n, bool)
    out = np.zeros(F.n, bool)
    if lone_pairs is None or lone_pairs is False:
        return out
    out[np.asarray(list(lone_pairs), int).reshape(-1)] = True
    return out


def _page_side(F: Flat, i: int, P) -> int:
    hv = [j for j in F.nb[i] if not F.hidden[j]]
    if not hv:
        return -1 if F.el[i] in ("O", "S") else 1  # H₂O, HO⁻, H₂S; NH₃, CH₄
    d = P[hv] - P[i]
    scale = float(np.abs(d).max()) + 1e-9
    return -1 if float(d[:, 0].mean()) > 0.05 * scale else 1


def _pair_angles(S: State, nbrs, i: int, k: int) -> np.ndarray:
    r"""Directions (radians on the page, 0 right, $\pi/2$ down) of atom i's k lone pairs: spread evenly through the gaps
    between its bonds, its hydrogens and its charge (more pairs in wider gaps), each snapped to a side of the
    letter (above, below, left, right) when one is near and clear."""
    busy = [float(np.arctan2(*(S.P[j] - S.P[i])[::-1])) for j in nbrs if S.show[j] > 0]
    if S.nh[i]:
        busy.append(0.0 if S.side[i] > 0 else np.pi)
    if not busy:
        return (np.radians([270, 90, 180, 0])[:k] if k <= 4 else 2 * np.pi * np.arange(k) / k) % (2 * np.pi)
    a = np.sort(np.mod(busy, 2 * np.pi))
    gaps = np.diff(np.r_[a, a[0] + 2 * np.pi])
    count = np.zeros(len(a), int)
    for _ in range(k):
        count[int(np.argmax(gaps / (count + 1)))] += 1
    out = []
    for g in range(len(a)):
        for m in range(count[g]):
            ang = a[g] + gaps[g] * (m + 1) / (count[g] + 1)
            out.append(ang)
    out = np.mod(np.array(out), 2 * np.pi)
    for q in range(len(out)):
        side = np.round(out[q] / (np.pi / 2)) * (np.pi / 2)
        others = np.r_[a, np.delete(out, q)]
        clear = np.abs((others - side + np.pi) % (2 * np.pi) - np.pi).min() if len(others) else np.pi
        if abs(side - out[q]) < np.radians(22) and clear > np.radians(62):
            out[q] = side % (2 * np.pi)
    return out


def bond_lines(F: Flat, P, k: int) -> list:
    """List the lines that draw bond k, with their offsets and whether each is shortened.

    Each entry is (offset in units of the double-bond spacing, inner: shortened). A ring's double bond has its
    second line inside the ring; a chain's on the side of its neighbours, centred when they balance (C=O)."""
    o = int(F.orders[k])
    if o == 3:
        return [(-1.0, False), (0.0, False), (1.0, False)]
    if o not in (2, 4):
        return [(0.0, False)]
    i, j = int(F.bonds[k, 0]), int(F.bonds[k, 1])
    d = P[j] - P[i]
    nrm = np.array([-d[1], d[0]]) / max(float(np.hypot(*d)), 1e-9)
    ring = F.ring.get(k)
    if ring is not None:
        side = np.sign(nrm @ (P[ring].mean(0) - (P[i] + P[j]) / 2)) or 1.0
        return [(0.0, False), (float(side), True)]
    others = [w for v in (i, j) for w in F.nb[v] if w not in (i, j) and not F.hidden[w]]
    s = [float(np.sign(nrm @ (P[w] - P[i]))) for w in others]
    plus, minus = s.count(1.0), s.count(-1.0)
    if plus == minus or (F.labelled[i] and not [w for w in F.nb[i] if w != j and not F.hidden[w]]) or \
            (F.labelled[j] and not [w for w in F.nb[j] if w != i and not F.hidden[w]]):
        return [(-0.5, False), (0.5, False)]
    return [(0.0, False), (1.0 if plus > minus else -1.0, True)]


# ---------------------------------------------------------------- painting
def text(s: str, x: float, y: float, size: float, color, anchor="center", valign="middle", alpha: float = 1.0):
    """Draw a label as :func:`splinx.draw.tex` draws it, at an opacity (0–1), faded labels as outlines."""
    if alpha >= 0.995:
        return _d.tex(s, x, y, size, color, anchor=anchor, valign=valign)
    if alpha <= 0.005 or size < 0.3:
        return 0.0
    t = _tex_render(s, 10.0)
    sc = size / 10.0
    w, h = t["width"] * sc, t["height"] * sc
    tx = {"left": x, "center": x - w / 2, "right": x - w}[anchor]
    top = {"baseline": y - t["baseline"] * sc, "top": y, "middle": y - h / 2, "bottom": y - h}[valign]
    d = " ".join(_xform(dd, sc, 0, 0, sc, tx, top) for dd, _ in t["paths"])
    if alpha > 0.5:  # of a cross-fade's two letters, only the one showing more is checked
        _check.add(_check.Item("text", (tx, top, tx + w, top + h), _d._origin(), label=s, size=size))
    if d:
        _d.session().queue("path.create", d=d, closed=True,
                           appearance={"fill": color, "stroke": None, "opacity": round(100 * alpha, 1)})
    return w


def _q(a: float) -> float:
    return round(float(a) * 50) / 50  # opacities in steps of 2 %: lines of one look go out as one path


def trim(S: State, i: int, u) -> float:
    """Return how far (pt) a line leaving atom i along the direction ``u`` stops short of it, clear of its letter's box by a margin."""
    if S.trim[i] <= 0.004:
        return 0.0
    hh = 0.36 * S.sz["lt"]
    ux, uy = abs(float(u[0])), abs(float(u[1]))
    t = min(S.hw[i] / ux if ux > 1e-9 else np.inf, hh / uy if uy > 1e-9 else np.inf)
    return float(min(S.trim[i], 1.0)) * (t + 0.12 * S.sz["lt"])


def segment(S: State, q: int):
    """Return bond q's ends on the page (pt), each stopped short of a letter, with its geometry.

    Also returned are its unit direction, normal, length and the two trims."""
    i, j = S.a[q], S.b[q]
    A, Bp = S.P[i], S.P[j]
    d = Bp - A
    L = float(np.hypot(*d))
    if L < 1e-9:
        return A, Bp, np.array([1.0, 0.0]), np.array([0.0, 1.0]), 0.0, 0.0, 0.0
    u = d / L
    ti, tj = min(trim(S, i, u), 0.45 * L), min(trim(S, j, u), 0.45 * L)
    return A + u * ti, Bp - u * tj, u, np.array([-u[1], u[0]]), L, ti, tj


def paint(S: State, opacity: float = 1.0):
    """Draw a :class:`State` on the page, bonds, wedges, letters, charges and lone pairs together.

    Bonds (lines grouped by opacity into few paths), wedges and hashes, letters with their
    hydrogens, charges, lone pairs; all at ``opacity`` (0–1)."""
    k = float(opacity)
    sz = S.sz
    w0, lt, sp, B = sz["w0"], sz["lt"], sz["sp"], sz["B"]
    ink = S.ink
    on = (S.alpha > 0.004) & (S.grow > 0.004)
    wt = np.where(on, np.clip(S.alpha, 0, 1) * np.clip(S.grow, 0, 1), 0.0)
    deg = np.bincount(np.r_[S.a, S.b], weights=np.r_[wt, wt], minlength=len(S.P))
    strokes: dict = {}
    for q in range(len(S.a)):
        al = S.alpha[q] * k
        g = S.grow[q]
        if al <= 0.004 or g <= 0.004:
            continue
        A, Bp, u, nrm, L, ti, tj = segment(S, q)
        if L < 1e-6:
            continue
        i, j = S.a[q], S.b[q]
        if S.kind[q] in (1, 6):
            nar = S.narrow[q]
            p0, p1 = (A, Bp) if nar == i else (Bp, A)
            _wedge(p0, p1, S.kind[q], w0, WIDE * B, al, ink, g)
            continue
        for lat, inner, la in S.lines[q]:
            a2 = al * la
            if a2 <= 0.004:
                continue
            off = nrm * lat * sp
            p0, p1 = A + off, Bp + off
            if inner:  # shortened where the atom has other lines (0–1: on its way in or out)
                cut = 0.15 * L * float(inner)
                p0 = p0 + u * max(0.0, cut - ti) * min(max(deg[i] - wt[q], 0.0), 1.0)
                p1 = p1 - u * max(0.0, cut - tj) * min(max(deg[j] - wt[q], 0.0), 1.0)
            dq = float(S.dash[q]) if S.dash is not None else 0.0
            for seg in _grown(p0, p1, g):
                if dq < 0.996:
                    strokes.setdefault((_q(a2 * (1 - dq)), False), []).append(seg)
                if dq > 0.004:  # a partial bond: dashed
                    strokes.setdefault((_q(a2 * dq), True), []).append(seg)
    dash = [0.09 * B, 0.07 * B]
    for (a2, dashed), segs in strokes.items():
        if a2 <= 0.004:
            continue
        _d.multi(segs, stroke=ink, width=w0, fill=None, cap="butt" if dashed else "round",
                 opacity=None if a2 >= 1 else 100 * a2, dash=dash if dashed else None)
    # letters, their hydrogens and charges
    for i in np.flatnonzero(S.lab > 0.004):
        x, y = S.P[i]
        al = float(min(S.lab[i], 1.0)) * k
        col = S.col[i]
        text(_sf(S.el[i]), x, y + 0.04 * lt, lt, col, alpha=al)
        half = 0.5 * _d.texw(_sf(S.el[i]), lt)
        if S.nh[i]:
            side = int(S.side[i])
            text(_hgroup(int(S.nh[i])), x + side * half, y + 0.04 * lt, lt, col, anchor="left" if side > 0 else
                 "right", alpha=al)
        if S.chg[i] and S.chg_a[i] > 0.004:
            cx, cy, anchor, cs, cc = charge_place(S, i)
            text(_charge_tex(int(S.chg[i])), cx, cy, cs, cc, anchor=anchor, alpha=float(min(S.chg_a[i], 1.0)) * k)
    for i in np.flatnonzero((S.lab <= 0.004) & (S.chg != 0) & (S.chg_a > 0.004)):  # a charged corner
        cx, cy, anchor, cs, cc = charge_place(S, i)
        text(_charge_tex(int(S.chg[i])), cx, cy, cs, cc, anchor=anchor, alpha=float(min(S.chg_a[i], 1.0)) * k)
    # lone pairs: two dots on each free side of the letter
    dots: dict = {}
    r = max(0.07 * lt, 0.55)
    for i in range(len(S.P)):
        if not len(S.lp[i]):
            continue
        x, y = S.P[i]
        for ang, al in zip(S.lp[i], S.lp_a[i]):
            al = al * min(S.show[i], 1.0) * k
            if al <= 0.004:
                continue
            c, s = np.cos(ang), np.sin(ang)
            dist = pair_distance(lt, ang)
            m = np.array([x + c * dist, y + s * dist])
            t = np.array([-s, c]) * 0.17 * lt
            dots.setdefault((S.col[i], _q(al)), []).extend([m + t, m - t])
    for (col, al), pts in dots.items():
        _d.dots(np.array(pts), r=r, col=col, opacity=None if al >= 1 else 100 * al)


def charge_place(S: State, i: int) -> tuple:
    """Return where atom i's charge is written, as (x, y, anchor, size, colour).

    It goes after a letter (and its hydrogens, and a
    lone pair on its right) at the upper right, or beside a corner away from its bonds."""
    lt, B = S.sz["lt"], S.sz["B"]
    x, y = S.P[i]
    if S.lab[i] > 0.004:
        half = 0.5 * _d.texw(_sf(S.el[i]), lt)
        right = half
        if S.nh[i] and int(S.side[i]) > 0:
            right += _d.texw(_hgroup(int(S.nh[i])), lt)
        beyond = _pairs_right(S, i) * 0.36 * lt  # past the dots of a lone pair on the right
        return x + right + 0.02 * lt + beyond, y - 0.42 * lt, "left", 0.62 * lt, S.col[i]
    d = _free_dir(S, i)
    return x + d[0] * 0.42 * B, y + d[1] * 0.42 * B, "center", 0.62 * lt, S.ink


def _pairs_right(S: State, i: int) -> float:
    """How much (0–1) of a lone pair sits on atom i's right or upper right, where its charge goes."""
    if not len(S.lp[i]):
        return 0.0
    a = (np.asarray(S.lp[i]) + np.pi) % (2 * np.pi) - np.pi
    on = (a > np.radians(-80)) & (a < np.radians(30))
    return float(np.max(np.asarray(S.lp_a[i])[on], initial=0.0))


def pair_distance(lt: float, ang: float) -> float:
    """Return how far a lone pair sits from its atom's centre (pt), clear of the letter and a little further at its sides."""
    return lt * (0.56 + 0.08 * abs(np.cos(ang)))


def _free_dir(S: State, i: int) -> np.ndarray:
    """A unit direction (page) away from atom i's drawn bonds: where a corner's charge goes."""
    vs = []
    for q in range(len(S.a)):
        if S.alpha[q] > 0.004 and i in (S.a[q], S.b[q]):
            o = S.b[q] if S.a[q] == i else S.a[q]
            d = S.P[o] - S.P[i]
            vs.append(d / max(float(np.hypot(*d)), 1e-9))
    if not vs:
        return np.array([0.7071, -0.7071])
    m = -np.mean(vs, axis=0)
    if np.hypot(*m) < 0.2:
        m = np.array([-vs[0][1], vs[0][0]])
        if m[1] > 0:
            m = -m
    return m / np.hypot(*m)


def _grown(p0, p1, g: float) -> list:
    """The parts of a line drawn when a fraction g of it shows: growing from both ends towards its middle."""
    if g >= 0.999:
        return [np.array([p0, p1])]
    h = 0.5 * g
    d = p1 - p0
    return [np.array([p0, p0 + d * h]), np.array([p1 - d * h, p1])]


def _wedge(p0, p1, kind, w0, wide, alpha, ink, g=1.0):
    """A solid (1) or hashed (6) wedge from its narrow end p0 to its wide end p1."""
    d = p1 - p0
    L = float(np.hypot(*d))
    if L < 1e-6:
        return
    u = d / L
    n = np.array([-u[1], u[0]])
    op = None if alpha >= 0.999 else 100 * alpha
    if g < 0.999:  # forming or breaking: a plain line growing from both ends
        _d.multi(_grown(p0, p1, g), stroke=ink, width=w0, fill=None, cap="round", opacity=op)
        return
    if kind == 1:
        _d.poly(np.array([p0 + n * w0 / 2, p1 + n * wide / 2, p1 - n * wide / 2, p0 - n * w0 / 2]), closed=True,
                fill=ink, stroke=ink, width=0.3 * w0, opacity=op)
        return
    segs = []
    for h in range(HASHES):
        t = (h + 0.5) / HASHES
        half = (w0 + (wide - w0) * t) / 2
        c = p0 + d * t
        segs.append(np.array([c + n * half, c - n * half]))
    _d.multi(segs, stroke=ink, width=w0, fill=None, cap="butt", opacity=op)
