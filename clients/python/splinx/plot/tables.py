"""Matrices and tables.

A matrix is typeset in LaTeX with each entry tagged, so that single entries can be picked out, coloured or carried
across a transform to another matrix. A table lays out rows of numbers or LaTeX with labels, lines and highlight
plates, every cell a drawing function of its own that can be added or animated on its own.

    M = lambda: sx.matrix([[1, 2], [3, 4]], 60, 80, 14)          # a LaTeX matrix; sx.entry(M, 0, 1) is the 2
    T = sx.Table([[1, 2.5], [3, 4]], 150, 40, col_labels=["$a$", "$b$"], row_labels=["first", "second"])
    sx.add(T.grid, *T.cells())                                   # lines, then every entry (each one animatable)
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..annotate import part

__all__ = ["matrix", "entry", "Table"]

_ENV = {"[": "bmatrix", "(": "pmatrix", "|": "vmatrix", "||": "Vmatrix", "{": "Bmatrix", "": "matrix"}


def _latex(v, fmt) -> str:
    return v if isinstance(v, str) else fmt.format(v)


def matrix(rows, x, y, size=12.0, brackets="[", color=_draw.INK, anchor="left", valign="middle", fmt="{:g}",
           colors=None) -> float:
    """Typesets a matrix with each entry tagged, and returns its width.

    The matrix of ``rows`` (numbers, formatted with ``fmt``, or LaTeX) stands at ``(x, y)``, in ``brackets`` ``"["``,
    ``"("``, ``"|"``, ``"||"``, ``"{"`` or ``""``. Each entry is tagged by its row and column, ``m0_0``, ``m0_1`` and so on: :func:`entry` gives its
    glyphs, and a :class:`~splinx.transitions.Transform` between two matrices pairs entries by position.
    Returns the width."""
    env = _ENV.get(brackets)
    if env is None:
        raise ValueError(f"brackets: one of {', '.join(repr(k) for k in _ENV)}")
    body = r" \\ ".join(" & ".join(rf"\morphid{{m{i}_{j}}}{{{_latex(v, fmt)}}}" for j, v in enumerate(row))
                         for i, row in enumerate(rows))
    return _draw.tex(rf"$\begin{{{env}}}{body}\end{{{env}}}$", x, y, size, color, anchor, valign=valign, colors=colors)


def entry(obj, i: int, j: int):
    """The glyphs of entry (i, j) (0-based) of a drawing made with :func:`matrix`, as a Drawing."""
    return part(obj, f"m{i}_{j}")


class Table:
    """A table of numbers or LaTeX with labels, lines and highlight plates, every cell drawable on its own.

    The ``rows`` (numbers formatted with ``fmt``, or LaTeX) stand with the top-left at ``(x, y)``: columns as wide
    as their widest entry, rows as tall as the tallest, ``pad`` pt around each. ``col_labels`` / ``row_labels``
    head the columns / rows; ``lines`` is ``"inner"`` (between cells, the default), ``"all"`` (a box too),
    ``"header"`` (only under the column labels and right of the row labels) or ``"none"``.

    ``T.grid`` draws the lines, ``T.cell(i, j)`` one entry (0-based, data; -1 the label row / column),
    ``T.cells()`` every entry and label, ``T.row(i)`` / ``T.column(j)`` a line of them, ``T.box(i, j)``,
    ``T.row_box(i)``, ``T.column_box(j)`` their boxes; ``T.highlight(i, j)``, ``T.highlight_row(i)``,
    ``T.highlight_column(j)`` plates and ``T.outline(i, j)`` a box, all drawing functions to add or animate. The
    table itself is callable (all of it). ``font=``: entries in a plain font (:func:`splinx.draw.text`) instead
    of LaTeX."""

    def __init__(self, rows, x, y, size=9.0, col_labels=None, row_labels=None, pad=6.0, lines="inner",
                 color=_draw.INK, line_color=_draw.MUTED, width=0.6, fmt="{:g}", header_color=None, font=None,
                 weight="regular"):
        if lines not in ("inner", "all", "header", "none"):
            raise ValueError("lines: 'inner', 'all', 'header' or 'none'")
        self.x, self.y, self.size, self.pad, self.lines = float(x), float(y), size, pad, lines
        self.color, self.line_color, self.width = color, line_color, width
        self.header_color = header_color or color
        self.data = [[_latex(v, fmt) for v in row] for row in rows]
        self.nr = len(self.data)
        self.nc = max((len(r) for r in self.data), default=0)
        self.top = col_labels is not None
        self.side = row_labels is not None
        self.col_labels = [_latex(v, fmt) for v in (col_labels or [])]
        self.row_labels = [_latex(v, fmt) for v in (row_labels or [])]
        # the whole grid of texts, labels included: (grid row, grid col) → LaTeX
        g = {}
        for i, row in enumerate(self.data):
            for j, s in enumerate(row):
                g[(i + self.top, j + self.side)] = s
        for j, s in enumerate(self.col_labels[: self.nc]):
            g[(0, j + self.side)] = s
        for i, s in enumerate(self.row_labels[: self.nr]):
            g[(i + self.top, 0)] = s
        self._texts = g
        R, C = self.nr + self.top, self.nc + self.side
        self.font, self.weight = font, weight
        boxes = {k: self._measure(s) for k, s in g.items() if s}
        self._colw = [max([boxes[(r, c)]["w"] for r in range(R) if (r, c) in boxes] or [0.0]) + 2 * pad for c in range(C)]
        self._asc = max([b["ascent"] for b in boxes.values()] or [size * 0.7])
        self._desc = max([b["descent"] for b in boxes.values()] or [size * 0.2])
        self._rowh = self._asc + self._desc + 2 * pad
        self._xs = self.x + np.r_[0, np.cumsum(self._colw)]
        self._R, self._C = R, C
        self.__name__ = "Table"

    def _measure(self, s):
        if self.font is None:
            return _draw.texbox(s, self.size)
        from ..plaintext import textbox
        return textbox(s, self.size, font=self.font, weight=self.weight)

    def _gbox(self, r, c):
        return (float(self._xs[c]), self.y + r * self._rowh, float(self._xs[c + 1]), self.y + (r + 1) * self._rowh)

    def _grid_rc(self, i: int, j: int) -> tuple:
        """Data cell (i, j) in grid rows / columns; -1 is the label row / column (when there is one)."""
        r = 0 if i == -1 and self.top else i + self.top
        c = 0 if j == -1 and self.side else j + self.side
        if not (0 <= r < self._R and 0 <= c < self._C):
            raise IndexError(f"no cell ({i}, {j}) in a {self.nr} × {self.nc} table")
        return r, c

    def box(self, i: int, j: int) -> tuple:
        """The box ``(x0, y0, x1, y1)`` of data cell ``(i, j)``; ``-1`` stands for the label row or column."""
        return self._gbox(*self._grid_rc(i, j))

    def row_box(self, i: int) -> tuple:
        """The box of data row ``i``, its label included; ``-1`` is the label row."""
        r, _ = self._grid_rc(i, 0 if self.nc else -1)
        return (self.x, self._gbox(r, 0)[1], float(self._xs[-1]), self._gbox(r, 0)[3])

    def column_box(self, j: int) -> tuple:
        """The box of data column ``j``, its label included; ``-1`` is the label column."""
        _, c = self._grid_rc(0 if self.nr else -1, j)
        return (self._gbox(0, c)[0], self.y, self._gbox(0, c)[2], self.y + self._R * self._rowh)

    def _plate(self, box, color, opacity, pad, radius, stroke=None, width=1.2):
        x0, y0, x1, y1 = box
        fill = None if stroke else color
        return lambda: _draw.rect(x0 - pad, y0 - pad, x1 - x0 + 2 * pad, y1 - y0 + 2 * pad, radius=radius, fill=fill,
                                  stroke=stroke, width=width, opacity=opacity)

    def highlight(self, i: int, j: int, color: str = "#1EAAF3", opacity: float = 30, pad: float = -1.0,
                  radius: float = 2.0):
        """A drawing function of a filled plate over cell ``(i, j)``.

        The plate reaches ``pad`` pt beyond the cell (negative: inside it). Add it before the table, or fade it in
        with ``sx.play(sx.FadeIn(T.highlight(1, 2)))``."""
        return self._plate(self.box(i, j), color, opacity, pad, radius)

    def highlight_row(self, i: int, color: str = "#1EAAF3", opacity: float = 22, pad: float = -1.0,
                      radius: float = 2.0):
        """A plate over row i, labels included."""
        return self._plate(self.row_box(i), color, opacity, pad, radius)

    def highlight_column(self, j: int, color: str = "#1EAAF3", opacity: float = 22, pad: float = -1.0,
                         radius: float = 2.0):
        """A plate over column j, labels included."""
        return self._plate(self.column_box(j), color, opacity, pad, radius)

    def outline(self, i: int, j: int, color: str = "#1EAAF3", width: float = 1.4, pad: float = -1.0,
                radius: float = 2.0):
        """A drawing function of a box around cell (i, j) (``sx.Create`` draws it in)."""
        return self._plate(self.box(i, j), color, None, pad, radius, stroke=color, width=width)

    def row(self, i: int):
        """A drawing function of the entries of row ``i``, its label included; ``-1`` is the label row."""
        r, _ = self._grid_rc(i, 0 if self.nc else -1)
        return lambda: [self._text(r, c) for c in range(self._C)]

    def column(self, j: int):
        """A drawing function of the entries of column ``j``, its label included; ``-1`` is the label column."""
        _, c = self._grid_rc(0 if self.nr else -1, j)
        return lambda: [self._text(r, c) for r in range(self._R)]

    def bbox(self) -> tuple:
        return (self.x, self.y, float(self._xs[-1]), self.y + self._R * self._rowh)

    def _text(self, r, c):
        s = self._texts.get((r, c))
        if not s:
            return
        x0, y0, x1, _ = self._gbox(r, c)
        header = (self.top and r == 0) or (self.side and c == 0)
        col = self.header_color if header else self.color
        if self.font is None:
            _draw.tex(s, (x0 + x1) / 2, y0 + self.pad + self._asc, self.size, col, anchor="center")
        else:
            from ..plaintext import text
            text(s, (x0 + x1) / 2, y0 + self.pad + self._asc, self.size, col, anchor="center", font=self.font,
                 weight=self.weight)

    def cell(self, i: int, j: int):
        """A drawing function of data entry ``(i, j)``; an index of ``-1`` gives a label."""
        r, c = self._grid_rc(i, j)
        return lambda: self._text(r, c)

    def cells(self) -> list:
        """Drawing functions of every entry and label, row by row."""
        return [(lambda r=r, c=c: self._text(r, c)) for r in range(self._R) for c in range(self._C)
                if self._texts.get((r, c))]

    def grid(self):
        """The table's lines."""
        x0, y0, x1, y1 = self.bbox()
        segs = []
        if self.lines in ("inner", "all"):
            segs += [[(float(x), y0), (float(x), y1)] for x in self._xs[1:-1]]
            segs += [[(x0, y0 + r * self._rowh), (x1, y0 + r * self._rowh)] for r in range(1, self._R)]
        elif self.lines == "header":
            if self.top:
                segs.append([(x0, y0 + self._rowh), (x1, y0 + self._rowh)])
            if self.side:
                segs.append([(float(self._xs[1]), y0), (float(self._xs[1]), y1)])
        if segs:
            _draw.multi(segs, stroke=self.line_color, width=self.width)
        if self.lines == "all":
            _draw.rect(x0, y0, x1 - x0, y1 - y0, fill=None, stroke=self.line_color, width=self.width)

    def __call__(self):
        self.grid()
        for f in self.cells():
            f()
