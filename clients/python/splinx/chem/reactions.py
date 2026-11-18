r"""Reaction schemes drawn the textbook way, with reactants, products and the arrow with its conditions.

A scheme sets reactants, plus signs, the reaction arrow with its conditions above and below, and the products in
one bond length and one ink, as textbooks and lecture slides draw them. Use it for a single step on a slide, as
the base for curly-arrow mechanisms (the mechanism and textbooks modules), or to animate a reaction in 2D (the
motion module) and unfold its molecules into 3D (the unfold module)::

    from splinx import chem
    rxn = chem.reaction("butadiene + ethylene -> cyclohexene", above=r"$\Delta$")
    rxn.draw(20, 40, 560)

``chem.reaction([A, B], [C, D], above="H2SO4", below=r"$\Delta$, 2 h")`` takes molecules or names; a string
``"A + B -> C"`` resolves its names with :func:`~splinx.chem.molecule`. The arrows are ``"->"`` (a reaction,
$\rightarrow$), ``"<=>"`` (an equilibrium, $\rightleftharpoons$) and ``"=>"`` (a retrosynthetic step,
$\Rightarrow$).
"""
from __future__ import annotations

import re

import numpy as np

from .. import draw as _d
from .flat import Flat, State, paint, sizes, text
from .placed import Drawing2D
from .structures import Molecule

__all__ = ["Reaction", "reaction"]

ARROWS = {"->": "->", "→": "->", "-->": "->", "<=>": "<=>", "⇌": "<=>", "<->": "<=>", "=>": "=>", "⇒": "=>"}
PARTS = ("reactants", "arrow", "products")
# spacing in bond lengths: around a plus sign, between the molecules and the arrow, the arrow's least length
GAP_PLUS, PLUS, GAP_ARROW, ARROW_MIN = 0.45, 0.42, 0.55, 2.4
TOGETHER = 1.1  # between reactants drawn without a plus sign (a mechanism's partners side by side)


def _sep(plus: bool) -> float:
    return 2 * GAP_PLUS + PLUS if plus else TOGETHER

_SUB = str.maketrans("₀₁₂₃₄₅₆₇₈₉", "0123456789")
_SUP = str.maketrans("⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻", "0123456789+-")
_GREEK = {"Δ": r"$\Delta$", "δ": r"$\delta$", "α": r"$\alpha$", "β": r"$\beta$", "ν": r"$\nu$", "λ": r"$\lambda$",
          "°": r"$^\circ$", "→": r"$\rightarrow$", "·": r"$\cdot$", "×": r"$\times$"}


def condition_tex(s: str) -> str:
    """Reaction conditions as LaTeX: unicode sub- and superscripts (``H₂SO₄``, ``Fe³⁺``), Greek letters
    (``Δ``, ``hν``), and digits after a formula's letters (``H2SO4``) set as subscripts. LaTeX (text with a dollar
    sign or a backslash) is kept as given."""
    if "$" in s or "\\" in s:
        return s
    out = []
    for tok in re.split(r"(\s+|,)", s):
        tok = re.sub(r"[%&#_{}]", lambda m: "\\" + m.group(0), tok)
        if tok[:1].isupper() or tok[:1] == "(":
            tok = re.sub(r"(?<=[A-Za-z)\]])(\d+)", r"\\textsubscript{\1}", tok)
        tok = re.sub("[₀-₉]+", lambda m: r"\textsubscript{%s}" % m.group(0).translate(_SUB), tok)
        tok = re.sub("[⁰¹²³⁴-⁹⁺⁻]+", lambda m: r"\textsuperscript{%s}" % m.group(0).translate(_SUP), tok)
        out.append("".join(_GREEK.get(c, c) for c in tok))
    return r"\textsf{" + "".join(out) + "}"


def _resolve(item) -> Molecule:
    if isinstance(item, Molecule):
        return item
    if isinstance(item, str):
        from .sources import molecule
        return molecule(item.strip())
    raise TypeError(f"a reaction takes molecules or their names, not {type(item).__name__}")


def _side(items) -> list:
    if isinstance(items, (Molecule, str)):
        items = [items]
    return [_resolve(m) for m in items]


def parse(s: str) -> tuple:
    """Split ``"A + B -> C + D"`` into the reactant names, the product names and the arrow."""
    keys = sorted(ARROWS, key=len, reverse=True)
    m = re.search("|".join(re.escape(k) for k in keys), s)
    if m is None:
        raise ValueError(f"no reaction arrow in {s!r}: write it like 'A + B -> C' (or <=>, =>)")
    left, right = s[:m.start()], s[m.end():]
    split = lambda t: [p.strip() for p in re.split(r"\s\+\s", f" {t} ") if p.strip()]  # noqa: E731
    return split(left), split(right), ARROWS[m.group(0)]


def reaction(reactants, products=None, above: str | None = None, below: str | None = None, arrow: str = "->",
             mapping: dict | None = None, name: str = "") -> "Reaction":
    r"""A reaction scheme from molecules or names, ready to draw, place and animate.

    Give the two sides, as in ``reaction([A, B], [C, D], above="H2SO4", below=r"$\Delta$, 2 h")`` with molecules or
    names, or one string, ``reaction("butadiene + ethylene -> cyclohexene")``. ``arrow`` is "->", "<=>" (an
    equilibrium) or "=>" (a retrosynthetic step); in a string, the arrow written decides. ``mapping`` pairs atoms by
    hand for the animation (see :meth:`Reaction.animate`)."""
    if isinstance(reactants, str) and products is None:
        left, right, arrow = parse(reactants)
        name = name or reactants
        reactants, products = left, right
    if products is None:
        raise TypeError("give the products too: reaction([A, B], [C]) or reaction('A + B -> C')")
    return Reaction(_side(reactants), _side(products), above, below, arrow, mapping, name)


class MolRef:
    """One molecule of a placed reaction: its atoms, bonds and lone pairs as places on the page (for curly arrows
    and labels). ``side``: "reactants" or "products"."""

    def __init__(self, rxn: "Reaction", side: str, index: int):
        self.rxn, self.side, self.index = rxn, side, index

    @property
    def molecule(self) -> Molecule:
        return (self.rxn.reactants if self.side == "reactants" else self.rxn.products)[self.index]

    def state(self) -> State:
        return self.rxn._placed().states[self.side][self.index]

    def drawing(self):
        """The molecule as drawn in the scheme: a :class:`~splinx.chem.Drawing2D` (the same picture, call it to
        draw it alone; ``.unfold()`` turns it into 3D in place)."""
        return self.rxn._placed().drawings[self.side][self.index]

    def unfold(self, **kw):
        """This molecule of the scheme unfolding into 3D where it is drawn (:meth:`Drawing2D.unfold`)."""
        return self.drawing().unfold(**kw)

    def xy(self, i: int) -> np.ndarray:
        """The place of atom ``i`` on the page, in pt."""
        return self.state().P[int(i)].copy()

    def atom(self, i: int) -> "Ref":
        return Ref(self, "atom", (int(i),))

    def bond(self, i: int, j: int) -> "Ref":
        """The middle of the bond between atoms ``i`` and ``j``, or the place between two atoms not (yet) bonded."""
        return Ref(self, "bond", (int(i), int(j)))

    def lone_pair(self, i: int, k=None) -> "Ref":
        """Lone pair ``k`` of atom ``i`` as drawn (None: the one giving the cleanest arrow; "facing": the
        one facing where the arrow goes)."""
        return Ref(self, "pair", (int(i), k if k in (None, "facing") else int(k)))

    def __repr__(self):
        return f"<{self.side[:-1]} {self.index}: {self.molecule.name or self.molecule.formula()}>"


class Ref:
    """A place in a placed molecule: an atom, a bond, a lone pair."""

    def __init__(self, mol: MolRef, kind: str, idx: tuple):
        self.mol, self.kind, self.idx = mol, kind, idx

    def __repr__(self):
        return f"<{self.kind} {self.idx} of {self.mol!r}>"


class Scheme:
    """A reaction placed on the page: the bond length ``B`` (pt), each molecule's :class:`State` (``states``
    by side), the arrow from ``x0`` to ``x1`` at height ``y``, the plus signs, and the ``box`` (x, y, w, h)."""

    def __init__(self, rxn: "Reaction", x, y, width, height, style, lone_pairs, ink, color, bond=None,
                 align=True, hydrogens=(), plus=True):
        self.rxn = rxn
        hs = lambda side, k: _lp(list(hydrogens or ()) + [None], side, k) if hydrogens else ()  # noqa: E731
        flats = {s: [Flat(m, style, explicit=hs(s, k)) for k, m in enumerate(ms)] for s, ms in (("reactants",
                                                                                                    rxn.reactants),
                                                               ("products", rxn.products))}
        if align:
            turns = _turns(rxn, flats["reactants"], [f.box(_lp(lone_pairs, "reactants", k)) for k, f in
                                                     enumerate(flats["reactants"])], plus)
            flats["products"] = [Flat(m, style, turn=t, explicit=hs("products", k)) for k, (m, t) in
                                 enumerate(zip(rxn.products, turns))]
        self.flats = flats
        boxes = {s: [f.box(_lp(lone_pairs, s, k)) for k, f in enumerate(fs)] for s, fs in flats.items()}
        above = [condition_tex(t) for t in _lines(rxn.above)]
        below = [condition_tex(t) for t in _lines(rxn.below)]

        def widths(B):
            sz = sizes(B)
            cs = _cond_size(B)
            tw = max([_d.texw(t, cs) for t in above + below] or [0.0])
            arrow = max(ARROW_MIN * B, tw + 0.9 * B)
            out = []
            for s in ("reactants", "products"):
                ws = [(b[2] - b[0]) * B for b in boxes[s]]
                out.append(ws)
            del sz
            return out, arrow

        def total(B):
            (wl, wr), arrow = widths(B)
            return (sum(wl) + sum(wr) + max(len(wl) - 1, 0) * _sep(plus) * B + max(len(wr) - 1, 0) * _sep(True) * B
                    + 2 * GAP_ARROW * B + arrow)

        B = width / 10.0
        for _ in range(6):
            B *= width / max(total(B), 1e-9)
        B = min(B, max(28.0, width / 15.0))  # a short scheme isn't blown up: it is centred instead
        hmax = max([b[3] - b[1] for bs in boxes.values() for b in bs] or [1.0])
        if height is not None:
            B = min(B, height / max(hmax, 1e-9))
        if bond is not None:
            B = float(bond)
        self.B, self.sz = B, sizes(B)
        (wl, wr), arrow = widths(B)
        cs = _cond_size(B)
        lift = 0.14 * B  # conditions clear of the arrow
        th_above = sum(_d.texbox(t, cs)["h"] for t in above) + (lift if above else 0)
        th_below = sum(_d.texbox(t, cs)["h"] for t in below) + (lift if below else 0)
        H = max(hmax * B, 2 * max(th_above, th_below) + 0.3 * B)
        if height is not None:
            H = max(H, height)
        cy = y + H / 2
        x += max(0.0, (width - total(B)) / 2)
        self.box = (x, y, total(B), H)
        self.y = cy
        self.states = {"reactants": [], "products": []}
        self.drawings = {"reactants": [], "products": []}
        self.plus = []
        at = x

        def place(side, ws):
            nonlocal at
            for k, (f, b, w) in enumerate(zip(flats[side], boxes[side], ws)):
                if k and (plus or side == "products"):
                    at += GAP_PLUS * B
                    self.plus.append((side, at + PLUS * B / 2))
                    at += PLUS * B + GAP_PLUS * B
                elif k:
                    at += TOGETHER * B
                ox = at - b[0] * B
                oy = cy + (b[1] + b[3]) / 2 * B  # the box's middle on the arrow's line
                st = f.state(ox, oy, B, ink, _lp(lone_pairs, side, k), color)
                self.states[side].append(st)
                self.drawings[side].append(Drawing2D(f.mol, f, st, (ox, oy), owner=(rxn, side, k)))
                at += w

        place("reactants", wl)
        at += GAP_ARROW * B
        self.x0, self.x1 = at, at + arrow
        at += arrow + GAP_ARROW * B
        place("products", wr)
        self.above, self.below, self.cs, self.lift = above, below, cs, lift
        self.ink = ink or _d.INK

    def paint_side(self, side: str, alpha: float = 1.0):
        for S in self.states[side]:
            paint(S, alpha)
        for s, px in self.plus:
            if s == side:
                _plus(px, self.y, self.sz, self.ink, alpha)

    def paint_arrow(self, kind: str, grow: float = 1.0, text_alpha: float = 1.0, alpha: float = 1.0):
        _arrow(self.x0, self.x1, self.y, kind, self.sz, self.ink, grow, alpha)
        text_alpha = text_alpha * alpha
        mid = (self.x0 + self.x1) / 2
        gap = self.lift + (0.1 * self.B if kind != "->" else 0.0)
        yb = self.y - gap
        for t in reversed(self.above):
            text(t, mid, yb, self.cs, self.ink, valign="bottom", alpha=text_alpha)
            yb -= _d.texbox(t, self.cs)["h"]
        yt = self.y + gap
        for t in self.below:
            text(t, mid, yt, self.cs, self.ink, valign="top", alpha=text_alpha)
            yt += _d.texbox(t, self.cs)["h"]

    def paint(self, show=PARTS):
        if "reactants" in show:
            self.paint_side("reactants")
        if "arrow" in show:
            self.paint_arrow(self.rxn.arrow)
        if "products" in show:
            self.paint_side("products")


def _turns(rxn: "Reaction", flats: list, boxes: list, plus: bool = True) -> list:
    """Per product, the rotation (a 2 by 2 matrix) that turns its drawing to lie like the reactant atoms it is
    made of (mirrored too when that fits better and it has no wedges), so that atoms travel the least."""
    Q, at = {}, 0.0
    for k, (f, b) in enumerate(zip(flats, boxes)):
        if k:
            at += _sep(plus)
        off = np.array([at - b[0], -(b[1] + b[3]) / 2])
        for i in range(f.n):
            Q[(k, i)] = f.L[i] + off
        at += b[2] - b[0]
    out = []
    mapping = rxn.mapping
    inv = {v: k for k, v in mapping.items()}
    for j, mol in enumerate(rxn.products):
        f = Flat(mol)
        pts = [(f.L[i], Q[inv[(j, i)]]) for i in range(len(mol)) if (j, i) in inv and mol.elements[i] != "H"
               and rxn.reactants[inv[(j, i)][0]].elements[inv[(j, i)][1]] != "H"]
        if len(pts) < 2:
            out.append(None)
            continue
        X = np.array([p[0] for p in pts])
        Y = np.array([p[1] for p in pts])
        X, Y = X - X.mean(0), Y - Y.mean(0)
        best = None
        for mirror in ((False, True) if not f.kind.any() and len(pts) >= 3 else (False,)):
            Xm = X * [1, -1] if mirror else X
            th = np.arctan2((Xm[:, 0] * Y[:, 1] - Xm[:, 1] * Y[:, 0]).sum(), (Xm * Y).sum())
            th = round(th / (np.pi / 6)) * (np.pi / 6)  # in steps of 30°: bonds stay on the drawing's grid
            R = np.array([[np.cos(th), -np.sin(th)], [np.sin(th), np.cos(th)]])
            err = float(((Xm @ R.T - Y) ** 2).sum())
            T = R @ np.diag([1.0, -1.0]) if mirror else R
            if best is None or err < best[0] - 1e-6:
                best = (err, T)
        out.append(best[1])
    return out


def _lp(lone_pairs, side: str, k: int):
    """Which lone pairs molecule k of a side shows: True / False for all, or its atoms named by refs
    (``rxn.reactant(0).atom(2)``) in a list."""
    if isinstance(lone_pairs, (list, tuple, set)) and any(isinstance(r, Ref) for r in lone_pairs):
        return [r.idx[0] for r in lone_pairs if isinstance(r, Ref) and r.mol.side == side and r.mol.index == k]
    return lone_pairs


def _lines(t) -> list:
    if t is None or t == "":
        return []
    if isinstance(t, (list, tuple)):
        return [str(s) for s in t]
    return str(t).split("\n")


def _cond_size(B: float) -> float:
    return float(np.clip(0.42 * B, 5.0, 14.0))


def _plus(px, y, sz, ink, alpha=1.0):
    h = PLUS * sz["B"] / 2
    _d.multi([np.array([[px - h, y], [px + h, y]]), np.array([[px, y - h], [px, y + h]])], stroke=ink,
             width=1.15 * sz["w0"], fill=None, cap="butt", opacity=None if alpha >= 1 else 100 * alpha)


def _head(tip, u, hl, ink, half=None, w0=1.0, op=None):
    """A textbook arrowhead at ``tip`` pointing along ``u``: filled, its back swept in. ``half``: +1 or -1 draws
    only the barb on that side (a harpoon)."""
    n = np.array([-u[1], u[0]])
    back = tip - u * hl
    wing = 0.36 * hl
    notch = tip - u * 0.72 * hl
    if half is None:
        P = [tip, back + n * wing, notch, back - n * wing]
    else:
        P = [tip, back + n * wing * half, notch]
    _d.poly(np.array(P), closed=True, fill=ink, stroke=ink, width=0.4 * w0, opacity=op)


def _arrow(x0, x1, y, kind, sz, ink, grow=1.0, alpha=1.0):
    """The reaction arrow from x0 to x1 at y (``grow``: the part drawn, from the left; an equilibrium's lower
    arrow from the right; ``alpha``: its opacity, 0–1)."""
    if grow <= 0.002 or alpha <= 0.004:
        return
    op = None if alpha >= 1 else 100 * alpha
    w0, B = sz["w0"], sz["B"]
    hl = float(np.clip(0.26 * B, 4.0, 14.0))
    L = (x1 - x0) * min(grow, 1.0)
    ex = x0 + L
    if kind == "->":
        _d.poly(np.array([[x0, y], [ex - 0.6 * hl, y]]) if L > 0.6 * hl else np.array([[x0, y], [ex, y]]),
                stroke=ink, width=w0, fill=None, cap="butt", opacity=op)
        if L > 0.6 * hl:
            _head(np.array([ex, y]), np.array([1.0, 0.0]), hl, ink, w0=w0, op=op)
    elif kind == "<=>":
        g = 0.09 * B
        sx = x1 - L
        _d.multi([np.array([[x0, y - g], [ex, y - g]]), np.array([[x1, y + g], [sx, y + g]])], stroke=ink,
                 width=w0, fill=None, cap="butt", opacity=op)
        if L > 0.6 * hl:
            _head(np.array([ex, y - g]), np.array([1.0, 0.0]), hl, ink, half=-1, w0=w0, op=op)
            _head(np.array([sx, y + g]), np.array([-1.0, 0.0]), hl, ink, half=-1, w0=w0, op=op)
    elif kind == "=>":
        g = 0.1 * B
        back = 0.55 * hl
        tip = ex
        _d.multi([np.array([[x0, y - g], [max(x0, tip - back - g * 0.4), y - g]]),
                  np.array([[x0, y + g], [max(x0, tip - back - g * 0.4), y + g]])], stroke=ink, width=w0,
                 fill=None, cap="butt", opacity=op)
        if L > back:
            _d.poly(np.array([[tip - back - 0.6 * g, y - g - 0.75 * hl * 0.5], [tip, y],
                              [tip - back - 0.6 * g, y + g + 0.75 * hl * 0.5]]), stroke=ink, width=w0,
                    fill=None, cap="round", opacity=op)
    else:
        raise ValueError(f'arrow must be "->", "<=>" or "=>", not {kind!r}')


class Reaction:
    """Reactants turning into products, as a scheme to draw, place, animate and unfold.

    ``rxn.draw(x, y, width)`` draws the scheme; ``rxn.reactant(i)`` and ``rxn.product(i)`` are its molecules as
    placed (for curly arrows); ``rxn.before`` and ``rxn.after`` draw the reactants alone and the whole scheme (fixed
    functions, for ``sx.add``)."""

    def __init__(self, reactants, products, above=None, below=None, arrow="->", mapping=None, name=""):
        if arrow not in ARROWS:
            raise ValueError(f'arrow must be "->", "<=>" or "=>", not {arrow!r}')
        if not reactants or not products:
            raise ValueError("a reaction needs at least one reactant and one product")
        self.reactants, self.products = list(reactants), list(products)
        self.above, self.below, self.arrow = above, below, ARROWS[arrow]
        self.user_mapping, self.name = mapping, name
        self._at = None      # (x, y, width, height) of the last placement
        self._look = dict(style="skeletal", lone_pairs=False, ink=None, color=True, bond=None, align=True,
                          hydrogens=(), plus=True)
        self._scheme = None
        self.before = lambda: self.draw(show=("reactants",))
        self.after = lambda: self.draw()
        self.result = lambda: self.draw(show=("arrow", "products"))
        self._mapping = None

    def __repr__(self):
        nm = lambda m: m.name or m.formula()  # noqa: E731
        return (f"Reaction({' + '.join(map(nm, self.reactants))} {self.arrow} "
                f"{' + '.join(map(nm, self.products))})")

    def place(self, x: float, y: float, width: float, height: float | None = None, style: str | None = None,
              lone_pairs=None, ink: str | None = None, color=None, bond: float | None = None,
              align: bool | None = None, hydrogens=None, plus: bool | None = None) -> "Reaction":
        """Place the scheme in the box from (x, y), ``width`` wide (at most ``height`` tall), centred in it when
        it is shorter. ``bond``: the bond length in pt (default: from the width, at most width / 15);
        ``style``: "skeletal" or "structural"; ``lone_pairs=True``: lone pairs as dots (or a list of atoms,
        ``[rxn.reactant(0).atom(0)]``: on those); ``hydrogens``: hydrogens written out with their bond (a list
        of atoms: the proton an acid gives up); ``plus=False``: the reactants side by side without a plus sign
        (partners in a mechanism); ``ink``: the lines' colour; ``color=False``: heteroatoms in ink
        too; ``align`` (default): each product turned to lie like the reactant atoms it is made of (see
        :attr:`mapping`). Returns the reaction."""
        self._at = (float(x), float(y), float(width), None if height is None else float(height))
        for k, v in (("style", style), ("lone_pairs", lone_pairs), ("ink", ink), ("color", color), ("bond", bond),
                     ("align", align), ("hydrogens", hydrogens), ("plus", plus)):
            if v is not None:
                self._look[k] = v
        self._scheme = None
        return self

    def _placed(self) -> Scheme:
        if self._at is None:
            raise RuntimeError("place the reaction first: rxn.draw(x, y, width) or rxn.place(x, y, width)")
        if self._scheme is None:
            x, y, w, h = self._at
            lk = self._look
            self._scheme = Scheme(self, x, y, w, h, lk["style"], lk["lone_pairs"], lk["ink"], lk["color"], lk["bond"],
                                  lk["align"], lk["hydrogens"],
                                  lk["plus"])
        return self._scheme

    @property
    def scheme(self) -> Scheme:
        return self._placed()

    def draw(self, x: float | None = None, y: float | None = None, width: float | None = None, show="all",
             **look) -> Scheme:
        """Draw the scheme (placing it first when x, y, width are given; see :meth:`place`). ``show``: "all",
        "reactants", "products", or some of ("reactants", "arrow", "products"). Returns the placed
        :class:`Scheme` (``.box``: x, y, w, h)."""
        if x is not None:
            if y is None or width is None:
                raise TypeError("draw(x, y, width): give all three, or none to draw where it was placed")
            self.place(x, y, width, **look)
        elif look:
            if self._at is None:
                raise RuntimeError("place the reaction first: rxn.draw(x, y, width, …)")
            self.place(*self._at[:3], height=self._at[3], **look)
        S = self._placed()
        S.paint(PARTS if show == "all" else (show,) if isinstance(show, str) else tuple(show))
        return S

    @property
    def mapping(self) -> dict:
        """{(reactant, atom): (product, atom)}: which atom becomes which (paired by element along the bonds so
        that the fewest bonds change; the ``mapping=`` pairs given by hand kept). Atoms without a partner are
        missing."""
        if self._mapping is None:
            from .atommap import atom_map
            self._mapping = atom_map(self.reactants, self.products, self.user_mapping)
        return self._mapping

    def changes(self) -> dict:
        """The bonds the reaction changes (by :attr:`mapping`): ``broken`` [(reactant atom, reactant atom)],
        ``formed`` [(product atom, product atom)], ``order`` [((reactant atom, reactant atom), old, new)]; atoms
        as (molecule index, atom index)."""
        from .atommap import changes
        return changes(self.reactants, self.products, self.mapping)

    def animate(self, x: float | None = None, y: float | None = None, width: float | None = None,
                keep: bool = True, arrow: bool = True, arc: float = 1.0, lane: str | None = None,
                ts: bool = False, ease=None, **look):
        r"""Animate the reaction the way a lecture does, for ``sx.play(rxn.animate(), duration=5)``.

        First the reaction happens in place: the reactants slide together where they are drawn (each on a small arc,
        ``arc`` times the default), the bonds that break shrink back, the bonds that form grow, double bonds split or
        merge, letters and charges cross-fade, lone pairs used up fade, and atoms without a partner drift off. Then the
        product rises into a lane below the arrow (``lane="above"`` or "below"; by default the side without conditions),
        glides past the arrow while it draws in (``arrow=False``: it is there already) and settles into its place.

        ``keep`` (the default) brings the reactants back in their place once the product has left it, and the play ends
        on the whole scheme (``rxn.after``); ``keep=False`` ends on ``rxn.result``. ``ts=True`` stops half way at the
        transition state: the bonds breaking and forming dashed, $\delta^-$ and $\delta^+$ where charges come and go, and
        brackets with $\ddagger$ round it. The animation is placed where the reaction was drawn, or at x, y, width."""
        from .motion import ReactionMorph
        if x is not None:
            self.place(x, y, width, **look)
        elif look:
            self.place(*self._at[:3], height=self._at[3], **look)
        return ReactionMorph(self, keep=keep, arrow=arrow, arc=arc, ease=ease, lane=lane, ts=ts)

    def unfold(self, which="products", keep_scheme: bool = False, **kw):
        """Unfold molecules of the placed scheme into 3D where they are drawn, for ``sx.play(rxn.unfold(), duration=3)``.

        It starts from exactly the scheme on screen (``rxn.after``, or ``rxn.result`` after ``animate(keep=False)``).
        ``which`` is "products" (the default), "reactants", "all", or a list of ``rxn.product(i)`` and
        ``rxn.reactant(i)``. The rest of the scheme (other molecules, plus signs, the arrow and its conditions) fades out,
        or stays with ``keep_scheme=True``. Other keywords are as for :meth:`Unfold.from_drawing
        <splinx.chem.Unfold.from_drawing>` (``camera``, ``size``, ``style``, ``charges``, ``reverse``)."""
        from .unfold import Unfold
        sc = self._placed()
        if which in ("products", "reactants"):
            keys = [(which, k) for k in range(len(sc.drawings[which]))]
        elif which in ("all", "both", None):
            keys = [(s, k) for s in ("reactants", "products") for k in range(len(sc.drawings[s]))]
        else:
            items = which if isinstance(which, (list, tuple)) else [which]
            keys = []
            for r in items:
                if not isinstance(r, MolRef) or r.rxn is not self:
                    raise TypeError('which: "products", "reactants", "all" or molecules of this reaction '
                                    '(rxn.product(0), rxn.reactant(1))')
                keys.append((r.side, r.index))
        return Unfold.from_drawing([sc.drawings[s][k] for s, k in keys], keep_scheme=keep_scheme, scheme=True, **kw)

    def reactant(self, i: int = 0) -> MolRef:
        return MolRef(self, "reactants", i)

    def product(self, i: int = 0) -> MolRef:
        return MolRef(self, "products", i)
