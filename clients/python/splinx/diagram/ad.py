r"""Reverse-mode automatic differentiation on numpy arrays, used by the diagram optimiser.

Constraints and objectives in the diagram pack are ordinary formulas of shape parameters. Wrapping the parameters in
a :class:`Var` records each formula as it is computed, and one backward pass then returns the exact gradient of the
energy, which the optimiser in :mod:`splinx.diagram.solver` needs. You meet it when writing a constraint or
objective of your own as a function. For a scalar $e$ built from the parameters $x$, ``e.backward()`` leaves
$\partial e / \partial x$ in ``x.grad``:

    x = Var(np.zeros(4))                    # the free parameters
    e = ((x[0:2] - x[2:4]) ** 2).sum()      # any expression
    e.backward(); x.grad                    # the gradient of e with respect to x

Values are float64 arrays (scalars are 0-d). Operations broadcast as numpy does, and gradients are summed back over
broadcast axes. Only what the diagram library needs is here: arithmetic, powers, sqrt, exp, log, abs, trig, atan2,
max/min against a constant or another value, sum, dot, norm, indexing, stack and concatenate.
"""
from __future__ import annotations

import numpy as np

__all__ = ["Var", "const", "lift", "stack", "concat", "maximum", "minimum", "relu", "sqrt", "exp", "log", "sin", "cos",
           "atan2", "norm", "dot", "where_less", "amin", "matmul"]


def _unbroadcast(g: np.ndarray, shape: tuple) -> np.ndarray:
    """``g`` summed down to ``shape`` (undoing numpy broadcasting)."""
    if np.shape(g) == shape:
        return g
    while g.ndim > len(shape):
        g = g.sum(0)
    for i, n in enumerate(shape):
        if n == 1 and g.shape[i] != 1:
            g = g.sum(i, keepdims=True)
    return g.reshape(shape)


class Var:
    """A value in the computation graph, holding an array and the rule for passing gradients to its parents.

    ``value`` is the array; after :meth:`backward`, ``grad`` holds the gradient with respect to it."""

    __slots__ = ("value", "parents", "grad")
    __array_priority__ = 1000   # numpy defers to Var in mixed arithmetic

    def __init__(self, value, parents=()):
        self.value = np.asarray(value, float)
        self.parents = parents          # [(parent Var, function: upstream grad → grad for that parent)]
        self.grad = None

    # ---------------------------------------------------------------- graph
    def backward(self):
        """Fill ``grad`` of every Var this one depends on (this one's gradient: ones)."""
        order, seen = [], {id(self)}
        stack = [(self, iter(self.parents))]
        while stack:   # an iterative depth-first topological sort (deep graphs would overflow recursion)
            v, it = stack[-1]
            for p, _ in it:
                if p.parents and id(p) not in seen:
                    seen.add(id(p))
                    stack.append((p, iter(p.parents)))
                    break
            else:
                stack.pop()
                order.append(v)
        leaves = set()
        for v in order:
            v.grad = None
            for p, _ in v.parents:
                if not p.parents and id(p) not in leaves:
                    leaves.add(id(p))
                    p.grad = None
        self.grad = np.ones_like(self.value)
        for v in reversed(order):
            g0 = v.grad
            if g0 is None:
                continue
            for p, fn in v.parents:
                g = fn(g0)
                p.grad = g if p.grad is None else p.grad + g

    # ---------------------------------------------------------------- shape
    @property
    def shape(self):
        return self.value.shape

    def __len__(self):
        return len(self.value)

    def __getitem__(self, idx):
        shape = self.value.shape

        def back(g):
            out = np.zeros(shape)
            np.add.at(out, idx, g)
            return out
        return Var(self.value[idx], [(self, back)])

    @property
    def T(self):
        return Var(self.value.T, [(self, lambda g: np.asarray(g).T)])

    def sum(self, axis=None):
        shape = self.value.shape

        def back(g):
            g = np.asarray(g)
            if axis is not None:
                g = np.expand_dims(g, axis)
            return np.broadcast_to(g, shape).copy()
        return Var(self.value.sum(axis=axis), [(self, back)])

    def mean(self, axis=None):
        n = self.value.size if axis is None else self.value.shape[axis]
        return self.sum(axis) / n

    # ---------------------------------------------------------------- arithmetic
    def __add__(self, o):
        o = lift(o)
        return Var(self.value + o.value, [(self, lambda g: _unbroadcast(g, self.value.shape)),
                                          (o, lambda g: _unbroadcast(g, o.value.shape))])

    __radd__ = __add__

    def __neg__(self):
        return Var(-self.value, [(self, lambda g: -g)])

    def __sub__(self, o):
        return self + (-lift(o))

    def __rsub__(self, o):
        return lift(o) + (-self)

    def __mul__(self, o):
        o = lift(o)
        a, b = self.value, o.value
        return Var(a * b, [(self, lambda g: _unbroadcast(g * b, a.shape)), (o, lambda g: _unbroadcast(g * a, b.shape))])

    __rmul__ = __mul__

    def __truediv__(self, o):
        o = lift(o)
        a, b = self.value, o.value
        return Var(a / b, [(self, lambda g: _unbroadcast(g / b, a.shape)),
                           (o, lambda g: _unbroadcast(-g * a / (b * b), b.shape))])

    def __rtruediv__(self, o):
        return lift(o) / self

    def __pow__(self, k):
        k = float(k)
        a = self.value
        return Var(a ** k, [(self, lambda g: g * k * a ** (k - 1))])

    # comparisons give plain booleans (for branching on values; they carry no gradient)
    def __lt__(self, o):
        return self.value < lift(o).value

    def __gt__(self, o):
        return self.value > lift(o).value

    def __float__(self):
        return float(self.value)

    def __repr__(self):
        return f"Var({self.value!r})"


def lift(v) -> Var:
    """Wrap a value as a :class:`Var`, leaving Vars unchanged; constants carry no gradient."""
    return v if type(v) is Var or isinstance(v, Var) else Var(v)


const = lift


def _unary(x, f, df) -> Var:
    x = lift(x)
    a = x.value
    return Var(f(a), [(x, lambda g: g * df(a))])


def sqrt(x):
    """The square root, elementwise (negative inputs read as 0)."""
    x = lift(x)
    v = np.sqrt(np.maximum(x.value, 0.0))
    return Var(v, [(x, lambda g: g * 0.5 / np.maximum(v, 1e-12))])


def exp(x):
    """The exponential, elementwise."""
    x = lift(x)
    v = np.exp(x.value)
    return Var(v, [(x, lambda g: g * v)])


def log(x):
    """The natural logarithm, elementwise (inputs clamped to stay positive)."""
    return _unary(x, lambda a: np.log(np.maximum(a, 1e-300)), lambda a: 1.0 / np.maximum(a, 1e-300))


def sin(x):
    """The sine, elementwise (radians)."""
    return _unary(x, np.sin, np.cos)


def cos(x):
    """The cosine, elementwise (radians)."""
    return _unary(x, np.cos, lambda a: -np.sin(a))


def abs_(x):
    """The absolute value, elementwise."""
    return _unary(x, np.abs, np.sign)


def atan2(y, x):
    """The angle of the point (x, y) in radians, elementwise, as numpy's ``arctan2``."""
    y, x = lift(y), lift(x)
    a, b = y.value, x.value
    r2 = np.maximum(a * a + b * b, 1e-300)
    return Var(np.arctan2(a, b), [(y, lambda g: _unbroadcast(g * b / r2, a.shape)),
                                  (x, lambda g: _unbroadcast(-g * a / r2, b.shape))])


def maximum(x, y) -> Var:
    """The larger of two values, elementwise; the gradient goes to the one chosen."""
    x, y = lift(x), lift(y)
    a, b = np.broadcast_arrays(x.value, y.value)
    pick = a >= b
    return Var(np.where(pick, a, b), [(x, lambda g: _unbroadcast(g * pick, x.value.shape)),
                                      (y, lambda g: _unbroadcast(g * ~pick, y.value.shape))])


def minimum(x, y) -> Var:
    """The smaller of two values, elementwise; the gradient goes to the one chosen."""
    return -maximum(-lift(x), -lift(y))


def amin(x, axis: int = -1) -> Var:
    """The minimum along ``axis``; its gradient goes to the smallest entry."""
    x = lift(x)
    i = np.expand_dims(np.argmin(x.value, axis=axis), axis)
    out = np.take_along_axis(x.value, i, axis=axis)
    shape = x.value.shape

    def back(g):
        full = np.zeros(shape)
        np.put_along_axis(full, i, np.expand_dims(g, axis), axis=axis)
        return full
    return Var(np.squeeze(out, axis), [(x, back)])


def relu(x) -> Var:
    r"""Return $\max(x, 0)$, the violation of a constraint written as $x \le 0$."""
    return maximum(x, 0.0)


def where_less(a, b, x, y) -> Var:
    """Choose ``x`` where $a < b$ and ``y`` elsewhere, comparing the values of ``a`` and ``b`` without gradient."""
    x, y = lift(x), lift(y)
    m = np.asarray(lift(a).value < lift(b).value)
    return Var(np.where(m, x.value, y.value), [(x, lambda g: _unbroadcast(g * m, x.value.shape)),
                                               (y, lambda g: _unbroadcast(g * ~m, y.value.shape))])


def stack(vs) -> Var:
    """Stack Vars (or numbers) of one shape along a new first axis."""
    vs = [lift(v) for v in vs]
    out = np.stack([v.value for v in vs])
    return Var(out, [(v, (lambda i: lambda g: g[i])(i)) for i, v in enumerate(vs)])


def concat(vs) -> Var:
    """Join Vars (or arrays) along their first axis."""
    vs = [lift(v) for v in vs]
    sizes = np.cumsum([0] + [len(np.atleast_1d(v.value)) for v in vs])
    out = np.concatenate([np.atleast_1d(v.value) for v in vs])
    return Var(out, [(v, (lambda a, b, s: lambda g: g[a:b].reshape(s))(sizes[i], sizes[i + 1], v.value.shape))
                     for i, v in enumerate(vs)])


def matmul(a, b) -> Var:
    """The matrix product ``a @ b`` of two matrices, a matrix and a vector, or a vector and a matrix."""
    a, b = lift(a), lift(b)
    A, B = a.value, b.value

    def ga(g):
        g = np.asarray(g)
        if A.ndim == 2:
            return np.outer(g, B) if B.ndim == 1 else g @ B.T
        return g * B if B.ndim == 1 else B @ g

    def gb(g):
        g = np.asarray(g)
        if B.ndim == 2:
            return np.outer(A, g) if A.ndim == 1 else A.T @ g
        return g * A if A.ndim == 1 else A.T @ g

    return Var(A @ B, [(a, ga), (b, gb)])


def dot(a, b) -> Var:
    """The dot product along the last axis."""
    return (lift(a) * lift(b)).sum(axis=-1)


def norm(v, eps: float = 1e-12) -> Var:
    r"""The Euclidean length along the last axis, smoothed at zero.

    It is $\sqrt{\lVert v \rVert^2 + \varepsilon}$ with $\varepsilon$ = ``eps``, so its gradient stays finite at
    the origin."""
    return sqrt((lift(v) * lift(v)).sum(axis=-1) + eps)
