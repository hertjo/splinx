r"""Linear algebra in the plane, with grids bent by a matrix, smooth paths between matrices and a linear map shown
with its basis vectors, unit cell and determinant.

A $2 \times 2$ matrix is best understood by what it does to the plane, and this module draws exactly that. The
grid bends under the matrix without ever showing holes; the images of the basis vectors and of the unit cell
show the columns and the determinant; eigenlines, matrix–vector products and changes of basis are animated on
the same picture. Paths between matrices never collapse the plane when they don't have to. Matrices as arrays of
entries are in :mod:`~splinx.math.matrices`, factorisations in :mod:`~splinx.math.factor` and maps of space in
:mod:`~splinx.math.space3d`.

    P = sx.Plot(40, 15, 400, 240, (-5, 5), (-3, 3))
    L = sm.LinearMap(P)                         # the plane, the basis vectors (sky, violet), the unit cell, det readout
    sx.add(L)
    sx.play(L.to([[2, 1], [1, 1]]), duration=2) # along a MatrixPath ("auto": linear unless it would go singular,
                                                # shrink, or the move is a rotation, which turns rigidly)
    sx.play(L.apply([[0, -1], [1, 0]]))         # composed with what is there
    sm.MatrixPath([[0, -1], [1, 0]], "polar")(0.5)   # the matrix half way

The grid covers the preimage of the window (``LinearPlane``): lines are mapped by one matmul and clipped in numpy,
so a matrix that shrinks the plane brings more lines in instead of leaving the window empty.
"""
from __future__ import annotations

from dataclasses import dataclass

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Animation, Value
from ._glyphs import label as _label
from .sampling import clip_segments
from .theme import T

__all__ = ["MatrixPath", "LinearPlane", "LinearMap", "Eigen2", "eigen2", "EigenProbe", "MatVec", "ChangeOfBasis"]


# ---------------------------------------------------------------- small dense matrix functions (numpy only)
def expm(X) -> np.ndarray:
    """Compute the exponential of a small square matrix.

    Returns $e^M$ by scaling and squaring, with a Taylor series of 18 terms."""
    X = np.asarray(X, float)
    n = len(X)
    nrm = np.abs(X).sum(1).max() if X.size else 0.0
    s = max(0, int(np.ceil(np.log2(nrm))) + 1) if nrm > 0.5 else 0
    A = X / (2 ** s)
    E, term = np.eye(n), np.eye(n)
    for k in range(1, 19):
        term = term @ A / k
        E = E + term
    for _ in range(s):
        E = E @ E
    return E


def _sqrtm(A, iters: int = 60) -> np.ndarray:
    """Principal square root (Denman–Beavers); raises when it doesn't converge."""
    Y, Z = A.astype(float), np.eye(len(A))
    for _ in range(iters):
        Yi, Zi = np.linalg.inv(Y), np.linalg.inv(Z)
        Yn, Zn = 0.5 * (Y + Zi), 0.5 * (Z + Yi)
        if np.abs(Yn - Y).max() < 1e-14 * max(1.0, np.abs(Y).max()):
            return Yn
        Y, Z = Yn, Zn
    if not np.isfinite(Y).all():
        raise np.linalg.LinAlgError("no square root")
    return Y


def logm(A) -> np.ndarray:
    r"""Compute the principal logarithm of a small square matrix.

    $M$ must have no eigenvalues on $(-\infty, 0]$; the logarithm is found by inverse scaling and squaring. Raises
    ``LinAlgError`` otherwise."""
    A = np.asarray(A, float)
    n = len(A)
    w = np.linalg.eigvals(A)
    if np.any((np.abs(w.imag) < 1e-12) & (w.real <= 1e-14)):
        raise np.linalg.LinAlgError("eigenvalue on the closed negative real axis: no real logarithm")
    X, k = A.copy(), 0
    while np.abs(X - np.eye(n)).max() > 0.2 and k < 50:
        X = _sqrtm(X)
        k += 1
    E = X - np.eye(n)
    L, P = np.zeros_like(E), np.eye(n)
    for m in range(1, 30):
        P = P @ E
        L = L + ((-1) ** (m + 1)) * P / m
    return L * (2 ** k)


def polar(M):
    """Compute the polar decomposition of a matrix into a rotation-or-reflection and a symmetric stretch.

    Returns ``(R, S)`` with $M = R S$, $R$ orthogonal and $S$ symmetric positive semi-definite (from the SVD)."""
    U, s, Vt = np.linalg.svd(np.asarray(M, float))
    return U @ Vt, Vt.T @ np.diag(s) @ Vt


def _rotation_log(R) -> np.ndarray:
    r"""The skew-symmetric $K$ with $e^K = R$ for a rotation $R$ ($2 \times 2$ or $3 \times 3$)."""
    n = len(R)
    if n == 2:
        th = np.arctan2(R[1, 0], R[0, 0])
        return np.array([[0.0, -th], [th, 0.0]])
    if n == 3:
        c = np.clip((np.trace(R) - 1) / 2, -1.0, 1.0)
        th = np.arccos(c)
        if th < 1e-9:
            return 0.5 * (R - R.T)
        if np.pi - th < 1e-6:
            B = (R + np.eye(3)) / 2
            ax = B[:, int(np.argmax(np.diag(B)))]
            ax = ax / np.linalg.norm(ax)
        else:
            ax = np.array([R[2, 1] - R[1, 2], R[0, 2] - R[2, 0], R[1, 0] - R[0, 1]]) / (2 * np.sin(th))
        K = np.array([[0, -ax[2], ax[1]], [ax[2], 0, -ax[0]], [-ax[1], ax[0], 0]])
        return th * K
    return logm(R)


def _as_numeric(M) -> np.ndarray:
    """A matrix from an array, a :class:`~splinx.anim.Value`, a Matrix (its values now) or a function."""
    if hasattr(M, "numeric"):
        return np.asarray(M.numeric(), float)
    if isinstance(M, Value):
        return np.asarray(M(), float)
    if callable(M):
        return np.asarray(M(), float)
    return np.asarray(M, float)


# ---------------------------------------------------------------- matrix paths
class MatrixPath:
    r"""A path of matrices from a start to an end, chosen so the plane does not collapse when it need not.

    The path runs from ``start`` (default the identity, written $A$ below) to ``M``, and is called with
    $t \in [0, 1]$. ``mode``:

    - ``"linear"``: $(1 - t)A + tM$; every eigenvector shared by $A$ and $M$ stays put;
    - ``"polar"``: with $M = R S$, the rotation turns by angle while the stretch $S$ blends; never singular when both
      ends have $\det > 0$;
    - ``"exp"``: $A \exp\bigl(t \log(A^{-1} M)\bigr)$, a one-parameter group (for example a rotation turning evenly);
    - ``"auto"`` (the default): exp when $A^{-1} M$ is a rotation (orthogonal with determinant $+1$: it turns rigidly
      instead of shrinking half way); else linear when it stays invertible all the way and doesn't shrink the plane
      on the way ($\det^{1/n}$ never more than ``SHRINK`` below its straight blend between the ends); else polar
      (which never shrinks below that blend), and ``path.note`` then says why. Shears, stretches and the like stay
      linear.

    An explicit mode always wins: a linear path through a singular matrix is allowed (the plane flattens and
    unfolds), and a linear quarter turn shrinks half way. Ends of opposite orientation must pass through $\det = 0$
    whatever the mode."""

    MODES = ("auto", "linear", "polar", "exp")
    SHRINK = 0.05  # how far "auto" lets the straight path's det^(1/n) sag below the blend of the ends

    def __init__(self, M, mode: str = "auto", start=None):
        if mode not in self.MODES:
            raise ValueError(f"mode: one of {', '.join(self.MODES)}")
        self.B = np.asarray(M, float)
        n = self.B.shape[0]
        if self.B.shape != (n, n):
            raise ValueError("a square matrix")
        self.A = np.eye(n) if start is None else np.asarray(start, float)
        self.n, self.requested, self.note = n, mode, ""
        self._L = None
        if mode == "auto":
            K = self._relative_rotation()
            if K is not None:
                mode, self._L = "exp", K
                self.note = "start⁻¹·M is a rotation: it turns rigidly (exp path)"
            elif not self._linear_ok():
                mode = "polar"
                self.note = "the straight path would pass through a singular matrix: polar path instead"
            elif self._linear_shrinks():
                mode = "polar"
                self.note = "the straight path would shrink the plane on the way: polar path instead"
            else:
                mode = "linear"
        if mode == "exp" and self._L is None:
            try:
                self._L = logm(np.linalg.solve(self.A, self.B))
                if not np.isfinite(self._L).all():
                    raise np.linalg.LinAlgError
            except np.linalg.LinAlgError:
                mode = "polar"
                self.note = "start⁻¹·M has no real logarithm: polar path instead"
        if mode == "polar":
            self._polar_setup()
        self.mode = mode

    def _linear_ok(self) -> bool:
        r"""True when $\det((1 - t)A + tB)$ keeps away from 0 for $t \in (0, 1)$ (a singular end is fine)."""
        ts = np.linspace(0, 1, 257)[1:-1]
        Ms = self.A[None] * (1 - ts)[:, None, None] + self.B[None] * ts[:, None, None]
        d = np.linalg.det(Ms)
        d0, d1 = np.linalg.det(self.A), np.linalg.det(self.B)
        scale = max(abs(d0), abs(d1), 1e-300)
        if abs(d1) < 1e-12 * max(1.0, np.abs(self.B).max() ** self.n):
            # a singular target: the straight path reaches it only at the end (det keeps one sign before)
            return bool(np.all(np.sign(d[:-1]) == np.sign(d0)) or d0 == 0)
        return bool(np.all(np.sign(d) == np.sign(d0)) and np.sign(d1) == np.sign(d0) and np.abs(d).min() > 1e-9 * scale)

    def _relative_rotation(self):
        r"""$\log(A^{-1} M)$ (skew-symmetric) when $A^{-1} M$ is a rotation other than the identity, else None."""
        try:
            D = np.linalg.solve(self.A, self.B)
        except np.linalg.LinAlgError:
            return None
        if not np.isfinite(D).all() or np.abs(D - np.eye(self.n)).max() < 1e-9:
            return None
        if np.abs(D.T @ D - np.eye(self.n)).max() > 1e-9 or np.linalg.det(D) <= 0:
            return None
        return _rotation_log(D)

    def _linear_shrinks(self) -> bool:
        r"""True when $\det((1 - t)A + tB)^{1/n}$ sags more than ``SHRINK`` below the straight blend of the ends' (a
        rotation-scaling shrinking half way); never for a singular end."""
        d0, d1 = abs(np.linalg.det(self.A)), abs(np.linalg.det(self.B))
        if min(d0, d1) < 1e-12:
            return False
        ts = np.linspace(0, 1, 65)[1:-1]
        Ms = self.A[None] * (1 - ts)[:, None, None] + self.B[None] * ts[:, None, None]
        r = np.abs(np.linalg.det(Ms)) ** (1.0 / self.n)
        chord = (1 - ts) * d0 ** (1.0 / self.n) + ts * d1 ** (1.0 / self.n)
        return bool(np.any(r < (1 - self.SHRINK) * chord))

    def _polar_setup(self):
        RA, SA = polar(self.A)
        RB, SB = polar(self.B)
        O = RA.T @ RB
        self._RA, self._SA, self._SB = RA, SA, SB
        self._flip = None
        if np.linalg.det(O) < 0:
            # an improper turn: a reflection along u (eigenvalue −1 of O) shrinks through 0, the rest rotates
            w, V = np.linalg.eig(O)
            u = np.real(V[:, int(np.argmin(np.abs(w + 1)))])
            u = u / np.linalg.norm(u)
            H = np.eye(self.n) - 2 * np.outer(u, u)
            self._flip = u
            O = O @ H
        self._K = _rotation_log(O)

    def __call__(self, t: float) -> np.ndarray:
        t = float(t)
        if t <= 0:
            return self.A.copy()
        if t >= 1:
            return self.B.copy()
        if self.mode == "linear":
            return self.A + (self.B - self.A) * t
        if self.mode == "exp":
            return self.A @ expm(self._L * t)
        R = self._RA @ expm(self._K * t)
        if self._flip is not None:
            R = R @ (np.eye(self.n) - 2 * t * np.outer(self._flip, self._flip))
        return R @ (self._SA + (self._SB - self._SA) * t)


class MatrixTo(Animation):
    r"""A matrix value that moves along a matrix path to a target when played.

    It is a :class:`~splinx.anim.Value` moving along a :class:`MatrixPath` from what it is when the play starts to
    ``target``. With ``compose=True`` the applied matrix grows from $I$ to ``target`` along its path while the plane
    keeps what was there: the value is $\gamma(u) \cdot A_0$, with $\gamma$ the path and $A_0$ the start."""

    def __init__(self, v: Value, target, mode: str = "auto", compose: bool = False, ease=None, label=None):
        self.v, self.target, self.mode, self.compose, self.ease = v, np.asarray(target, float), mode, compose, ease
        self._label = label
        self._paths: dict = {}
        self._applied = MatrixPath(self.target, mode) if compose else None

    @property
    def label(self) -> str:
        return self._label or ("apply" if self.compose else "matrix")

    def path(self, start) -> MatrixPath:
        start = np.asarray(start, float)
        key = start.tobytes()
        p = self._paths.get(key)
        if p is None:
            if len(self._paths) > 64:
                self._paths.clear()
            p = self._paths[key] = MatrixPath(self.target, self.mode, start)
        return p

    def update(self, u):
        if self.compose:
            self.v._now = self._applied(u) @ np.asarray(self.v._now, float)
        else:
            self.v._now = self.path(self.v._now)(u)

    def draw(self, u):
        pass


# ---------------------------------------------------------------- eigen
@dataclass(frozen=True)
class Eigen2:
    r"""The eigenvalues and eigenlines of a 2×2 matrix with their classification, as found by :func:`eigen2`.

    ``kind``:

    - ``"distinct"``: two real eigenvalues, two eigenlines;
    - ``"defective"``: one repeated eigenvalue, one eigenline (a shear);
    - ``"scalar"``: $M = \lambda I$, every line an eigenline;
    - ``"complex"``: $\lambda = r e^{\pm i\theta}$, no real eigenline (a rotation-scaling).

    ``values`` are $(\lambda_1, \lambda_2)$, complex for ``"complex"``; ``vectors`` are unit eigenvectors ($n \times 2$,
    one per eigenline; empty for complex, the basis for scalar); ``r`` and ``theta`` are the modulus and angle of the
    complex pair (0 otherwise)."""

    kind: str
    values: tuple
    vectors: np.ndarray
    r: float = 0.0
    theta: float = 0.0

    @property
    def lines(self) -> list:
        r"""A list of (eigenvalue $\lambda$, unit vector) pairs, one for each real eigenline (none for complex; none for
        scalar: every line is one)."""
        if self.kind in ("complex", "scalar"):
            return []
        if self.kind == "defective":
            return [(float(np.real(self.values[0])), self.vectors[0])]
        return [(float(np.real(v)), e) for v, e in zip(self.values, self.vectors)]


def _kernel_dir(B, scale):
    r"""A unit vector $v$ with $Bv \approx 0$ for a rank-1 (or 0) $2 \times 2$ matrix $B$."""
    rows = B[np.argmax(np.abs(B).sum(1))]
    if np.abs(rows).max() <= 1e-12 * scale:
        return np.array([1.0, 0.0])
    v = np.array([-rows[1], rows[0]])
    v = v / np.linalg.norm(v)
    return v if (v[0] > 1e-12 or (abs(v[0]) <= 1e-12 and v[1] > 0)) else -v


def eigen2(M, tol: float = 1e-9) -> Eigen2:
    r"""Find and classify the eigenvalues and eigenlines of a 2×2 matrix.

    The classification (see :class:`Eigen2`) comes from the characteristic polynomial
    $\lambda^2 - (\operatorname{tr} M)\,\lambda + \det M$, with a tolerance relative to the matrix's size."""
    M = np.asarray(M, float)
    if M.shape != (2, 2):
        raise ValueError("eigen2 takes a 2×2 matrix")
    scale = max(1.0, float(np.abs(M).max()))
    tr, det = float(M[0, 0] + M[1, 1]), float(np.linalg.det(M))
    disc = tr * tr - 4 * det
    eps = tol * scale * scale
    if disc > eps:
        q = np.sqrt(disc)
        l1, l2 = (tr + q) / 2, (tr - q) / 2
        vs = np.array([_kernel_dir(M - l * np.eye(2), scale) for l in (l1, l2)])
        return Eigen2("distinct", (l1, l2), vs)
    if disc < -eps:
        re, im = tr / 2, np.sqrt(-disc) / 2
        return Eigen2("complex", (complex(re, im), complex(re, -im)), np.zeros((0, 2)), float(np.hypot(re, im)),
                      float(np.arctan2(im, re)))
    lam = tr / 2
    B = M - lam * np.eye(2)
    if np.abs(B).max() <= np.sqrt(tol) * scale:
        return Eigen2("scalar", (lam, lam), np.eye(2))
    return Eigen2("defective", (lam, lam), np.array([_kernel_dir(B, scale)]))


class EigenProbe:
    r"""A ring of unit vectors and their images under a matrix, with eigenvectors lit, as a drawing function.

    It draws ``n`` unit vectors $v$ (faint) and their images $Mv$ under a :class:`LinearMap` ``L`` (or a matrix source
    on a Plot: ``EigenProbe(P, M=…)``). An image that stays on the line of its $v$ (an eigenvector: $Mv = \lambda v$)
    glows sky when $\lambda > 0$ and violet when $\lambda < 0$; the rest are soft. ``r`` is the ring's radius in data
    units; ``ring`` draws the vectors $v$ too."""

    def __init__(self, L, M=None, n: int = 24, r: float = 1.0, ring: bool = True, width: float = 1.3,
                 head: float = 5.5, tol_deg: float = 1.5, fade_deg: float = 12.0):
        if isinstance(L, LinearMap):
            self.L, self.P, self.src = L, L.P, L
        else:
            self.L, self.P, self.src = None, L, M
        self.n, self.r, self.ring, self.width, self.head = n, float(r), ring, width, head
        self.tol, self.fade = np.radians(tol_deg), np.radians(fade_deg)
        a = np.arange(n) / n * 2 * np.pi
        self.V = np.c_[np.cos(a), np.sin(a)] * self.r
        self.__name__ = "EigenProbe"

    def matrix(self):
        return self.src.matrix() if isinstance(self.src, LinearMap) else _as_numeric(self.src)

    def _pt(self, v):
        if self.L is not None:
            return self.L.pt(v)
        return np.stack([self.P.X(v[..., 0]), self.P.Y(v[..., 1])], -1)

    def alignment(self, M=None):
        r"""For each probe: (how far off its line $Mv$ points, in radians from the line; the sign of $Mv \cdot v$)."""
        M = self.matrix() if M is None else np.asarray(M, float)
        W = self.V @ M.T
        cross = self.V[:, 0] * W[:, 1] - self.V[:, 1] * W[:, 0]
        dot = (self.V * W).sum(1)
        ang = np.arctan2(np.abs(cross), np.abs(dot))
        return ang, np.sign(dot)

    def __call__(self):
        t = T()
        M = self.matrix()
        W = self.V @ M.T
        ang, sign = self.alignment(M)
        O = self._pt(np.zeros(2))
        if self.ring:
            vectors(O, self._pt(self.V), t.soft, self.width * 0.6, self.head * 0.7, opacity=30)
        # buckets by closeness to the line: a few paths whatever n is
        k = np.clip((ang - self.tol) / max(self.fade - self.tol, 1e-9), 0, 1)
        level = np.round((1 - k) * 4).astype(int)  # 4: on the line … 0: far off
        tips = self._pt(W)
        for lv in range(5):
            for sg, col in ((1, t.pos), (-1, t.neg)):
                m = (level == lv) & ((sign >= 0) if sg > 0 else (sign < 0))
                if not m.any():
                    continue
                if lv == 0:
                    vectors(O, tips[m], t.soft, self.width, self.head, opacity=55)
                    continue
                from ..anim.morphs import lerp_color
                c = lerp_color(t.soft, col, lv / 4)
                if lv == 4:
                    vectors(O, tips[m], col, self.width * 3.2, self.head * 1.4, opacity=30)
                vectors(O, tips[m], c, self.width * (1 + 0.25 * lv), self.head)


# ---------------------------------------------------------------- drawing helpers
def _segments(S, **look):
    """Many straight segments (n×2×2, pt) as one path: the text formatted in one go."""
    S = np.asarray(S, float).reshape(-1, 2, 2)
    if not len(S):
        return None
    from .. import check as _check
    ap = _draw._look(**look)
    lo, hi = S.reshape(-1, 2).min(0), S.reshape(-1, 2).max(0)
    w = (ap.get("width") or 0) / 2
    _check.add(_check.Item("line", (lo[0] - w, lo[1] - w, hi[0] + w, hi[1] + w), _draw._origin(), pieces=list(S)))
    d = ("M%.2f,%.2f L%.2f,%.2f " * len(S)) % tuple(S.ravel().tolist())
    return _draw.session().queue("path.create", d=d[:-1], closed=False, appearance=ap)


def vector(o, tip, color, width: float = 1.8, head: float = 7.0, opacity=None):
    """Draw an arrow between two page points whose head shrinks with it, so a short vector stays an arrow.

    The arrow runs from ``o`` to ``tip`` (pt)."""
    o, tip = np.asarray(o, float), np.asarray(tip, float)
    L = float(np.hypot(*(tip - o)))
    if L < 1e-6:
        return
    h = min(head, 0.45 * L)
    d = (tip - o) / L
    n = np.array([-d[1], d[0]])
    extra = {} if opacity is None else {"opacity": opacity}
    _draw.poly([o, tip - d * h * 0.7], stroke=color, width=width, fill=None, cap="butt", **extra)
    _draw.poly([tip, tip - d * h + n * h * 0.42, tip - d * h - n * h * 0.42], True, fill=color, stroke=None, **extra)


def vectors(O, tips, color, width: float = 1.4, head: float = 6.0, opacity=None):
    r"""Draw many arrows in one colour as two paths, one for the shafts and one for the heads.

    ``O`` and ``tips`` are $n \times 2$ arrays in pt."""
    O = np.broadcast_to(np.asarray(O, float), np.shape(tips)).reshape(-1, 2)
    tips = np.asarray(tips, float).reshape(-1, 2)
    d = tips - O
    L = np.hypot(d[:, 0], d[:, 1])
    ok = L > 1e-6
    if not ok.any():
        return
    O, tips, d, L = O[ok], tips[ok], d[ok], L[ok]
    u = d / L[:, None]
    n = np.c_[-u[:, 1], u[:, 0]]
    h = np.minimum(head, 0.45 * L)[:, None]
    extra = {} if opacity is None else {"opacity": opacity}
    _segments(np.stack([O, tips - u * h * 0.7], 1), stroke=color, width=width, fill=None, cap="butt", **extra)
    tri = np.stack([tips, tips - u * h + n * h * 0.42, tips - u * h - n * h * 0.42], 1)
    d_ = ("M%.2f,%.2f L%.2f,%.2f L%.2f,%.2f Z " * len(tri)) % tuple(tri.ravel().tolist())
    ap = {"fill": color, "stroke": None, **extra}
    from .. import check as _check
    lo, hi = tri.reshape(-1, 2).min(0), tri.reshape(-1, 2).max(0)
    _check.add(_check.Item("shape", (lo[0], lo[1], hi[0], hi[1]), _draw._origin()))
    _draw.session().queue("path.create", d=d_[:-1], closed=True, appearance=ap)


def _to_pt(P):
    """The affine data → pt of a Plot as (scale x, scale y, offset x, offset y)."""
    kx = P.w / (P.xb - P.xa)
    ky = -P.h / (P.yb - P.ya)
    return kx, ky, P.x0 - P.xa * kx, P.y0 + P.h - P.ya * ky


# ---------------------------------------------------------------- the plane
class LinearPlane:
    """A grid of the plane seen through a matrix, with no holes and no crowding, as a drawing function.

    The plane of ``P`` (a :class:`~splinx.draw.Plot`) is seen through the matrix ``M`` (an array, a Value, a Matrix
    or a function giving one; default the identity). Lines are drawn every ``step`` (major) with ``minor``
    subdivisions, with the two axes; each class is one path, clipped to the window.

    The lines drawn are exactly those whose images cross the window (the preimage of the window is covered). Where a
    family's images crowd closer than ``min_gap`` pt (a nearly singular matrix) its minor lines go and it thins by
    powers of two, and it never has more than ``cap`` lines. Lines on their way out fade with the spacing
    (``fade=True``) instead of vanishing in steps: the next finer level is drawn with an opacity rising from 0 where it
    would go to 1 where it becomes the level kept, so the density changes smoothly as the matrix nears singular."""

    def __init__(self, P, M=None, step: float = 1.0, minor: int = 2, width: float = 0.9, minor_width: float = 0.5,
                 axes: bool = True, color: str | None = None, minor_color: str | None = None,
                 axis_color: str | None = None, cap: int = 240, opacity=None, origin=(0.0, 0.0),
                 min_gap: float = 6.0, fade: bool = True):
        self.P, self.M, self.step, self.minor, self.min_gap = P, M, float(step), int(minor), float(min_gap)
        self.fade = fade
        self.width, self.minor_width, self.axes, self.cap, self.opacity = width, minor_width, axes, cap, opacity
        self.color, self.minor_color, self.axis_color = color, minor_color, axis_color
        self.origin = np.asarray(origin, float)
        self.__name__ = "LinearPlane"

    def matrix(self) -> np.ndarray:
        return np.eye(2) if self.M is None else _as_numeric(self.M)

    def lines(self, M=None) -> dict:
        """The segments (pt, shape (n, 2, 2)) of each class under ``M``: ``{"minor", "major", "axes"}``, and under
        ``"fade"`` the lines fading in or out, as a list of (class, opacity from 0 to 1, segments)."""
        M = self.matrix() if M is None else np.asarray(M, float)
        P = self.P
        box = (P.xa, P.ya, P.xb, P.yb)
        corners = np.array([[P.xa, P.ya], [P.xb, P.ya], [P.xb, P.yb], [P.xa, P.yb]]) - self.origin
        R = float(np.abs(corners).max()) * 1.5
        try:
            Minv = np.linalg.inv(M)
            ok = np.isfinite(Minv).all() and np.abs(Minv).max() < 1e6
        except np.linalg.LinAlgError:
            ok = False
        if ok:
            pre = corners @ Minv.T
            lo, hi = pre.min(0), pre.max(0)
        else:
            # (nearly) singular: everything the window could show lies within a large disc; capped below
            s = np.linalg.svd(M, compute_uv=False)
            big = R / max(s[-1], s[0] * 1e-3, 1e-9)
            lo, hi = np.array([-big, -big]), np.array([big, big])
        out = {"minor": [], "major": [], "axes": []}
        fading = []
        mn = max(1, self.minor)
        sub = self.step / mn
        kx, ky, ox, oy = _to_pt(P)
        ptk = 0.5 * (abs(kx) + abs(ky))
        detM = abs(float(np.linalg.det(M)))
        for fam in (0, 1):  # fam 0: lines x = c (running along y); fam 1: lines y = c
            o = 1 - fam
            # how far apart neighbouring lines land (pt): a crowded family drops its minor lines, then thins
            along = float(np.hypot(*M[:, o]))
            gap = (detM / along if along > 1e-12 else 0.0) * ptk * sub
            stride = 1
            if mn > 1 and gap < self.min_gap:
                stride = mn
            while stride * gap < self.min_gap * 0.75 and stride < 1 << 20:
                stride *= 2
            a, b = lo[fam], hi[fam]
            k0, k1 = int(np.floor(a / sub)), int(np.ceil(b / sub))
            k0, k1 = k0 - k0 % stride, k1 + (-k1) % stride
            n_lines = (k1 - k0) // stride + 1
            capped = False
            while n_lines > self.cap:
                stride *= 2
                capped = True
                k0, k1 = k0 - k0 % stride, k1 + (-k1) % stride
                n_lines = (k1 - k0) // stride + 1
            # the next finer level fades: opacity 0 where this stride took over, 1 where the finer one would be kept
            fine, alpha = stride, 0.0
            if self.fade and stride > 1 and not capped:
                if mn > 1 and stride == mn:
                    fine, h, lo_g, hi_g = 1, gap, 0.75 * self.min_gap / mn, self.min_gap
                else:
                    fine = stride // 2
                    h, lo_g, hi_g = fine * gap, 0.375 * self.min_gap, 0.75 * self.min_gap
                a_ = min(1.0, max(0.0, (h - lo_g) / (hi_g - lo_g)))
                alpha = a_ * a_ * (3 - 2 * a_)
                if alpha < 0.02 or n_lines * (stride // fine) > 2 * self.cap:
                    fine, alpha = stride, 0.0
            ks = np.arange(k0, k1 + 1, fine)
            c = ks * sub
            s0, s1 = lo[o] - 1.0, hi[o] + 1.0
            A = np.zeros((len(c), 2))
            B = np.zeros((len(c), 2))
            A[:, fam], A[:, o] = c, s0
            B[:, fam], B[:, o] = c, s1
            A = A @ M.T + self.origin
            B = B @ M.T + self.origin
            keep, t0, t1 = clip_segments(A, B, box)
            d = B - A
            S = np.stack([A + t0[:, None] * d, A + t1[:, None] * d], 1)[keep]
            kk = ks[keep]
            long = np.hypot(*(S[:, 1] - S[:, 0]).T) > 1e-9
            S, kk = S[long], kk[long]
            is_axis = kk == 0
            is_major = (kk % max(1, self.minor) == 0) & ~is_axis
            is_minor = ~is_major & ~is_axis
            if not self.axes:
                is_major |= is_axis
                is_axis[:] = False
            out_now = kk % stride != 0 if fine != stride else np.zeros(len(kk), bool)
            for name, m in (("minor", is_minor), ("major", is_major), ("axes", is_axis)):
                if (m & ~out_now).any():
                    out[name].append(S[m & ~out_now])
                if (m & out_now).any():
                    fading.append((name, alpha, S[m & out_now]))
        res = {}
        for name, parts in out.items():
            if parts:
                S = np.concatenate(parts)
                S = S * np.array([kx, ky]) + np.array([ox, oy])
                res[name] = S
            else:
                res[name] = np.zeros((0, 2, 2))
        res["fade"] = [(name, a, S * np.array([kx, ky]) + np.array([ox, oy])) for name, a, S in fading]
        return res

    def draw(self, M=None, opacity=None):
        t = T()
        L = self.lines(M)
        op = self.opacity if opacity is None else opacity
        extra = {} if op is None else {"opacity": op}
        look = {"minor": (self.minor_color or t.grid, self.minor_width), "major": (self.color or t.major, self.width),
                "axes": (self.axis_color or t.axis, self.width * 1.3)}
        for name, a, S in L["fade"]:  # under the lines that stay
            _segments(S, stroke=look[name][0], width=look[name][1], fill=None, opacity=(100.0 if op is None else op) * a)
        if self.minor > 1:
            _segments(L["minor"], stroke=look["minor"][0], width=look["minor"][1], fill=None, **extra)
        _segments(L["major"], stroke=look["major"][0], width=look["major"][1], fill=None, **extra)
        _segments(L["axes"], stroke=look["axes"][0], width=look["axes"][1], fill=None, **extra)

    def __call__(self):
        self.draw()


# ---------------------------------------------------------------- the linear map
class LinearMap:
    r"""The plane under a matrix with its basis vectors, unit cell and determinant, as a drawing function.

    On the plot ``P`` it draws the bent grid (:class:`LinearPlane`), a faint copy of the grid it came from
    (``ghost``), the images of $\hat\imath$ (sky) and $\hat\jmath$ (violet), the image of the unit cell filled sky when
    $\det M > 0$ and violet when $\det M < 0$ (``cell``), and a ``det`` readout (True: top left of the window, or a
    point).

    ``M`` drives it: a matrix (then ``L.to(A)``, ``L.apply(A)`` and ``L.reset()`` are animations moving it along a
    :class:`MatrixPath`), a :class:`~splinx.anim.Value`, or a Matrix of the pack (the map follows its entries as they
    animate; highlighting a column glows the matching basis vector).

    With ``live=True`` the plane is the document's own Linear Map effect (:func:`~splinx.math.live.linear_plane`):
    ``L.to(M, at=…, duration=…)`` and ``L.apply(M)`` then key its sequence on the Timeline instead of drawing frames,
    so the result stays editable and exports natively."""

    def __init__(self, P, M=None, mode: str = "auto", ghost: bool = True, basis: bool = True, cell: bool = True,
                 det=True, step: float = 1.0, minor: int = 2, labels: bool = True, size: float = 11.0,
                 plane: bool = True, origin=(0.0, 0.0), arrow_width: float = 2.0, eigen: bool = False,
                 eigen_labels: bool = True, readout=None, live: bool = False):
        self.P, self.mode = P, mode
        # live: the document's own Linear Map effect (splinx.math.live.linear_plane) instead of numpy drawing
        self.live = None
        if live:
            from .live import linear_plane
            M0 = np.eye(2) if M is None else _as_numeric(M)
            self.live = linear_plane(P, M0, path=mode, ghost=ghost, basis=basis, cell=cell, det=bool(det), grid=step,
                                     minor=minor, labels=labels, eigen=eigen, label_size=size, arrow_width=arrow_width)
        self.eigen_level = Value(1.0 if eigen else 0.0)
        self.eigen_labels, self.readout = eigen_labels, readout
        if M is None or not (hasattr(M, "numeric") or isinstance(M, Value) or callable(M)):
            self.value = Value(np.eye(2) if M is None else np.asarray(M, float))
            self.src = self.value
        else:
            self.value = M if isinstance(M, Value) else None
            self.src = M
        self.ghost, self.basis, self.cell, self.det, self.labels = ghost, basis, cell, det, labels
        self.size, self.show_plane, self.arrow_width = size, plane, arrow_width
        self.origin = np.asarray(origin, float)
        self.plane = LinearPlane(P, self.matrix, step=step, minor=minor, origin=origin)
        self.grid0 = LinearPlane(P, None, step=step, minor=1, axes=False, origin=origin, color=T().ghost)
        self.extras: list = []  # drawing functions given (L, M) drawn on top (eigenlines, probes …)
        self.__name__ = "LinearMap"

    # -- state
    def matrix(self) -> np.ndarray:
        """The matrix now (as the timeline stands at the moment being drawn); from a bigger matrix (an augmented
        one) its leading 2×2 block."""
        M = _as_numeric(self.src)
        if M.shape != (2, 2):
            out = np.eye(2)
            r, c = min(2, M.shape[0]), min(2, M.shape[1]) if M.ndim == 2 else 0
            if M.ndim == 2:
                out[:r, :c] = M[:r, :c]
            M = out
        return M

    def _need_value(self):
        if self.value is None or self.src is not self.value:
            if isinstance(self.src, Value):
                return self.src
            raise TypeError("this map follows a Matrix: animate the Matrix (M.to(...)) instead")
        return self.value

    def to(self, M, mode: str | None = None, ease=None, at: float | None = None, duration: float = 1.0):
        """Move to the matrix ``M`` along a :class:`MatrixPath` (``mode`` as there; default the map's). Live
        (``live=True``): the document's plane records the step from ``at`` seconds (default: after the last) over
        ``duration`` and the :class:`~splinx.math.live.LivePlane` is returned."""
        if self.live is not None:
            return self.live.to(M, at=at, duration=duration, ease=ease or "smooth", path=mode)
        return MatrixTo(self._need_value(), M, mode or self.mode, ease=ease)

    def apply(self, M, mode: str | None = None, ease=None, at: float | None = None, duration: float = 1.0):
        """Compose with ``M`` (what is there now, then $M$): the applied matrix runs from $I$ to ``M`` along its path
        (a rotation turns rigidly under "auto", "polar" and "exp"), ending at $M A_0$ with $A_0$ the matrix when the
        play starts."""
        if self.live is not None:
            return self.live.apply(M, at=at, duration=duration, ease=ease or "smooth", path=mode)
        return MatrixTo(self._need_value(), M, mode or self.mode, compose=True, ease=ease)

    def reset(self, mode: str | None = None, ease=None) -> Animation:
        """Back to the identity."""
        return self.to(np.eye(2), mode, ease)

    def show_eigen(self, ease=None) -> Animation:
        """Fade the eigenlines in (they follow the matrix: on a linear path they stay put)."""
        return self.eigen_level.to(1.0, ease)

    def hide_eigen(self, ease=None) -> Animation:
        return self.eigen_level.to(0.0, ease)

    # -- geometry
    def pt(self, v) -> np.ndarray:
        """Convert data point(s) to pt."""
        v = np.asarray(v, float)
        return np.stack([self.P.X(v[..., 0] + self.origin[0]), self.P.Y(v[..., 1] + self.origin[1])], -1)

    def column_level(self, j: int) -> float:
        lvl = getattr(self.src, "column_level", None)
        return float(lvl(j)) if lvl is not None else 0.0

    # -- drawing
    def draw_cell(self, M):
        t = T()
        d = float(np.linalg.det(M))
        sq = np.array([[0, 0], [1, 0], [1, 1], [0, 1]], float) @ M.T
        col = t.pos if d >= 0 else t.neg
        if abs(d) > 1e-9:
            _draw.poly(self.pt(sq), True, fill=col, stroke=None, opacity=22)
        _draw.poly(self.pt(sq), True, fill=None, stroke=col, width=0.8, opacity=70)

    def draw_basis(self, M):
        t = T()
        o = self.pt(np.zeros(2))
        for j, col, name in ((0, t.i, r"$\hat\imath$"), (1, t.j, r"$\hat\jmath$")):
            tip = self.pt(M[:, j])
            glow = self.column_level(j)
            if glow > 0.01:
                vector(o, tip, col, self.arrow_width * (1 + 2.2 * glow), 7.0 + 4 * glow, opacity=35 * glow)
            vector(o, tip, col, self.arrow_width * (1 + 0.4 * glow), 7.0 + 1.5 * glow)
            if self.labels:
                d = tip - o
                L = float(np.hypot(*d))
                if L > 8:
                    q = tip + d / L * 9 + np.array([0, self.size * 0.35])
                    _label(name, float(q[0]), float(q[1]), self.size, col, anchor="center")

    def draw_det(self, M):
        if not self.det:
            return
        from ..anim.timeline import decimal
        t = T()
        d = float(np.linalg.det(M))
        if self.det is True:
            x, y = self.P.x0 + 8, self.P.y0 + 8 + self.size
        else:
            x, y = self.det
        decimal(d, x, y, self.size, digits=2, color=t.pos if d >= 0 else t.neg, prefix=r"$\det = $")

    def draw_eigen(self, M):
        r"""The real eigenlines of ``M`` across the window, glowing (sky for $\lambda > 0$, violet for $\lambda < 0$),
        with $\lambda$."""
        lvl = float(self.eigen_level())
        if lvl <= 0.005:
            return
        t = T()
        e = eigen2(M)
        P = self.P
        box = (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)
        R = 4 * max(P.xb - P.xa, P.yb - P.ya)
        for k, (lam, v) in enumerate(e.lines):
            col = t.pos if lam >= 0 else t.neg
            ends = self.pt(np.array([-R * v, R * v]))
            keep, t0, t1 = clip_segments(ends[:1], ends[1:], box)
            if not keep[0]:
                continue
            a, b = ends[0], ends[1]
            seg = np.array([[a + t0[0] * (b - a), a + t1[0] * (b - a)]])
            _segments(seg, stroke=col, width=7.0, fill=None, opacity=16 * lvl)
            _segments(seg, stroke=col, width=1.4, fill=None, opacity=90 * lvl)
            if self.eigen_labels:
                from ..anim.timeline import decimal
                # on the line's end that v points to, 80 % of the way to the window's edge, just above the line
                O = self.pt(np.zeros(2))
                far = seg[0, 1] if (seg[0, 1] - O) @ (self.pt(v) - O) > 0 else seg[0, 0]
                q = O + 0.8 * (far - O)
                dvec = far - O
                dl = max(1e-9, float(np.hypot(*dvec)))
                nrm = np.array([dvec[1], -dvec[0]]) / dl
                if nrm[1] > 0:
                    nrm = -nrm
                hw, hh = self.size * 2.4, self.size * 0.45  # about half the label's box
                q = q + nrm * (hw * abs(nrm[0]) + hh * abs(nrm[1]) + 4) + np.array([0.0, self.size * 0.35])
                q[0] = min(max(q[0], P.x0 + 34), P.x0 + P.w - 34)
                q[1] = min(max(q[1], P.y0 + self.size + 4), P.y0 + P.h - 6)
                decimal(lam, float(q[0]), float(q[1]), self.size, digits=2, color=col, anchor="center",
                        prefix=rf"$\lambda_{k + 1} = $" if len(e.lines) > 1 else r"$\lambda = $")
        self._draw_readout(e, lvl)

    def _draw_readout(self, e, lvl):
        if not self.readout or lvl < 0.5:
            return
        from ..anim.timeline import decimal
        t = T()
        x, y = (self.P.x0 + 8, self.P.y0 + self.P.h - 10) if self.readout is True else self.readout
        if e.kind == "complex":
            w = decimal(e.r, x, y, self.size, 2, t.soft, prefix=r"$\lambda = $")
            w += decimal(np.degrees(e.theta), x + w, y, self.size, 1, t.soft, prefix=r"$\,e^{\pm i\theta},\ \theta = $")
            _label(r"$\circ$", x + w + 0.5, y - self.size * 0.42, self.size * 0.7, t.soft)  # a degree sign
        elif e.kind == "scalar":
            decimal(float(np.real(e.values[0])), x, y, self.size, 2, t.soft, prefix=r"$\lambda I,\ \lambda = $")
        elif e.kind == "defective":
            decimal(float(np.real(e.values[0])), x, y, self.size, 2, t.soft, prefix=r"$\lambda = $",
                    suffix=r"$\ \text{(twice, one line)}$")

    def __call__(self):
        if self.live is not None:
            return  # the document's effect draws it
        M = self.matrix()
        if self.ghost:
            self.grid0()
        if self.show_plane:
            self.plane.draw(M)
        if self.cell:
            self.draw_cell(M)
        self.draw_eigen(M)
        for f in self.extras:
            f(self, M)
        if self.basis:
            self.draw_basis(M)
        self.draw_det(M)


# ---------------------------------------------------------------- products and bases
def _col(v) -> str:
    from ._numbers import latex
    return r"\begin{bmatrix}" + r" \\ ".join(latex(x) for x in v) + r"\end{bmatrix}"


def _mat(M) -> str:
    from ._numbers import latex
    return r"\begin{bmatrix}" + r" \\ ".join(" & ".join(latex(x) for x in row) for row in M) + r"\end{bmatrix}"


def _parts(parts, x, y, size, anchor="left", backing: bool = True):
    """LaTeX math pieces, a list of (tex, colour, opacity from 0 to 100), (without dollar signs) set side by side from
    x, centred on y."""
    from ._glyphs import box
    parts = [(f"${s_}$", c, o) for s_, c, o in parts]
    ws = [box(s_, size)["w"] for s_, _, _ in parts]
    gap = size * 0.25
    total = sum(ws) + gap * (len(parts) - 1)
    cx = {"left": x, "center": x - total / 2, "right": x - total}[anchor]
    if backing:
        bx = [box(s_, size) for s_, _, _ in parts]
        h = max(b["ascent"] + b["descent"] for b in bx)
        _draw.rect(cx - 6, y - h / 2 - 5, total + 12, h + 10, radius=4, fill=T().bg, stroke=None, opacity=78)
    for (s_, col, op), w in zip(parts, ws):
        if op > 0.5:
            _label(s_, cx, y, size, col, opacity=None if op >= 99.5 else op, valign="middle")
        cx += w + gap
    return total


class MatVec:
    """A matrix–vector product built column by column on a linear map, tip to tail.

    It shows $Av = v_1 a_1 + v_2 a_2$ on the :class:`LinearMap` ``L``. The columns $a_1$ (sky) and $a_2$ (violet)
    appear, $a_1$ stretches to $v_1 a_1$, a copy of $a_2$ slides to its tip and stretches to $v_2 a_2$ (tip to tail),
    and $Av$ (lilac) grows from the origin. ``A`` defaults to the map's matrix as it is drawn; ``eq`` is (x, middle
    y) of the equation written alongside (None: none). ``mv.steps()`` gives the four animations, to play one by one."""

    def __init__(self, L, v, A=None, eq=None, size: float = 13.0, width: float = 2.4):
        self.L, self.v, self.A, self.eq = L, np.asarray(v, float), A, eq
        self.size, self.width = size, width
        self.stage = Value(0.0)
        self.__name__ = "MatVec"

    def matrix(self):
        return self.L.matrix() if self.A is None else np.asarray(self.A, float)

    def steps(self, ease=None) -> list:
        return [self.stage.to(k, ease) for k in (1, 2, 3, 4)]

    def result(self) -> np.ndarray:
        return self.matrix() @ self.v

    def __call__(self):
        t = T()
        s = float(self.stage())
        if s <= 1e-4:
            return
        A = self.matrix()
        a1, a2 = A[:, 0], A[:, 1]
        v1, v2 = self.v
        pt = self.L.pt
        O = pt(np.zeros(2))
        k0 = min(1.0, s)
        k1 = min(1.0, max(0.0, s - 1))
        k2 = min(1.0, max(0.0, s - 2))
        k3 = min(1.0, max(0.0, s - 3))
        if s < 1:
            # the columns fade in
            vector(O, pt(a1), t.i, self.width, 8, opacity=100 * k0)
            vector(O, pt(a2), t.j, self.width, 8, opacity=100 * k0)
        else:
            s1 = a1 * (1 + (v1 - 1) * k1)
            vector(O, pt(s1), t.i, self.width, 8)
            base = s1 * k2 if k1 >= 1 else np.zeros(2)
            s2 = a2 * (1 + (v2 - 1) * k2)
            if k2 > 0:
                vector(O, pt(a2), t.j, self.width * 0.6, 6, opacity=35)
            vector(pt(base), pt(base + s2), t.j, self.width, 8)
        if k3 > 0:
            r = A @ self.v
            vector(O, pt(r * k3), t.lilac, self.width * 1.25, 9)
            if k3 > 0.98:
                q = pt(r)
                _draw.dot(float(q[0]), float(q[1]), 3.0, col=t.lilac)
        if self.eq is not None:
            x, y = self.eq
            r = A @ self.v
            from ._numbers import latex
            parts = [(_mat(A) + _col(self.v) + " =", t.ink, 100),
                     (latex(v1) + _col(a1), t.i, 100 * min(1, k1 * 3) if s >= 1 else 0),
                     ("+\\," + latex(v2) + _col(a2), t.j, 100 * min(1, k2 * 3)),
                     ("= " + _col(r), t.lilac, 100 * min(1, k3 * 3))]
            _parts(parts, x, y, self.size)


class ChangeOfBasis:
    """A linear map seen in another basis, played as change of basis, map and change back.

    The map ``A`` is seen in the basis given by the columns of ``B``, as $B^{-1} A B$, played on the
    :class:`LinearMap` ``L``. Drawing it shows the basis $b_1, b_2$ (lilac) with its grid (faint), fading in with
    ``cb.show()``. ``cb.steps()`` gives three animations: $B$ (from $b$-coordinates to ours), $A$, then $B^{-1}$
    (back), the acting factor lit in the equation at ``eq`` (x, middle y). After them the map is ``cb.matrix``
    $= B^{-1} A B$."""

    def __init__(self, L, A, B, eq=None, size: float = 13.0, mode: str = "auto"):
        self.L, self.A, self.B = L, np.asarray(A, float), np.asarray(B, float)
        self.matrix = np.linalg.solve(self.B, self.A @ self.B)
        self.eq, self.size, self.mode = eq, size, mode
        self.level = Value(0.0)
        self.active = Value(0.0)
        self.grid = LinearPlane(L.P, self.B, minor=1, axes=False, color=T().lilac, width=0.6)
        self.__name__ = "ChangeOfBasis"

    def show(self, ease=None) -> Animation:
        return self.level.to(1.0, ease)

    def hide(self, ease=None) -> Animation:
        return self.level.to(0.0, ease)

    def steps(self, ease=None) -> list:
        from ..anim.timeline import Together
        Binv = np.linalg.inv(self.B)
        return [Together(self.L.apply(M, self.mode), self.active.to(k), ease=ease, label=name)
                for k, M, name in ((1, self.B, "B"), (2, self.A, "A"), (3, Binv, "B⁻¹"))]

    def __call__(self):
        t = T()
        lvl = float(self.level())
        if lvl > 0.005:
            self.grid.draw(opacity=28 * lvl)
            O = self.L.pt(np.zeros(2))
            for j, name in ((0, r"$\mathbf b_1$"), (1, r"$\mathbf b_2$")):
                tip = self.L.pt(self.B[:, j])
                vector(O, tip, t.lilac, 1.8, 7, opacity=100 * lvl)
                d = tip - O
                q = tip + d / max(1e-9, float(np.hypot(*d))) * 10 + np.array([0, 4])
                _label(name, float(q[0]), float(q[1]), self.size * 0.85, t.lilac, anchor="center", opacity=100 * lvl)
        if self.eq is not None:
            a = float(self.active())
            x, y = self.eq

            def lit(k):
                return max(0.0, 1 - abs(a - k))
            from ..anim.morphs import lerp_color
            parts = [(r"B^{-1}", lerp_color(t.soft, t.lilac, lit(3)), 100), ("A", lerp_color(t.soft, t.sky, lit(2)), 100),
                     ("B", lerp_color(t.soft, t.lilac, lit(1)), 100),
                     ("= " + _mat(self.matrix), t.ink, 100 * min(1, max(0, a - 2) * 1.5) if a > 2 else 0)]
            _parts(parts, x, y, self.size)
