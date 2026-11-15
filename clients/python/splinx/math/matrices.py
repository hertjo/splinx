"""Animated matrices whose entries tick, move, pop and morph, with row operations, elimination and inverses shown
step by step.

A matrix on a slide is usually a picture of numbers that changes from one state to the next; this module makes
those changes visible. Entries tick to new values, move, pop and morph; row operations are played with their
arithmetic written beside them, leading to elimination to reduced row echelon form and inverses by Gauss–Jordan;
entries, rows and columns can be highlighted. A :class:`~splinx.math.linalg.LinearMap` can follow a matrix as it
animates, and :mod:`~splinx.math.matops` and :mod:`~splinx.math.factor` build products, determinants and
factorisations from it.

    A = sm.Matrix([[2, 1], [1, 3]], 40, 80)          # numbers (ints, Fractions, floats) or LaTeX strings
    sx.add(A)
    sx.play(A.highlight_row(0))                       # a soft band; .highlight_column(j), .highlight(i, j, "box")
    sx.play(A.to([[3, 0], [1, 2]]))                   # every entry ticks to its new value
    for step in A.rref():                             # swap / scale / add-a-multiple, one animation each
        sx.play(step, duration=1.2)
    L = sm.LinearMap(P, A)                            # the plane follows the matrix as it animates

A matrix is a drawing function with a timeline of its own states: each operation (``to``, ``swap_rows``,
``transpose``, ``append_row`` …) adds a state and returns the animation that plays the change to it. Play them in
the order they were made. Numbers are set from single glyphs (fractions stacked by hand), so a matrix of many
changing values costs a few paths per frame and no LaTeX run per value.
"""
from __future__ import annotations

import itertools
from fractions import Fraction

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Animation, Value
from ._numbers import as_fraction, latex
from ._typeset import Painter, expr_art, number_art, number_spec, tex_art
from .theme import T

__all__ = ["Matrix"]

_UID = itertools.count(1)
_BRACKETS = ("[", "(", "|", "||", "")


def _smooth(u):
    return u * u * (3 - 2 * u)


def _win(u, a, b):
    """``u`` mapped from $[a, b]$ onto $[0, 1]$ (clamped)."""
    if b <= a:
        return 1.0 if u >= b else 0.0
    return min(1.0, max(0.0, (u - a) / (b - a)))


def _is_num(v) -> bool:
    return isinstance(v, (int, float, Fraction, np.integer, np.floating)) and not isinstance(v, bool)


def _exact(v, exact: bool):
    """Entries as stored: ints and integral / small-fraction floats become Fractions when ``exact``."""
    if v is None or isinstance(v, str):
        return v
    if isinstance(v, (bool, np.bool_)):
        return Fraction(int(v))
    if isinstance(v, (int, np.integer, Fraction)):
        return Fraction(v)
    if exact:
        q = as_fraction(v)
        if q is not None:
            return q
    return float(v)


class _Cell:
    __slots__ = ("value", "uid", "color")

    def __init__(self, value, uid=None, color=None):
        self.value, self.uid, self.color = value, uid if uid is not None else next(_UID), color

    def copy(self, **kw):
        c = _Cell(self.value, self.uid, self.color)
        for k, v in kw.items():
            setattr(c, k, v)
        return c


class _State:
    __slots__ = ("rows", "aug", "_layout")

    def __init__(self, rows, aug=None):
        self.rows, self.aug, self._layout = rows, aug, None

    @property
    def shape(self):
        return len(self.rows), (len(self.rows[0]) if self.rows else 0)

    def copy(self):
        return _State([[c.copy() for c in r] for r in self.rows], self.aug)

    def cells(self):
        for i, r in enumerate(self.rows):
            for j, c in enumerate(r):
                yield i, j, c

    def numeric(self) -> np.ndarray:
        n, m = self.shape
        out = np.zeros((n, m))
        for i, j, c in self.cells():
            out[i, j] = float(c.value) if _is_num(c.value) else 0.0
        return out


class _Layout:
    """Where everything of a state goes (pt): column centres ``xs``, row baselines ``ys``, the bracket box, the
    augmentation bar's x, and each cell's (x, baseline) by uid."""

    __slots__ = ("xs", "ys", "box", "bar", "pos", "asc", "desc", "colw")

    def lerp(self, other, u):
        out = _Layout()
        same = len(self.xs) == len(other.xs) and len(self.ys) == len(other.ys)
        if same:
            out.xs = self.xs + (other.xs - self.xs) * u
            out.ys = self.ys + (other.ys - self.ys) * u
            out.asc = self.asc + (other.asc - self.asc) * u
            out.desc = self.desc + (other.desc - self.desc) * u
            out.colw = self.colw + (other.colw - self.colw) * u
        else:
            src = self if u < 0.5 else other
            out.xs, out.ys, out.asc, out.desc, out.colw = src.xs, src.ys, src.asc, src.desc, src.colw
        out.box = tuple(a + (b - a) * u for a, b in zip(self.box, other.box))
        out.bar = self.bar if other.bar is None else (other.bar if self.bar is None else self.bar + (other.bar - self.bar) * u)
        out.pos = {}
        return out


class _Step(Animation):
    """Plays one change of a matrix (its state $k - 1$ to $k$)."""

    def __init__(self, m, k, label):
        self.v, self.k, self._label, self.ease = m.version, k, label, None

    @property
    def label(self) -> str:
        return self._label

    def update(self, u):
        self.v._now = (self.k - 1) + float(u)

    def draw(self, u):
        pass


class _Op:
    """A change between two states: ``style`` of value changes ("tick", "pop", "fade"), when they happen
    (``window``), how far moving entries swing (``arc`` in degrees), and extras drawn over it (``overlay``)."""

    def __init__(self, kind, a: _State, b: _State, style="tick", window=(0.0, 1.0), arc=0.0, label=None,
                 label_row=None, overlay=None, morph=None):
        self.kind, self.a, self.b, self.style, self.window, self.arc = kind, a, b, style, window, arc
        self.label, self.label_row, self.overlay, self.morph = label, label_row, overlay, morph
        self.adjust = None  # (matrix, op, layout, u) → layout: room an operation makes while it runs
        self.extra: dict = {}


class Matrix:
    """An animated matrix of numbers or LaTeX entries, drawn with brackets, whose every change plays as an animation.

    ``entries`` are rows of numbers (ints, Fractions, floats, numpy arrays) or LaTeX strings; None is blank. The
    matrix is drawn at (x, y): ``anchor="left"`` puts the left bracket's edge at x, ``"center"`` the middle; y is the
    vertical middle. ``brackets``: ``"["``, ``"("``, ``"|"`` (a determinant), ``"||"`` or ``""``. ``aug``: a bar
    before that column (an augmented matrix). Numbers show as integers, fractions (denominators up to ``max_den``)
    or decimals with ``digits``; ``exact`` keeps integer arithmetic exact (Fractions) in row operations.
    ``reserve``: entries whose room is kept (blank cells filled in later leave the brackets where they are).
    ``labels``: where row operations write what they do, "right" of the row, "below" the matrix, or "none".

    Live (at the moment drawn): ``M.numeric()`` (the values, ticking with the animation), ``M.center(i, j)``,
    ``M.cell_box(i, j)``, ``M.row_box(i)``, ``M.column_box(j)``, ``M.bbox()``. As built so far: ``M.shape``,
    ``M.values()``, ``M[i, j]``. Each operation returns the animation of its change; see the module docstring."""

    def __init__(self, entries, x: float = 0.0, y: float = 0.0, size: float = 14.0, brackets: str = "[",
                 anchor: str = "left", color: str | None = None, digits: int = 2, fractions: bool = True,
                 max_den: int = 12, aug: int | None = None, exact: bool = True, reserve=None,
                 labels: str = "right"):
        if labels not in ("right", "below", "none"):
            raise ValueError("labels: 'right', 'below' or 'none'")
        self.labels = labels
        if brackets not in _BRACKETS:
            raise ValueError(f"brackets: one of {', '.join(repr(b) for b in _BRACKETS)}")
        if anchor not in ("left", "center", "right"):
            raise ValueError("anchor: 'left', 'center' or 'right'")
        self.x, self.y, self.size, self.brackets, self.anchor = float(x), float(y), float(size), brackets, anchor
        self.color, self.digits, self.fractions, self.max_den, self.exact = color, digits, fractions, max_den, exact
        rows = self._rows(entries)
        self._states = [_State([[_Cell(_exact(v, exact)) for v in r] for r in rows], aug)]
        self._ops: list = []
        self.version = Value(0.0)
        self._hl: list = []  # highlights: dicts with kind, index, color, style, value
        self._reserve = None
        if reserve is not None:
            # room kept for these entries (blank cells filled in later keep the brackets still)
            k = self.size / 10.0
            rr = self._rows(reserve)
            arts = [[self._art(_exact(v, exact)) for v in r] for r in rr]
            self._reserve = (np.array([max([a.w * k for a in col if a is not None] + [0.0]) for col in zip(*arts)]),
                             np.array([max([a.asc * k for a in r if a is not None] + [0.0]) for r in arts]),
                             np.array([max([a.desc * k for a in r if a is not None] + [0.0]) for r in arts]))
        self.__name__ = "Matrix"

    # ------------------------------------------------------------ building
    @staticmethod
    def _rows(entries):
        if isinstance(entries, np.ndarray):
            arr = entries
            if arr.ndim == 1:
                arr = arr[:, None]
            rows = [list(r) for r in arr.tolist()] if arr.dtype.kind in "fiub" else [list(r) for r in arr]
        else:
            rows = [list(r) if isinstance(r, (list, tuple, np.ndarray)) else [r] for r in entries]
        if not rows or len({len(r) for r in rows}) != 1:
            raise ValueError("entries: equal-length rows")
        return rows

    @property
    def state(self) -> _State:
        return self._states[-1]

    @property
    def shape(self) -> tuple:
        return self.state.shape

    def values(self) -> list:
        """The entries as built so far (after every operation made), rows of Fractions / floats / strings."""
        return [[c.value for c in r] for r in self.state.rows]

    def __getitem__(self, ij):
        i, j = ij
        return self.state.rows[i][j].value

    def array(self) -> np.ndarray:
        """The entries as built so far, as floats (LaTeX entries are 0)."""
        return self.state.numeric()

    def _push(self, b: _State, op: _Op, label: str) -> Animation:
        self._states.append(b)
        self._ops.append(op)
        return _Step(self, len(self._states) - 1, label)

    # ------------------------------------------------------------ the moment drawn
    def _now(self):
        """(op index or None, eased progress, state) at the moment being drawn."""
        v = float(self.version())
        k = int(np.floor(v + 1e-12))
        k = max(0, min(k, len(self._ops)))
        u = v - k
        if k >= len(self._ops) or u <= 1e-9:
            return None, 0.0, self._states[k]
        return k, u, None

    def numeric(self) -> np.ndarray:
        """The values now (as the timeline stands at the moment drawn): between two states, blended entry by
        entry when the shapes agree."""
        k, u, st = self._now()
        if k is None:
            return st.numeric()
        op = self._ops[k]
        if "path" in op.extra:
            return op.extra["path"](_win(u, *op.window))
        a, b = op.a.numeric(), op.b.numeric()
        if a.shape != b.shape:
            return a if u < 0.5 else b
        w = _win(u, *op.window) if op.style != "move" else u
        return a + (b - a) * w

    # ------------------------------------------------------------ typesetting and layout
    def _art(self, v):
        if v is None:
            return None
        if isinstance(v, str):
            return tex_art(v)
        return number_art(number_spec(v, self.digits, self.fractions, self.max_den))

    def _layout(self, st: _State) -> _Layout:
        if st._layout is not None:
            return st._layout
        s, k = self.size, self.size / 10.0
        n, m = st.shape
        arts = [[self._art(c.value) for c in r] for r in st.rows]
        colw = np.array([max([a.w * k for a in (arts[i][j] for i in range(n)) if a is not None] + [s * 0.55])
                         for j in range(m)])
        asc = np.array([max([a.asc * k for a in arts[i] if a is not None] + [s * 0.70]) for i in range(n)])
        desc = np.array([max([a.desc * k for a in arts[i] if a is not None] + [s * 0.22]) for i in range(n)])
        if self._reserve is not None and self._reserve[0].shape == colw.shape and self._reserve[1].shape == asc.shape:
            colw = np.maximum(colw, self._reserve[0])
            asc = np.maximum(asc, self._reserve[1])
            desc = np.maximum(desc, self._reserve[2])
        sep = s * 1.0
        gaps = np.full(max(0, m - 1), sep)
        if st.aug is not None and 0 < st.aug < m:
            gaps[st.aug - 1] += s * 0.8
        inner = s * 0.42 if self.brackets else s * 0.1
        bw = s * 0.32 if self.brackets else 0.0
        width = 2 * (bw + inner) + colw.sum() + gaps.sum()
        pitch = [max(desc[i] + asc[i + 1] + s * 0.42, s * 1.42) for i in range(n - 1)]
        height = asc[0] + sum(pitch) + desc[-1] if n else s
        x0 = {"left": self.x, "center": self.x - width / 2, "right": self.x - width}[self.anchor]
        top = self.y - height / 2
        L = _Layout()
        left = x0 + bw + inner
        xs, cur = [], left
        for j in range(m):
            xs.append(cur + colw[j] / 2)
            cur += colw[j] + (gaps[j] if j < m - 1 else 0.0)
        ys, cur = [], top + asc[0]
        for i in range(n):
            ys.append(cur)
            if i < n - 1:
                cur += pitch[i]
        L.xs, L.ys, L.asc, L.desc, L.colw = np.array(xs), np.array(ys), asc, desc, colw
        pad = s * 0.16
        L.box = (x0, top - pad, x0 + width, top + height + pad)
        L.bar = None
        if st.aug is not None and 0 < st.aug < m:
            j = st.aug
            L.bar = (xs[j - 1] + colw[j - 1] / 2 + xs[j] - colw[j] / 2) / 2
        L.pos = {c.uid: (xs[j], ys[i]) for i, j, c in st.cells()}
        st._layout = L
        return L

    def _now_layout(self):
        k, u, st = self._now()
        if k is None:
            return self._layout(st), st
        op = self._ops[k]
        L = self._layout(op.a).lerp(self._layout(op.b), u)
        if op.style == "tick" and op.a.shape == op.b.shape and op.morph is None:
            L = self._widen(op, L, u)
        if op.adjust is not None:
            L = op.adjust(self, op, L, u)
        return L, (op.b if u >= 0.5 else op.a)

    # ------------------------------------------------------------ live geometry
    def center(self, i: int, j: int) -> tuple:
        """The middle of entry (i, j) now (pt)."""
        L, st = self._now_layout()
        y = L.ys[i] - (L.asc[i] - L.desc[i]) / 2
        return float(L.xs[j]), float(y)

    def cell_box(self, i: int, j: int, pad: float | None = None) -> tuple:
        L, _ = self._now_layout()
        p = self.size * 0.22 if pad is None else pad
        return (float(L.xs[j] - L.colw[j] / 2 - p), float(L.ys[i] - L.asc[i] - p),
                float(L.xs[j] + L.colw[j] / 2 + p), float(L.ys[i] + L.desc[i] + p))

    def row_box(self, i: int, pad: float | None = None, j0: int = 0, j1: int | None = None) -> tuple:
        L, _ = self._now_layout()
        j1 = len(L.xs) - 1 if j1 is None else j1
        p = self.size * 0.22 if pad is None else pad
        return (float(L.xs[j0] - L.colw[j0] / 2 - p), float(L.ys[i] - L.asc[i] - p),
                float(L.xs[j1] + L.colw[j1] / 2 + p), float(L.ys[i] + L.desc[i] + p))

    def column_box(self, j: int, pad: float | None = None, i0: int = 0, i1: int | None = None) -> tuple:
        L, _ = self._now_layout()
        i1 = len(L.ys) - 1 if i1 is None else i1
        p = self.size * 0.22 if pad is None else pad
        return (float(L.xs[j] - L.colw[j] / 2 - p), float(L.ys[i0] - L.asc[i0] - p),
                float(L.xs[j] + L.colw[j] / 2 + p), float(L.ys[i1] + L.desc[i1] + p))

    def bbox(self) -> tuple:
        L, _ = self._now_layout()
        return tuple(float(v) for v in L.box)

    # ------------------------------------------------------------ highlights
    def _hl_entry(self, kind, index, color, style, pad):
        for h in self._hl:
            if h["kind"] == kind and h["index"] == index and h["style"] == style and (color is None or h["color"] == color):
                return h
        h = {"kind": kind, "index": index, "color": color or T().sky, "style": style, "pad": pad, "value": Value(0.0)}
        self._hl.append(h)
        return h

    def highlight(self, i=None, j=None, style: str = "fill", color: str | None = None, pad: float | None = None,
                  ease=None) -> Animation:
        """Light up entry (i, j), row i (j=None), column j (i=None) or a block (i, j ranges: ``range`` or
        (start, stop)): ``style`` "fill" (a soft band) or "box" (an outline). Stays until :meth:`unhighlight`."""
        if style not in ("fill", "box"):
            raise ValueError("style: 'fill' or 'box'")
        kind, index = self._target(i, j)
        return self._hl_entry(kind, index, color, style, pad)["value"].to(1.0, ease)

    def highlight_row(self, i: int, **kw) -> Animation:
        return self.highlight(i, None, **kw)

    def highlight_column(self, j: int, **kw) -> Animation:
        return self.highlight(None, j, **kw)

    def unhighlight(self, i=None, j=None, style: str | None = None, ease=None) -> Animation:
        """Fade highlights of that target out (every highlight when i and j are None)."""
        from ..anim.timeline import Together
        if i is None and j is None:
            hs = list(self._hl)
        else:
            kind, index = self._target(i, j)
            hs = [h for h in self._hl if h["kind"] == kind and h["index"] == index and (style is None or h["style"] == style)]
        if not hs:
            return Value(0.0).to(0.0)
        return Together(*[h["value"].to(0.0, ease) for h in hs], label="unhighlight")

    def dim(self, rows=(), cols=(), keep=None, ease=None) -> Animation:
        """Fade rows or columns back (to 25 per cent), for example to show a minor: ``M.dim(rows=[0], cols=[1])``."""
        h = self._hl_entry("dim", (tuple(rows), tuple(cols)), "dim", "dim", None)
        return h["value"].to(1.0, ease)

    def undim(self, ease=None) -> Animation:
        from ..anim.timeline import Together
        hs = [h for h in self._hl if h["kind"] == "dim"]
        if not hs:
            return Value(0.0).to(0.0)
        return Together(*[h["value"].to(0.0, ease) for h in hs], label="undim")

    @staticmethod
    def _rng(r):
        if isinstance(r, range):
            return (r.start, r.stop)
        if isinstance(r, (tuple, list)) and len(r) == 2:
            return (int(r[0]), int(r[1]))
        return None

    def _target(self, i, j):
        ri, rj = self._rng(i), self._rng(j)
        if ri is not None or rj is not None:
            n, m = self.shape
            return "block", (ri or (0, n), rj or (0, m))
        if i is not None and j is not None:
            return "entry", (int(i), int(j))
        if i is not None:
            return "row", int(i)
        if j is not None:
            return "col", int(j)
        raise ValueError("highlight: give i, j or both")

    def column_level(self, j: int) -> float:
        """How lit column $j$ is now (0 to 1): a :class:`LinearMap` driven by this matrix glows that basis vector."""
        return max([float(h["value"]()) for h in self._hl if h["kind"] == "col" and h["index"] == j] + [0.0])

    def row_level(self, i: int) -> float:
        return max([float(h["value"]()) for h in self._hl if h["kind"] == "row" and h["index"] == i] + [0.0])

    def _dim_mask(self, n, m):
        mask = np.ones((n, m))
        for h in self._hl:
            if h["kind"] != "dim":
                continue
            lv = float(h["value"]())
            if lv <= 0:
                continue
            rows, cols = h["index"]
            f = 1 - 0.75 * lv
            for i in rows:
                if 0 <= i < n:
                    mask[i, :] = np.minimum(mask[i, :], f)
            for j in cols:
                if 0 <= j < m:
                    mask[:, j] = np.minimum(mask[:, j], f)
        return mask

    def _draw_highlights(self, L):
        n, m = len(L.ys), len(L.xs)
        for h in self._hl:
            if h["kind"] == "dim":
                continue
            lv = float(h["value"]())
            if lv <= 0.004:
                continue
            kind, idx, pad = h["kind"], h["index"], h["pad"]
            try:
                if kind == "row":
                    if idx >= n:
                        continue
                    b = self._box(L, idx, idx, 0, m - 1, pad)
                elif kind == "col":
                    if idx >= m:
                        continue
                    b = self._box(L, 0, n - 1, idx, idx, pad)
                elif kind == "entry":
                    i, j = idx
                    if i >= n or j >= m:
                        continue
                    b = self._box(L, i, i, j, j, pad)
                else:
                    (i0, i1), (j0, j1) = idx
                    b = self._box(L, i0, min(i1, n) - 1, j0, min(j1, m) - 1, pad)
            except IndexError:
                continue
            x0, y0, x1, y1 = b
            if h["style"] == "fill":
                _draw.rect(x0, y0, x1 - x0, y1 - y0, radius=self.size * 0.25, fill=h["color"], stroke=None,
                           opacity=30 * lv)
            else:
                _draw.rect(x0, y0, x1 - x0, y1 - y0, radius=self.size * 0.25, fill=None, stroke=h["color"],
                           width=max(1.0, self.size * 0.09), opacity=100 * lv)

    def _box(self, L, i0, i1, j0, j1, pad=None):
        p = self.size * 0.24 if pad is None else pad
        return (float(L.xs[j0] - L.colw[j0] / 2 - p), float(L.ys[i0] - L.asc[i0] - p),
                float(L.xs[j1] + L.colw[j1] / 2 + p), float(L.ys[i1] + L.desc[i1] + p))

    # ------------------------------------------------------------ drawing
    def _brackets(self, box, bar=None, opacity=100.0):
        t = T()
        col = self.color or t.ink
        x0, y0, x1, y1 = box
        s = self.size
        w = max(0.9, s * 0.065)
        arm = s * 0.26
        extra = {} if opacity >= 99.5 else {"opacity": opacity}
        b = self.brackets
        if b == "[":
            _draw.multi([[(x0 + arm, y0), (x0, y0), (x0, y1), (x0 + arm, y1)],
                         [(x1 - arm, y0), (x1, y0), (x1, y1), (x1 - arm, y1)]], stroke=col, width=w, fill=None,
                        cap="butt", **extra)
        elif b == "(":
            h = y1 - y0
            bulge = min(s * 0.3, h * 0.12)
            ts = np.linspace(-1, 1, 25)
            ys = (y0 + y1) / 2 + ts * h / 2
            xs = bulge * (1 - ts ** 2)
            _draw.multi([np.c_[x0 + bulge - xs + s * 0.05, ys], np.c_[x1 - bulge + xs - s * 0.05, ys]], stroke=col,
                        width=w, fill=None, **extra)
        elif b in ("|", "||"):
            segs = [[(x0 + s * 0.12, y0), (x0 + s * 0.12, y1)], [(x1 - s * 0.12, y0), (x1 - s * 0.12, y1)]]
            if b == "||":
                segs += [[(x0 + s * 0.24, y0), (x0 + s * 0.24, y1)], [(x1 - s * 0.24, y0), (x1 - s * 0.24, y1)]]
            _draw.multi(segs, stroke=col, width=w, fill=None, cap="butt", **extra)
        if bar is not None:
            _draw.line(bar, y0 + s * 0.12, bar, y1 - s * 0.12, stroke=t.soft, width=w * 0.8, **extra)

    def _cell_color(self, c):
        return c.color or self.color or T().ink

    def _draw_static(self, st: _State, painter: Painter):
        L = self._layout(st)
        self._draw_highlights(L)
        n, m = st.shape
        mask = self._dim_mask(n, m)
        self._brackets(L.box, L.bar)
        for i, j, c in st.cells():
            art = self._art(c.value)
            if art is not None:
                painter.place(art, float(L.xs[j]), float(L.ys[i]), self.size, self._cell_color(c), 100 * mask[i, j],
                              tag=f"e{c.uid}")
        return L

    def _draw_op(self, op: _Op, u: float, painter: Painter):
        from ..anim.morphs import lerp_color
        if op.morph is not None:
            op.morph.draw(u)
            return
        La, Lb = self._layout(op.a), self._layout(op.b)
        L = La.lerp(Lb, u)
        ticking = op.style == "tick" and op.a.shape == op.b.shape
        if ticking:
            L = self._widen(op, L, u)
        if op.adjust is not None:
            L = op.adjust(self, op, L, u)
        positional = op.a.shape == op.b.shape and op.kind not in ("swap", "transpose")
        self._draw_highlights(L)
        n, m = op.b.shape if u >= 0.5 else op.a.shape
        mask = self._dim_mask(n, m)
        bar = L.bar
        if (La.bar is None) != (Lb.bar is None):
            bar = Lb.bar if Lb.bar is not None else La.bar
        self._brackets(L.box, bar)
        a_cells = {c.uid: (i, j, c) for i, j, c in op.a.cells()}
        b_cells = {c.uid: (i, j, c) for i, j, c in op.b.cells()}
        w = _smooth(_win(u, *op.window))
        s = self.size
        along = op.extra.get("path")
        shown = along(_win(u, *op.window)) if along is not None else None
        if along is not None:
            w = _win(u, *op.window)  # the entries read what the map shows
        for uid, (i, j, cb) in b_cells.items():
            pb = Lb.pos[uid]
            dim = mask[i, j] if i < mask.shape[0] and j < mask.shape[1] else 1.0
            if uid in a_cells:
                ia, ja, ca = a_cells[uid]
                pa = La.pos[uid]
                x, y = (float(L.xs[j]), float(L.ys[i])) if positional else self._travel(pa, pb, u, op.arc)
                col = lerp_color(self._cell_color(ca), self._cell_color(cb), w)
                same = (ca.value == cb.value) if not (_is_num(ca.value) and _is_num(cb.value)) else \
                    abs(float(ca.value) - float(cb.value)) < 1e-15 and type(ca.value) is type(cb.value)
                if (same and shown is None) or w <= 0:
                    art = self._art(ca.value if w < 1 or same else cb.value)
                    if art is not None:
                        painter.place(art, x, y, s, col, 100 * dim, tag=f"e{uid}")
                    continue
                self._change(painter, ca.value, cb.value, w, x, y, col, dim, op.style, uid,
                             avail=float(L.colw[j]) + s * 0.5 if ticking else None,
                             now=None if shown is None else float(shown[i, j]))
            else:
                art = self._art(cb.value)
                if art is not None:
                    k = 0.55 + 0.45 * w
                    painter.place(art, pb[0], pb[1] - (1 - k) * s * 0.3, s * k, self._cell_color(cb), 100 * w * dim)
        for uid, (i, j, ca) in a_cells.items():
            if uid in b_cells:
                continue
            art = self._art(ca.value)
            if art is not None:
                k = 1 - 0.45 * w
                pa = La.pos[uid]
                painter.place(art, pa[0], pa[1] - (1 - k) * s * 0.3, s * k, self._cell_color(ca), 100 * (1 - w))
        if op.overlay is not None:
            op.overlay(self, op, u, L, painter)
        if op.label:
            self._op_label(op, u, L, painter)

    def _widen(self, op, L, u):
        """While numbers tick, columns make room for their decimals (opening at the start, closing at the end)."""
        need = op.extra.get("need")
        if need is None:
            n, m = op.b.shape
            need = np.zeros(m)
            k = self.size / 10.0
            for i, j, cb in op.b.cells():
                ca = op.a.rows[i][j]
                along = op.extra.get("path")
                if along is not None and _is_num(ca.value) and _is_num(cb.value):
                    for f in np.linspace(0, 1, 9):
                        need[j] = max(need[j], number_art(number_spec(float(along(f)[i, j]), self.digits,
                                                                      fractions=False)).w * k)
                elif _is_num(ca.value) and _is_num(cb.value) and ca.value != cb.value:
                    for f in (0.0, 0.37, 0.5, 0.73, 1.0):
                        v = float(ca.value) + (float(cb.value) - float(ca.value)) * f
                        need[j] = max(need[j], number_art(number_spec(v, self.digits, fractions=False)).w * k)
            op.extra["need"] = need
        w = _smooth(_win(u, *op.window))
        bump = min(_win(w, 0.0, 0.08), 1 - _win(w, 0.92, 1.0))
        bump = _smooth(bump)
        extra = np.maximum(0.0, need - L.colw) * bump
        if not extra.any():
            return L
        total = float(extra.sum())
        shift = {"left": 0.0, "center": total / 2, "right": total}[self.anchor]
        cum = np.r_[0.0, np.cumsum(extra)[:-1]]
        out = _Layout()
        out.xs = L.xs + cum + extra / 2 - shift
        out.ys, out.asc, out.desc = L.ys, L.asc, L.desc
        out.colw = L.colw + extra
        x0, y0, x1, y1 = L.box
        out.box = (x0 - shift, y0, x1 + total - shift, y1)
        out.bar = None
        if L.bar is not None and op.b.aug is not None:
            j = op.b.aug
            out.bar = (out.xs[j - 1] + out.colw[j - 1] / 2 + out.xs[j] - out.colw[j] / 2) / 2
        out.pos = {}
        return out

    def _travel(self, pa, pb, u, arc):
        x = pa[0] + (pb[0] - pa[0]) * u
        y = pa[1] + (pb[1] - pa[1]) * u
        if arc and (pa[0] != pb[0] or pa[1] != pb[1]):
            dx, dy = pb[0] - pa[0], pb[1] - pa[1]
            d = float(np.hypot(dx, dy))
            # perpendicular to the way it goes, one side going down / right, the other going up / left
            nx, ny = dy / d, -dx / d
            k = np.tan(np.radians(abs(arc)) / 4) * d * 2 * np.sin(np.pi * u) * np.sign(arc)
            x, y = x + nx * k * 0.5, y + ny * k * 0.5
        return float(x), float(y)

    def _change(self, painter, va, vb, w, x, y, col, dim, style, uid, avail=None, now=None):
        s = self.size
        if style == "tick" and _is_num(va) and _is_num(vb):
            if w >= 1:
                art = self._art(vb)
            else:
                v = float(va) + (float(vb) - float(va)) * w if now is None else now
                art = number_art(number_spec(v, self.digits, fractions=False))
            k = 1.0
            if avail is not None and art.w * s / 10.0 > avail:
                k = max(0.55, avail / (art.w * s / 10.0))  # while the column opens: squeezed, never overlapping
            painter.place(art, x, y, s * k, col, 100 * dim, tag=f"e{uid}")
            return
        if style == "pop":
            if w < 0.5:
                k = 1 - 0.5 * (w / 0.5)
                art, op = self._art(va), 100 * (1 - w / 0.5)
            else:
                k = 0.5 + 0.5 * ((w - 0.5) / 0.5)
                k = k + 0.18 * np.sin(np.pi * (w - 0.5) / 0.5)  # a small overshoot
                art, op = self._art(vb), 100 * ((w - 0.5) / 0.5)
            if art is not None:
                painter.place(art, x, y - (1 - k) * s * 0.3, s * k, col, op * dim, tag=f"e{uid}")
            return
        for v, op in ((va, 1 - w), (vb, w)):  # fade
            art = self._art(v)
            if art is not None:
                painter.place(art, x, y, s, col, 100 * op * dim, tag=f"e{uid}")

    def _op_label(self, op, u, L, painter):
        t = T()
        lv = min(_win(u, 0.0, 0.15), 1 - _win(u, 0.88, 1.0))
        if lv <= 0.01:
            return
        if self.labels == "none":
            return
        art = tex_art(op.label)
        if self.labels == "below":
            painter.place(art, (L.box[0] + L.box[2]) / 2, L.box[3] + self.size * 1.25, self.size * 0.8, t.soft,
                          100 * lv, anchor="center")
            return
        i = op.label_row if op.label_row is not None else None
        y = float(L.ys[i]) if i is not None and i < len(L.ys) else (L.box[1] + L.box[3]) / 2 + self.size * 0.3
        painter.place(art, L.box[2] + self.size * 0.9, y, self.size * 0.8, t.soft, 100 * lv, anchor="left")

    def __call__(self):
        painter = Painter()
        k, u, st = self._now()
        if k is None:
            self._draw_static(st, painter)
        else:
            self._draw_op(self._ops[k], u, painter)
        painter.flush()

    def draw_state(self, k: int = -1):
        """Draw the state after operation $k$ ($-1$: the last) as it is, whatever the timeline says (for stills)."""
        painter = Painter()
        self._draw_static(self._states[k], painter)
        painter.flush()

    # ------------------------------------------------------------ value changes
    def _new_values(self, entries):
        rows = self._rows(entries)
        return [[_exact(v, self.exact) for v in r] for r in rows]

    def to(self, entries, style: str = "tick", label: str | None = None, path: str | None = None) -> Animation:
        r"""Change every entry to ``entries``: numbers tick to their new values (``style="pop"``: shrink out, grow
        in; ``"fade"``: cross-fade). A different shape adds or removes rows and columns at the end (fading).

        ``path``: None (the default) blends entry by entry, which is honest, but a map it drives flattens on the way
        when $\det$ changes sign. ``"polar"`` (or ``"exp"``, ``"auto"``, ``"linear"``: a
        :class:`~splinx.math.MatrixPath` mode) moves a square numeric matrix along that path instead (a rotation turns
        rigidly; a change of orientation folds the plane across one line, the only direction that passes through 0,
        instead of everything blending flat), its entries ticking to the matrix actually shown at each moment."""
        if path is not None and style != "tick":
            raise ValueError('path= needs style="tick" (the entries tick along the path)')
        new = self._new_values(entries)
        a = self.state
        n, m = len(new), len(new[0])
        rows = []
        for i in range(n):
            r = []
            for j in range(m):
                if i < a.shape[0] and j < a.shape[1]:
                    r.append(a.rows[i][j].copy(value=new[i][j]))
                else:
                    r.append(_Cell(new[i][j]))
            rows.append(r)
        aug = a.aug if a.aug is not None and a.aug < m else None
        b = _State(rows, aug)
        op = _Op("to", a, b, style=style)
        if path is not None:
            from .linalg import MatrixPath
            if a.shape != b.shape or n != m or not all(_is_num(c.value) for st in (a, b) for _, _, c in st.cells()):
                raise ValueError("path= needs a square matrix of numbers keeping its shape")
            op.extra["path"] = MatrixPath(b.numeric(), path, start=a.numeric())
        return self._push(b, op, label or "matrix")

    def set(self, i: int, j: int, value, style: str = "pop", color: str | None = None, window=(0.0, 1.0)) -> Animation:
        """Change entry (i, j) (``style`` as in :meth:`to`; blank cells fill in), optionally recolouring it;
        ``window``: the part of the play it happens in."""
        a = self.state
        b = a.copy()
        c = b.rows[i][j]
        c.value = _exact(value, self.exact)
        if color is not None:
            c.color = color
        return self._push(b, _Op("set", a, b, style=style, window=window), f"entry {i + 1},{j + 1}")

    def recolor(self, cells, color: str | None) -> Animation:
        """Entries ``[(i, j), …]`` (or "all") turn ``color`` (None: back to the matrix's ink)."""
        a = self.state
        b = a.copy()
        n, m = b.shape
        targets = [(i, j) for i in range(n) for j in range(m)] if cells == "all" else cells
        for i, j in targets:
            b.rows[i][j].color = color
        return self._push(b, _Op("recolor", a, b, style="fade"), "colour")

    def morph(self, entries, arc="auto") -> Animation:
        """Turn into ``entries`` by matching glyphs (as :class:`~splinx.anim.TransformMatchingTex`): digits both
        have fly to their new places, the rest fades."""
        from ..anim.morphs import Morph
        new = self._new_values(entries)
        a = self.state
        n, m = len(new), len(new[0])
        b = _State([[_Cell(v) for v in r] for r in new], a.aug if a.aug is not None and a.aug < m else None)
        op = _Op("morph", a, b, style="fade")
        st_a, st_b = a, b

        def draw_a():
            p = Painter()
            self._draw_static(st_a, p)
            p.flush()

        def draw_b():
            p = Painter()
            self._draw_static(st_b, p)
            p.flush()
        op.morph = _LazyMorph(lambda: Morph(draw_a, draw_b, arc=arc, unmatched="fade"))
        return self._push(b, op, "morph")


    # ------------------------------------------------------------ row operations
    def _num_rows(self, st=None):
        st = st or self.state
        for i, j, c in st.cells():
            if not _is_num(c.value):
                raise ValueError(f"row operations need numbers: entry ({i}, {j}) is {c.value!r}")

    @staticmethod
    def _coef(k) -> str:
        if k == 1:
            return ""
        if k == -1:
            return "-"
        return latex(k)

    def swap_rows(self, i: int, j: int, label: bool = True, arc: float = 70.0) -> Animation:
        r"""Rows $i$ and $j$ trade places, passing each other on arcs (label $R_i \leftrightarrow R_j$)."""
        a = self.state
        b = a.copy()
        b.rows[i], b.rows[j] = b.rows[j], b.rows[i]
        lab = rf"$R_{{{i + 1}}} \leftrightarrow R_{{{j + 1}}}$" if label else None
        op = _Op("swap", a, b, style="fade", arc=arc, label=lab, label_row=min(i, j))
        op.overlay = _flash_rows([i, j], T().sky)
        return self._push(b, op, f"R{i + 1} ↔ R{j + 1}")

    def scale_row(self, i: int, k, label: bool = True, pivot: int | None = None) -> Animation:
        r"""Row $i$ times $k$ (exact with Fractions); its entries pop to their new values (label $R_i \to k R_i$).
        ``pivot``: that column's entry of the row turns sky (a pivot made 1)."""
        self._num_rows()
        k = _exact(k, self.exact)
        if k == 0:
            raise ValueError("scaling a row by 0 is not a row operation")
        a = self.state
        b = a.copy()
        for c in b.rows[i]:
            c.value = _exact(c.value * k, self.exact) if isinstance(k, Fraction) and isinstance(c.value, Fraction) \
                else _exact(float(c.value) * float(k), self.exact)
        if pivot is not None:
            b.rows[i][pivot].color = T().sky
        lab = rf"$R_{{{i + 1}}} \to {self._coef(k)}R_{{{i + 1}}}$" if label else None
        op = _Op("scale", a, b, style="pop", window=(0.25, 0.9), label=lab, label_row=i)
        op.overlay = _flash_rows([i], T().sky)
        return self._push(b, op, f"R{i + 1} → k·R{i + 1}")

    def add_row(self, dst: int, src: int, k, label: bool = True, pivot=None) -> Animation:
        r"""Row ``dst`` plus $k$ times row ``src``: copies of $k$ times row ``src`` fly onto row ``dst``, then its
        entries pop to their sums (label $R_d \to R_d + k R_s$)."""
        return self.add_rows([(dst, src, k)], label=label, pivot=pivot)

    def add_rows(self, ops, label: bool = True, pivot=None) -> Animation:
        """Several ``(dst, src, k)`` row additions at once (one animation, for example clearing a pivot's column)."""
        self._num_rows()
        a = self.state
        b = a.copy()
        ghosts, labels = [], []
        for dst, src, k in ops:
            k = _exact(k, self.exact)
            if dst == src:
                raise ValueError("add_row: dst and src must differ")
            vals = []
            for j, c in enumerate(b.rows[dst]):
                sv = a.rows[src][j].value
                add = sv * k if isinstance(sv, Fraction) and isinstance(k, Fraction) else float(sv) * float(k)
                c.value = _exact(c.value + add if isinstance(c.value, Fraction) and isinstance(add, Fraction)
                                 else float(c.value) + float(add), self.exact)
                vals.append(_exact(add, self.exact))
            ghosts.append((dst, src, vals))
            sign = "-" if k < 0 else "+"
            mag = self._coef(abs(k))
            labels.append(rf"R_{{{dst + 1}}} \to R_{{{dst + 1}}} {sign} {mag}R_{{{src + 1}}}")
        if pivot is not None:
            pi, pj = pivot
            b.rows[pi][pj].color = T().sky
        lab = ("$" + r",\ ".join(labels) + "$") if label else None
        op = _Op("add", a, b, style="pop", window=(0.66, 0.98), label=lab,
                 label_row=ops[0][0] if len(ops) == 1 else None)
        op.overlay = _ghost_rows(ghosts)
        op.adjust = _open_rows([(d, sr) for d, sr, _ in ops])
        return self._push(b, op, ", ".join(f"R{d + 1} += k·R{s_ + 1}" for d, s_, _ in ops))

    def rref(self, columns: int | None = None, group: bool = False, pivots: bool = True) -> list:
        r"""Gauss–Jordan elimination to reduced row echelon form, as row operations (exact with Fractions).

        For each pivot column: a swap if needed, a scaling to 1, then the other rows cleared (one animation each, or one
        per column with ``group``). ``columns`` reduces only the first that many (for $[A \mid I]$). Lit pivots turn
        sky. Returns the animations, to play one by one."""
        self._num_rows()
        n, m = self.shape
        cols = m if columns is None else columns
        A = [[c.value for c in r] for r in self.state.rows]
        steps, r = [], 0
        for c in range(cols):
            if r >= n:
                break
            cand = [p for p in range(r, n) if A[p][c] != 0]
            if not cand:
                continue
            p = r if A[r][c] != 0 else next((q for q in cand if abs(A[q][c]) == 1), cand[0])
            if p != r:
                steps.append(self.swap_rows(r, p))
                A[r], A[p] = A[p], A[r]
            piv = A[r][c]
            marked = False
            if piv != 1:
                k = Fraction(1) / piv if isinstance(piv, Fraction) else 1.0 / piv
                steps.append(self.scale_row(r, k, pivot=c if pivots else None))
                A[r] = [x * k for x in A[r]]
                marked = True
            elims = [(i, r, -A[i][c]) for i in range(n) if i != r and A[i][c] != 0]
            if elims:
                mark = (r, c) if pivots and not marked else None
                if group:
                    steps.append(self.add_rows(elims, pivot=mark))
                else:
                    for q, (i, _, k) in enumerate(elims):
                        steps.append(self.add_row(i, r, k, pivot=mark if q == 0 else None))
                for i, _, k in elims:
                    A[i] = [x + k * y for x, y in zip(A[i], A[r])]
                marked = True
            if pivots and not marked:
                steps.append(self.recolor([(r, c)], T().sky))
            r += 1
        return steps

    def inverse(self, group: bool = False) -> list:
        r"""The inverse by Gauss–Jordan elimination on the augmented matrix, played step by step.

        The identity slides in beside $A$ to make $[A \mid I]$, row operations reduce the left block to $I$, and the
        right block, $A^{-1}$, slides out alone. Returns the animations (exact for integer matrices); raises ValueError
        for a singular matrix."""
        self._num_rows()
        n, m = self.shape
        if n != m:
            raise ValueError("inverse: a square matrix")
        if abs(np.linalg.det(self.array())) < 1e-12:
            raise ValueError("inverse: the matrix is singular")
        I = [[Fraction(int(i == j)) for j in range(n)] for i in range(n)]
        steps = [self.augment(I)]
        steps += self.rref(columns=n, group=group)
        steps.append(self.take_columns(n, 2 * n))
        return steps

    # ------------------------------------------------------------ shape changes
    def transpose(self, arc: float = 55.0) -> Animation:
        """Entries fly across the diagonal to $(j, i)$; the brackets reshape."""
        a = self.state
        n, m = a.shape
        b = _State([[a.rows[i][j].copy() for i in range(n)] for j in range(m)], None)
        return self._push(b, _Op("transpose", a, b, style="fade", arc=arc), "transpose")

    def append_row(self, values, at: int | None = None) -> Animation:
        """A new row (fading in) at index ``at`` (default: the end); the others make room."""
        a = self.state
        b = a.copy()
        n, m = a.shape
        vals = list(values)
        if len(vals) != m:
            raise ValueError(f"append_row: {m} values")
        b.rows.insert(n if at is None else at, [_Cell(_exact(v, self.exact)) for v in vals])
        return self._push(b, _Op("resize", a, b, style="fade"), "add row")

    def append_column(self, values, at: int | None = None) -> Animation:
        a = self.state
        b = a.copy()
        n, m = a.shape
        vals = list(values)
        if len(vals) != n:
            raise ValueError(f"append_column: {n} values")
        for r, v in zip(b.rows, vals):
            r.insert(m if at is None else at, _Cell(_exact(v, self.exact)))
        if b.aug is not None and at is not None and at < b.aug:
            b.aug += 1
        return self._push(b, _Op("resize", a, b, style="fade"), "add column")

    def remove_row(self, i: int) -> Animation:
        a = self.state
        b = a.copy()
        del b.rows[i]
        return self._push(b, _Op("resize", a, b, style="fade"), "remove row")

    def remove_column(self, j: int) -> Animation:
        a = self.state
        b = a.copy()
        for r in b.rows:
            del r[j]
        if b.aug is not None and j < b.aug:
            b.aug -= 1
        return self._push(b, _Op("resize", a, b, style="fade"), "remove column")

    def augment(self, B, bar: bool = True) -> Animation:
        r"""Augment with ``B`` to make $[A \mid B]$: the columns of $B$ slide in on the right behind a bar."""
        a = self.state
        n, m = a.shape
        rows = self._rows(B)
        if len(rows) != n:
            raise ValueError(f"augment: {n} rows")
        b = a.copy()
        for r, extra in zip(b.rows, rows):
            r.extend(_Cell(_exact(v, self.exact)) for v in extra)
        b.aug = m if bar else None
        op = _Op("augment", a, b, style="fade")
        return self._push(b, op, "augment")

    def take_columns(self, j0: int, j1: int) -> Animation:
        r"""Keep columns $j_0, \dots, j_1 - 1$ (the rest fade out, the kept ones slide into place)."""
        a = self.state
        b = _State([[c.copy() for c in r[j0:j1]] for r in a.rows], None)
        return self._push(b, _Op("take", a, b, style="fade"), "take columns")



def _flash_rows(rows, color):
    """A band over those rows rising and falling with the operation."""
    def overlay(m, op, u, L, painter):
        lv = np.sin(np.pi * u)
        if lv <= 0.01:
            return
        for i in rows:
            if i < len(L.ys):
                x0, y0, x1, y1 = m._box(L, i, i, 0, len(L.xs) - 1)
                _draw.rect(x0, y0, x1 - x0, y1 - y0, radius=m.size * 0.25, fill=color, stroke=None, opacity=20 * lv)
    return overlay


def _gap(u):
    """How open the room under a target row is: opening early, closing once the sums are in."""
    return _smooth(min(_win(u, 0.0, 0.18), 1 - _win(u, 0.8, 1.0)))


def _open_rows(pairs):
    """Room for a row of copies beside each target row, on the side its source row is (so the copies never cross
    the target): rows past the room move down, the others up."""
    def adjust(m, op, L, u):
        g = _gap(u)
        if g <= 0:
            return L
        pitch = m.size * 1.25
        n = len(L.ys)
        shift = np.zeros(n)
        for d, src in pairs:
            shift[np.arange(n) >= d if src < d else np.arange(n) > d] += pitch * g
        total = pitch * g * len(pairs)
        shift -= total / 2
        out = _Layout()
        out.xs, out.asc, out.desc, out.colw = L.xs, L.asc, L.desc, L.colw
        out.ys = L.ys + shift
        x0, y0, x1, y1 = L.box
        out.box = (x0, y0 - total / 2, x1, y1 + total / 2)
        out.bar, out.pos = L.bar, {}
        return out
    return adjust


def _ghost_rows(ghosts):
    """$k$ times row src as a row of small lilac copies: they fly from row src into the room under row dst, then rise
    into it as its entries pop to their sums."""
    def overlay(m, op, u, L, painter):
        t = T()
        s = m.size
        band = np.sin(np.pi * min(1.0, u / 0.66))
        pitch = s * 1.25 * _gap(u)
        for dst, src, vals in ghosts:
            if band > 0.01 and src < len(L.ys):
                x0, y0, x1, y1 = m._box(L, src, src, 0, len(L.xs) - 1)
                _draw.rect(x0, y0, x1 - x0, y1 - y0, radius=s * 0.25, fill=t.lilac, stroke=None, opacity=14 * band)
            fly = _smooth(_win(u, 0.08, 0.42))
            merge = _smooth(_win(u, 0.6, 0.8))
            if merge >= 1 or dst >= len(L.ys):
                continue
            ya = float(L.ys[src])
            yb = float(L.ys[dst]) + (pitch if src > dst else -pitch)
            for j, v in enumerate(vals):
                if j >= len(L.xs):
                    continue
                x = float(L.xs[j])
                y = ya + (yb - ya) * fly
                y = y + (float(L.ys[dst]) - y) * merge
                k = (1 - 0.25 * fly) * (1 - 0.3 * merge)
                art = number_art(number_spec(v, m.digits, m.fractions, m.max_den))
                painter.place(art, x, y, s * k, t.lilac, 100 * min(1.0, fly * 2.5) * (1 - merge))
    return overlay


class _LazyMorph:
    def __init__(self, make):
        self.make, self.m = make, None

    def draw(self, u):
        if self.m is None:
            self.m = self.make()
        self.m.draw(u)
