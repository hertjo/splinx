r"""Matrix arithmetic played out step by step, with products entry by entry and determinants by the classical rules.

This module animates the computations students do by hand, so that each entry or term can be followed as it is
formed. A product fills in entry by entry, each the dot product of a row and a column, written out as it goes.
A determinant is worked beside its matrix by the $2 \times 2$ cross rule, Sarrus' diagonals for $3 \times 3$, or
cofactor expansion along the first row with each minor left lit. Results are exact (fractions where the entries
are). The matrices are :class:`~splinx.math.matrices.Matrix` objects and can be animated further.

    AB = sm.MatMul([[1, 2], [3, 4]], [[5, 6], [7, 8]], 40, 120)
    sx.add(AB)
    for s in AB.steps():
        sx.play(s, duration=1.2)
    D = sm.Determinant([[2, 1, 3], [0, 4, 1], [5, 2, 0]], 40, 120, method="sarrus")
"""
from __future__ import annotations

from fractions import Fraction

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Animation, Together, Value
from ._typeset import Painter, expr_art, tex_art
from .matrices import Matrix, _exact, _is_num, _smooth, _win
from .theme import T

__all__ = ["MatMul", "Determinant"]


def _prod(a, b):
    if isinstance(a, Fraction) and isinstance(b, Fraction):
        return a * b
    return float(a) * float(b)


def _sum(xs):
    out = Fraction(0)
    for x in xs:
        out = out + x if isinstance(out, Fraction) and isinstance(x, Fraction) else float(out) + float(x)
    return out


def _lerp_box(a, b, u):
    return tuple(p + (q - p) * u for p, q in zip(a, b))


def _box(b, color, opacity, width, radius, fill=False):
    x0, y0, x1, y1 = b
    if fill:
        _draw.rect(x0, y0, x1 - x0, y1 - y0, radius=radius, fill=color, stroke=None, opacity=opacity)
    else:
        _draw.rect(x0, y0, x1 - x0, y1 - y0, radius=radius, fill=None, stroke=color, width=width, opacity=opacity)


class MatMul:
    r"""A matrix product computed entry by entry, each entry written as the dot product of a row and a column.

    $A$, $B$ and the product $C$ (blank, filling in) stand side by side from (x, middle y). Each step lights row $i$
    of $A$ (sky) and column $j$ of $B$ (violet), writes the dot product

    $$c_{ij} = \sum_k a_{ik} b_{kj}$$

    term by term under them, and pops $c_{ij}$ in (lilac). $B$ may be a vector. ``ab.steps()`` gives one animation
    per entry (row by row); ``ab.A``, ``ab.B``, ``ab.C`` are the :class:`Matrix` objects (animate them further as you
    like); ``ab.value`` is the product (exact)."""

    def __init__(self, A, B, x: float, y: float, size: float = 14.0, gap: float | None = None, expr=True):
        rows = Matrix._rows
        a = [[_exact(v, True) for v in r] for r in rows(A)]
        b = [[_exact(v, True) for v in r] for r in rows(B)]
        if len(a[0]) != len(b):
            raise ValueError(f"MatMul: {len(a)}×{len(a[0])} times {len(b)}×{len(b[0])} doesn't fit")
        n, m, p = len(a), len(b), len(b[0])
        self.value = [[_sum(_prod(a[i][k], b[k][j]) for k in range(m)) for j in range(p)] for i in range(n)]
        self.size = size
        g = size * 0.5 if gap is None else gap
        self.A = Matrix(a, x, y, size)
        xa = self.A.bbox()[2] + g
        self.B = Matrix(b, xa, y, size)
        xb = self.B.bbox()[2] + g
        self.eq_x = xb + size * 0.55
        self.C = Matrix([[None] * p for _ in range(n)], xb + size * 1.1 + g, y, size, reserve=self.value)
        self.n, self.m, self.p = n, m, p
        self.a, self.b = a, b
        self.expr = expr
        self.stage = Value(0.0)
        self.__name__ = "MatMul"

    def steps(self, order: str = "rows") -> list:
        """One animation per entry: ``order`` "rows" (row by row) or "columns"."""
        cells = [(i, j) for i in range(self.n) for j in range(self.p)]
        if order == "columns":
            cells = [(i, j) for j in range(self.p) for i in range(self.n)]
        self._cells = cells
        t = T()
        out = []
        for k, (i, j) in enumerate(cells):
            out.append(Together(self.stage.to(k + 1), self.C.set(i, j, self.value[i][j], color=t.lilac,
                                                                 window=(0.62, 0.95)),
                                ease="linear", label=f"c{i + 1}{j + 1}"))
        return out

    def done(self) -> Animation:
        """The highlights and the written product fade away."""
        n = len(getattr(self, "_cells", [])) or self.n * self.p
        return self.stage.to(n + 0.999)

    def _tokens(self, i, j, terms: int, result: bool):
        toks = []
        for k in range(min(terms, self.m)):
            if k:
                toks.append("+")
            toks += [self.a[i][k], "*", self.b[k][j]]
        if result:
            toks += ["=", self.value[i][j]]
        return toks

    def __call__(self):
        t = T()
        s = float(self.stage())
        cells = getattr(self, "_cells", None) or [(i, j) for i in range(self.n) for j in range(self.p)]
        k = int(np.floor(s))
        u = s - k
        if 0 < s and k < len(cells):
            i, j = cells[k]
            # the boxes slide from the previous entry's row / column
            slide = _smooth(_win(u, 0.0, 0.2))
            pi, pj = cells[k - 1] if k > 0 else (i, j)
            ra = _lerp_box(self.A.row_box(pi), self.A.row_box(i), slide)
            cb = _lerp_box(self.B.column_box(pj), self.B.column_box(j), slide)
            fade = 1.0 if k > 0 else _smooth(_win(u, 0.0, 0.15))
            _box(ra, t.sky, 100 * fade, max(1.0, self.size * 0.09), self.size * 0.25)
            _box(cb, t.violet, 100 * fade, max(1.0, self.size * 0.09), self.size * 0.25)
            # the pair of entries being multiplied now
            terms_u = _win(u, 0.15, 0.6)
            q = min(self.m - 1, int(terms_u * self.m))
            if u < 0.62:
                _box(self.A.cell_box(i, q), t.sky, 22, 1, self.size * 0.2, fill=True)
                _box(self.B.cell_box(q, j), t.violet, 26, 1, self.size * 0.2, fill=True)
            _box(self.C.cell_box(i, j), t.lilac, 100 * fade, max(1.0, self.size * 0.07), self.size * 0.2)
            if self.expr:
                n_terms = min(self.m, int(np.ceil(terms_u * self.m - 1e-9))) if terms_u > 0 else 0
                if n_terms:
                    art = expr_art(self._tokens(i, j, n_terms, u >= 0.6))
                    x0, y0, x1, y1 = self._extent()
                    p = Painter()
                    p.place(art, (x0 + x1) / 2, y1 + self.size * 1.6, self.size * 0.9, t.soft, anchor="center")
                    p.flush()
        self.A()
        self.B()
        p = Painter()
        x0, y0, x1, y1 = self.C.bbox()
        p.place(tex_art("="), self.eq_x, (y0 + y1) / 2 + self.size * 0.25, self.size, self.A.color or t.ink,
                anchor="center")
        p.flush()
        self.C()

    def _extent(self):
        a, c = self.A.bbox(), self.C.bbox()
        return (a[0], min(a[1], c[1]), c[2], max(a[3], c[3]))


class Determinant:
    r"""A determinant worked out beside its matrix by the cross rule, Sarrus' rule or cofactor expansion.

    The matrix is drawn with bars from (x, middle y). ``method``:

    - "cross" ($2 \times 2$): the main diagonal in sky, the other in violet, $ad - bc$;
    - "sarrus" ($3 \times 3$): the first two columns copied out, three sky diagonals and three violet ones, each
      product written;
    - "cofactor" (any size): along the first row, each $a_{1j}$ boxed with its row and column dimmed so its minor
      $M_{1j}$ stands out, and $(-1)^{1+j} a_{1j} \det M_{1j}$ written with its sign;
    - "auto": cross for $2 \times 2$, Sarrus for $3 \times 3$, else cofactor.

    The working is written to the ``where`` "right" or "below". ``d.steps()`` gives the animations; ``d.value`` is
    the determinant (exact)."""

    def __init__(self, A, x: float, y: float, size: float = 14.0, method: str = "auto", where: str = "right"):
        if where not in ("right", "below"):
            raise ValueError("where: 'right' or 'below'")
        self.where = where
        rows = Matrix._rows(A)
        self.a = [[_exact(v, True) for v in r] for r in rows]
        n = len(self.a)
        if any(len(r) != n for r in self.a):
            raise ValueError("Determinant: a square matrix")
        if method == "auto":
            method = "cross" if n == 2 else ("sarrus" if n == 3 else "cofactor")
        if method == "cross" and n != 2 or method == "sarrus" and n != 3:
            raise ValueError(f"{method} works for {'2×2' if method == 'cross' else '3×3'} matrices")
        if method not in ("cross", "sarrus", "cofactor"):
            raise ValueError("method: 'auto', 'cross', 'sarrus' or 'cofactor'")
        self.n, self.method, self.size = n, method, size
        self.M = Matrix(self.a, x, y, size, brackets="|")
        self.value = _det(self.a)
        self.stage = Value(0.0)
        self._plan()
        self.__name__ = "Determinant"

    # -- what each step adds
    def _plan(self):
        a, n = self.a, self.n
        terms = []  # (sign, cells, product)
        if self.method == "cross":
            terms = [(1, [(0, 0), (1, 1)], _prod(a[0][0], a[1][1])), (-1, [(0, 1), (1, 0)], _prod(a[0][1], a[1][0]))]
        elif self.method == "sarrus":
            for j in range(3):
                cells = [(r, (j + r) % 3) for r in range(3)]
                terms.append((1, cells, _prod(_prod(a[0][cells[0][1]], a[1][cells[1][1]]), a[2][cells[2][1]])))
            for j in range(3):
                cells = [(r, (j + 2 - r) % 3) for r in range(3)]
                terms.append((-1, cells, _prod(_prod(a[0][cells[0][1]], a[1][cells[1][1]]), a[2][cells[2][1]])))
        else:
            for j in range(n):
                minor = [[a[r][c] for c in range(n) if c != j] for r in range(1, n)]
                terms.append(((-1) ** j, [(0, j)], (a[0][j], _det(minor))))
        self.terms = terms

    def steps(self) -> list:
        """Sarrus: the copies appear, then one step per diagonal; cross and cofactor: one step per term; a last
        step writes the value."""
        out = []
        k = 0
        if self.method == "sarrus":
            k += 1
            out.append(self.stage.to(k))
        for _ in self.terms:
            k += 1
            out.append(self.stage.to(k))
        out.append(self.stage.to(k + 1))
        return out

    def _first(self):
        return 1 if self.method == "sarrus" else 0

    def _tokens(self, upto: int, result: bool):
        toks = ["="]
        for q, (sign, cells, prod) in enumerate(self.terms[:upto]):
            if self.method == "cofactor":
                a0, dm = prod
                if q or sign < 0:
                    toks.append("+" if sign > 0 else "-")
                toks += [a0, "*", "(", dm, ")"]
            else:
                if q or sign < 0:
                    toks.append("+" if sign > 0 else "-")
                toks.append(prod)
        if result:
            toks += ["=", self.value]
        return toks

    def __call__(self):
        t = T()
        s = float(self.stage())
        M = self.M
        k0 = self._first()
        L, _ = M._now_layout()
        x0, y0, x1, y1 = M.bbox()
        step_w = float(L.xs[1] - L.xs[0]) if self.n > 1 else self.size
        # cofactor: the current term's row and column dimmed (its minor stands out), a₁ⱼ boxed
        mask = np.ones((self.n, self.n))
        term = int(np.floor(s)) - k0
        u = s - np.floor(s)
        cur = None
        if s > k0 and 0 <= term < len(self.terms):
            cur = term
        elif s > k0 and term == len(self.terms) and u > 0:
            cur = None
        if self.method == "cofactor" and cur is not None:
            lv = _smooth(_win(u, 0.0, 0.25)) * (1 - _smooth(_win(u, 0.85, 1.0)))
            j = self.terms[cur][1][0][1]
            mask[0, :] -= 0.72 * lv
            mask[:, j] = np.minimum(mask[:, j], 1 - 0.72 * lv)
            mask[0, j] = 1.0
            _box(M.cell_box(0, j), t.sky if self.terms[cur][0] > 0 else t.violet, 100 * lv, max(1.0, self.size * 0.09),
                 self.size * 0.2)
            # the minor's block
            rows = [r for r in range(1, self.n)]
            cols = [c for c in range(self.n) if c != j]
            for c in cols:
                b = M.column_box(c, i0=rows[0], i1=rows[-1])
                _box(b, t.lilac, 16 * lv, 1, self.size * 0.2, fill=True)
        # the matrix (dimmed where asked)
        self._draw_matrix(mask)
        p = Painter()
        if self.method == "sarrus":
            cp = _smooth(_win(s, 0.0, 1.0))
            if cp > 0:
                for r in range(3):
                    for c in range(2):
                        art = M._art(self.a[r][c])
                        x = float(L.xs[2] + step_w * (c + 1)) + self.size * 0.5
                        p.place(art, x, float(L.ys[r]), self.size, t.soft, 100 * cp * 0.8)
        # diagonals (cross, sarrus): each drawn while its step plays, kept faint afterwards
        if self.method in ("cross", "sarrus"):
            for q, (sign, cells, prod) in enumerate(self.terms):
                start = k0 + q
                g = _smooth(_win(s, start, start + 0.6))
                if g <= 0:
                    continue
                col = t.sky if sign > 0 else t.violet
                pts = []
                for r, c in cells:
                    cc = c
                    if self.method == "sarrus":
                        q_ = q if sign > 0 else q - 3
                        cc = (q_ + r) if sign > 0 else (q_ + 2 - r)
                    xx = float(L.xs[cc]) if cc < 3 else float(L.xs[2] + step_w * (cc - 2)) + self.size * 0.5
                    yy = float(L.ys[r]) - self.size * 0.33
                    pts.append((xx, yy))
                pts = np.array(pts)
                d = pts[-1] - pts[0]
                ext = d / max(1e-9, float(np.hypot(*d))) * self.size * 0.55
                a_, b_ = pts[0] - ext, pts[-1] + ext
                now = s - start
                faint = now >= 1.0
                b_ = a_ + (b_ - a_) * g
                _draw.line(float(a_[0]), float(a_[1]), float(b_[0]), float(b_[1]), stroke=col,
                           width=max(1.2, self.size * 0.1), opacity=28 if faint else 85, cap="round")
                if not faint:
                    for (xx, yy) in pts[: max(1, int(np.ceil(g * len(pts))))]:
                        _draw.circle(xx, yy + self.size * 0.0, self.size * 0.62, fill=col, stroke=None, opacity=16)
        # the expression beside the matrix
        done = sum(1 for q in range(len(self.terms)) if s > k0 + q + 0.15)
        result = s > k0 + len(self.terms) + 0.1
        if done:
            art = expr_art(self._tokens(done, result))
            if self.where == "below":
                p.place(art, x0, y1 + self.size * 1.5, self.size * 0.9, t.ink, anchor="left")
            else:
                xr = x1 + self.size * 0.6
                if self.method == "sarrus":
                    xr = float(L.xs[2] + step_w * 2) + self.size * 1.4
                p.place(art, xr, (y0 + y1) / 2 + self.size * 0.33, self.size * 0.9, t.ink, anchor="left")
        p.flush()

    def _draw_matrix(self, mask):
        M = self.M
        if (mask >= 0.999).all():
            M()
            return
        k, u, st = M._now()
        L = M._layout(st if st is not None else M._ops[k].b)
        painter = Painter()
        M._brackets(L.box, L.bar)
        stx = st if st is not None else M._ops[k].b
        for i, j, c in stx.cells():
            art = M._art(c.value)
            if art is not None:
                painter.place(art, float(L.xs[j]), float(L.ys[i]), M.size, M._cell_color(c), 100 * mask[i, j],
                              tag=f"e{c.uid}")
        painter.flush()


def _det(a):
    """Exact determinant (Fractions where the entries are; Bareiss-free expansion by elimination)."""
    n = len(a)
    A = [list(r) for r in a]
    exact = all(isinstance(v, Fraction) for r in A for v in r)
    if not exact:
        return float(np.linalg.det(np.array(A, float)))
    det = Fraction(1)
    for c in range(n):
        p = next((r for r in range(c, n) if A[r][c] != 0), None)
        if p is None:
            return Fraction(0)
        if p != c:
            A[c], A[p] = A[p], A[c]
            det = -det
        det *= A[c][c]
        for r in range(c + 1, n):
            f = A[r][c] / A[c][c]
            A[r] = [x - f * y for x, y in zip(A[r], A[c])]
    return det
