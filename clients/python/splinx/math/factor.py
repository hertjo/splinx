r"""Matrix factorisations told geometrically, each factor played in turn as a map of the plane.

A factorisation says that a linear map is a sequence of simpler ones, and this module shows that sequence. The
eigendecomposition $A = P D P^{-1}$ is a change to the eigenbasis, a stretch along the axes and a change back;
the singular value decomposition $A = U \Sigma V^\top$ is a rotation, a stretch and a rotation. The equation is
written with its matrices, and each factor is played on a :class:`LinearMap` from right to left, the factor
acting lit. Matrices themselves are in :mod:`~splinx.math.matrices`, the plane in :mod:`~splinx.math.linalg`.

    L = sm.LinearMap(P)
    F = sm.SVD(L, [[2, 1], [1, 3]], 20, 40)          # the equation at (x, middle y), the unit circle and its ellipse
    sx.add(L, F)
    for s in F.steps():                               # V transposed, then Sigma, then U
        sx.play(s, duration=1.8)
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Together, Value
from ._numbers import as_fraction
from ._typeset import Painter, tex_art
from .linalg import LinearMap, MatrixPath, MatrixTo, eigen2, vector
from .matrices import Matrix, _smooth, _win
from .theme import T

__all__ = ["Factorization", "EigenDecomposition", "SVD"]


def _nice_columns(V):
    r"""Eigenvector columns scaled for reading: the largest entry $\pm 1$, then integers when the ratios are small
    fractions."""
    V = np.array(V, float)
    for j in range(V.shape[1]):
        v = V[:, j]
        k = np.argmax(np.abs(v))
        v = v / v[k]
        fr = [as_fraction(x, 12, 1e-9) for x in v]
        if all(f is not None for f in fr):
            from math import lcm
            den = 1
            for f in fr:
                den = lcm(den, f.denominator)
            v = np.array([float(f * den) for f in fr])
        V[:, j] = v
    return V


class Factorization:
    r"""A matrix factorisation written as an equation and played factor by factor on a linear map.

    The equation $A = F_1 F_2 \cdots F_k$ is written at (x, middle y): $A$, then each factor as a :class:`Matrix`
    with its name under it. It is played on the :class:`LinearMap` ``L`` from the right: ``steps()`` gives one
    animation per factor (``L.apply`` of $F_i$ along the path ``modes[i]``, that factor boxed). ``factors`` is a list of
    (name as LaTeX, matrix)."""

    def __init__(self, L: LinearMap, A, factors, x: float, y: float, size: float = 13.0, name: str = "A",
                 modes=None, show_a: bool = True):
        self.L, self.A = L, np.asarray(A, float)
        self.factors = [(n, np.asarray(F, float)) for n, F in factors]
        self.modes = modes or ["auto"] * len(self.factors)
        self.size, self.name = size, name
        self.stage = Value(0.0)
        t = T()
        cx = float(x)
        self.mats = []
        if show_a:
            self.Am = Matrix(self.A, cx, y, size, digits=2)
            cx = self.Am.bbox()[2]
        else:
            self.Am = None
        self.eq_x = cx + size * 0.95
        cx = self.eq_x + size * 0.95
        for n, F in self.factors:
            M = Matrix(F, cx, y, size, digits=2)
            self.mats.append(M)
            cx = M.bbox()[2] + size * 0.25
        self.y = y
        self.__name__ = type(self).__name__

    def steps(self, ease=None) -> list:
        """The factors applied right to left (the rightmost acts first), each lit while it acts."""
        k = len(self.factors)
        out = []
        for q, idx in enumerate(range(k - 1, -1, -1)):
            name, F = self.factors[idx]
            out.append(Together(self.L.apply(F, self.modes[idx]), self.stage.to(q + 1), ease=ease,
                                label=name.replace("$", "")))
        return out

    def _active(self):
        """(index of the factor acting now, how lit it is)."""
        s = float(self.stage())
        k = len(self.factors)
        if s <= 0:
            return None, 0.0
        q = min(k - 1, int(np.floor(s - 1e-9)))
        u = s - q
        lit = _smooth(_win(u, 0.0, 0.2)) * (1 - _smooth(_win(u, 0.97, 1.0))) if s < k else 0.0
        return k - 1 - q, lit

    def overlay(self, M):
        """Geometry drawn over the plane for the matrix now (subclasses)."""

    def __call__(self):
        t = T()
        M = self.L.matrix()
        self.overlay(M)
        idx, lit = self._active()
        p = Painter()
        first = (self.Am or self.mats[0]).bbox()
        last = self.mats[-1].bbox()
        pad = self.size * 0.5
        _draw.rect(first[0] - pad, min(first[1], last[1]) - pad, last[2] - first[0] + 2 * pad,
                   max(first[3], last[3]) - min(first[1], last[1]) + self.size * 1.3 + 2 * pad, radius=6, fill=t.bg,
                   stroke=None, opacity=80)
        if self.Am is not None:
            self.Am()
            x0, y0, x1, y1 = self.Am.bbox()
            p.place(tex_art(self.name), (x0 + x1) / 2, y1 + self.size * 1.05, self.size * 0.8, t.soft)
        p.place(tex_art("="), self.eq_x, self.y + self.size * 0.25, self.size, t.ink)
        for q, ((name, _), Mq) in enumerate(zip(self.factors, self.mats)):
            x0, y0, x1, y1 = Mq.bbox()
            if q == idx and lit > 0.01:
                _draw.rect(x0 - 3, y0 - 3, x1 - x0 + 6, y1 - y0 + 6, radius=5, fill=t.sky, stroke=None, opacity=14 * lit)
                _draw.rect(x0 - 3, y0 - 3, x1 - x0 + 6, y1 - y0 + 6, radius=5, fill=None, stroke=t.sky, width=1.3,
                           opacity=100 * lit)
            Mq()
            from ..anim.morphs import lerp_color
            p.place(tex_art(name), (x0 + x1) / 2, y1 + self.size * 1.05, self.size * 0.8,
                    lerp_color(t.soft, t.sky, lit if q == idx else 0.0))
        p.flush()


class EigenDecomposition(Factorization):
    """The eigendecomposition of a 2×2 matrix with two real eigenvalues, played as change of basis, stretch and change
    back.

    It writes $A = P D P^{-1}$: the columns of $P$ are the eigenvectors (scaled to read well), $D$ holds the
    eigenvalues. Played: $P^{-1}$ (the eigenvectors go to the axes), $D$ (stretch along the axes), $P$ (back); the
    eigenvectors are drawn as they move (lilac)."""

    def __init__(self, L, A, x, y, size: float = 13.0, **kw):
        A = np.asarray(A, float)
        e = eigen2(A)
        if e.kind not in ("distinct", "scalar"):
            raise ValueError(f"no real eigenbasis: the matrix is {e.kind}")
        Pm = _nice_columns(np.column_stack(e.vectors)) if e.kind == "distinct" else np.eye(2)
        lam = np.real(np.array(e.values, float))
        Pinv = np.linalg.inv(Pm)
        self.P, self.D, self.Pinv = Pm, np.diag(lam), Pinv
        super().__init__(L, A, [("P", Pm), ("D", np.diag(lam)), ("P^{-1}", Pinv)], x, y, size,
                         modes=["auto", "linear", "auto"], **kw)

    def overlay(self, M):
        t = T()
        O = self.L.pt(np.zeros(2))
        for j in range(2):
            v = self.P[:, j] / np.linalg.norm(self.P[:, j])
            # where the eigenvector is now: the plane's matrix maps the starting plane
            vector(O, self.L.pt(M @ v), t.lilac, 2.2, 8)


class _StretchThenMirror:
    r"""The applied matrix of a signed $\Sigma = \operatorname{diag}(\sigma_1, -\sigma_2)$: the plain stretch
    $\operatorname{diag}(\sigma_1, \sigma_2)$ grows from $I$ over the first ``STRETCH`` of the play, then at ``CUT``
    the plane is mirrored across the $\sigma_1$ axis in one step (orientation can't reverse continuously without
    passing $\det = 0$; a cut skips the flat moment)."""

    STRETCH, CUT = 0.75, 0.86

    def __init__(self, S):
        self.D = np.abs(np.asarray(S, float))
        self.S = np.asarray(S, float)
        self.grow = MatrixPath(self.D, "linear")

    def __call__(self, u):
        if u >= self.CUT:
            return self.S.copy()
        return self.grow(min(1.0, u / self.STRETCH))


class SVD(Factorization):
    r"""The singular value decomposition of a 2×2 matrix, played as rotate, stretch and rotate.

    It writes $A = U \Sigma V^\top$, with $V$ a rotation, and $U$ a rotation too when $\det A > 0$. $V^\top$ turns
    the right singular vectors onto the axes, $\Sigma$ stretches along them and $U$ turns the result into place. The
    unit circle and its image (an ellipse with semi-axes $\sigma_1$, $\sigma_2$) are drawn as the plane moves.

    When $\det A < 0$ a reflection has to go somewhere. With ``signed=False`` (the default, the textbook SVD),
    $\Sigma \ge 0$ and $U$ is a reflection; its step (polar path) folds the plane across a line, which passes
    through a flat plane half way. With ``signed=True``, $U$ stays a rotation and
    $\Sigma = \operatorname{diag}(\sigma_1, -\sigma_2)$ carries the reflection; its step stretches along the axes,
    then mirrors the plane across the $\sigma_1$ axis in one cut at a lit mirror line, so no step passes through a
    flat plane (for $\det A \ge 0$ nothing changes)."""

    def __init__(self, L, A, x, y, size: float = 13.0, circle: bool = True, signed: bool = False, **kw):
        A = np.asarray(A, float)
        U, s, Vt = np.linalg.svd(A)
        if np.linalg.det(Vt) < 0:  # make V a rotation (flip one singular pair)
            Vt[1] *= -1
            U[:, 1] *= -1
        S = np.diag(s)
        self.signed = bool(signed and np.linalg.det(U) < 0)
        if self.signed:  # the reflection moves from U into Σ's last entry
            U[:, -1] *= -1
            S[-1, -1] *= -1
        self.U, self.S, self.Vt = U, S, Vt
        self.circle = circle
        super().__init__(L, A, [("U", U), (r"\Sigma", S), (r"V^{\mathsf T}", Vt)], x, y, size,
                         modes=["polar", "linear", "polar"], **kw)

    def steps(self, ease=None) -> list:
        out = super().steps(ease)
        if self.signed:
            sigma = out[1].anims[0]  # Vᵀ, Σ, U: Σ's step stretches, then mirrors
            sigma._applied = _StretchThenMirror(self.S)
        return out

    def _mirror_level(self) -> float:
        """How lit the mirror line is now (around the cut of a signed Σ's step)."""
        if not self.signed:
            return 0.0
        u = float(self.stage()) - 1.0
        if not 0.0 < u < 1.0:
            return 0.0
        c = _StretchThenMirror.CUT
        return _smooth(_win(u, c - 0.12, c - 0.02)) * (1 - _smooth(_win(u, c + 0.04, 1.0)))

    def overlay(self, M):
        t = T()
        if self.circle:
            a = np.linspace(0, 2 * np.pi, 97)
            C = np.c_[np.cos(a), np.sin(a)]
            _draw.poly(self.L.pt(C @ M.T), True, fill=t.lilac, stroke=None, opacity=8)
            _draw.poly(self.L.pt(C @ M.T), True, fill=None, stroke=t.lilac, width=1.4, opacity=90)
        lvl = self._mirror_level()
        if lvl > 0.01:  # the σ₁ axis the plane is mirrored across
            P, o = self.L.P, self.L.origin
            a, b = self.L.pt(np.array([P.xa - o[0], 0.0])), self.L.pt(np.array([P.xb - o[0], 0.0]))
            _draw.line(float(a[0]), float(a[1]), float(b[0]), float(b[1]), stroke=t.lilac, width=2.2,
                       opacity=90 * lvl, dash=[6, 4])
        O = self.L.pt(np.zeros(2))
        V = self.Vt.T
        for j in range(2):
            vector(O, self.L.pt(M @ V[:, j]), t.lilac if j == 0 else t.soft, 1.8, 7)
