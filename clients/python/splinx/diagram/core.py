"""Diagrams declared by their shapes and relations, with the layout found by an optimiser.

This module holds the diagram class, ``sx.Penrose``. You say what is there and how it relates, and the optimiser
finds where everything goes. Shapes come from :mod:`splinx.diagram.shapes`, the named relations from
:mod:`splinx.diagram.library`, and the optimiser from :mod:`splinx.diagram.solver`; :func:`~splinx.diagram.lang.penrose`
builds the same diagrams from text programs.

    D = sx.Penrose(640, 400)
    A = D.circle(r="?", fill="#1EAAF3", opacity=40)              # "?": free, chosen by the optimiser
    B = D.circle(r="?", fill="#6B67EE", opacity=40)
    a = D.text("A", center=lambda: A.center + [0, -A.r - 12])   # a formula of other shapes
    D.ensure("contains", A, B, 8)                               # B inside A, 8 pt from its edge
    D.ensure("minSize", B, 30)
    D.encourage("sameCenter", B, A, weight=0.01)
    D.solve(seed=1)                                             # another seed: another valid layout
    sx.add(D)                                                   # or D() in a figure; D.settle(t): the layout settling

Constraints (``ensure``) must hold; objectives (``encourage``) are made small, ``weight`` times their energy.
Every shape stays on the canvas, and free sizes stay positive. For the names, see
:data:`splinx.diagram.library.CONSTRAINTS` and :data:`~splinx.diagram.library.OBJECTIVES`.
"""
from __future__ import annotations

import numpy as np

from . import ad
from .library import CONSTRAINTS, OBJECTIVES
from .paths import PathData
from .shapes import FREE, Arrow, FreeInit, Group, Image, Circle, Ellipse, Equation, Line, Path, Polygon, Rect, Shape, Text, is_point
from .solver import solve

__all__ = ["Penrose", "Solution"]


class Solution:
    """A solved layout, with its parameters, remaining violation, seed and the optimiser's path.

    It holds the free parameters ``x``, the largest constraint violation left (pt), its seed, and the optimiser's
    path (``history``, the parameters after each step)."""

    def __init__(self, x, violation, seed, history):
        self.x, self.violation, self.seed, self.history = x, float(violation), seed, history

    @property
    def ok(self) -> bool:
        return self.violation <= 0.5


class Penrose:
    """A diagram of shapes, constraints and objectives on a canvas of the page, laid out by an optimiser.

    The canvas is ``W`` by ``H`` pt at (``x``, ``y``) of the page."""

    def __init__(self, W: float, H: float, x: float = 0.0, y: float = 0.0, padding: float = 8.0, seed: int = 0):
        self.W, self.H, self.x, self.y, self.padding, self.seed = float(W), float(H), float(x), float(y), padding, seed
        self.shapes: list[Shape] = []
        self.free: list[tuple] = []          # per free scalar: (shape, key, component, low, high)
        self.constraints: list[tuple] = []   # (name, function, args, kwargs)
        self.objectives: list[tuple] = []    # (name, function, args, kwargs, weight)
        self.solution: Solution | None = None
        self._x: ad.Var | None = None        # the parameters during an energy evaluation
        self._cache: dict = {}
        self._names = 0
        self.layout: list[str] = []          # optimisation stages, solved in turn (Penrose's layout = […])
        self._stage: str | None = None
        self._layout_tag, self._layout_cache = None, {}   # values of one layout (see _memo)
        self.params: dict = {}               # values a Style reads as params.name (see splinx.diagram.lang)

    # ---------------------------------------------------------------- parameters
    def _declare(self, shape, key, value):
        """A parameter spec: ("fixed", array) | ("free", indices) | ("expr", function)."""
        if callable(value):
            return ("expr", value)
        if isinstance(value, FreeInit):   # free, starting at the value given
            self.free.append((shape, key, 0, float(value), float(value)))
            return ("free", len(self.free) - 1)
        if isinstance(value, str) and value == FREE:
            n = 2 if is_point(key) else 1
            lo, hi = self._range(key)
            idx = []
            for k in range(n):
                idx.append(len(self.free))
                self.free.append((shape, key, k, lo[k] if n == 2 else lo, hi[k] if n == 2 else hi))
            return ("free", idx if n == 2 else idx[0])
        if isinstance(value, (tuple, list)) and any(isinstance(c, FreeInit) or (isinstance(c, str) and c == FREE)
                                                    for c in value):
            idx, fixed = [], []
            lo, hi = self._range(key)
            for k, c in enumerate(value):
                if isinstance(c, FreeInit):
                    idx.append(len(self.free))
                    self.free.append((shape, key, k, float(c), float(c)))
                    fixed.append(None)
                elif isinstance(c, str):
                    idx.append(len(self.free))
                    self.free.append((shape, key, k, lo[k], hi[k]))
                    fixed.append(None)
                else:
                    idx.append(None)
                    fixed.append(float(c))
            return ("mixed", idx, fixed)
        return ("fixed", np.asarray(value, float))

    def scalar(self, init: float | None = None) -> int:
        """A free number of the diagram's own (not a shape's), starting at ``init`` or anywhere within a quarter of
        the canvas size either side of zero; its index, for :meth:`scalar_value`."""
        s = min(self.W, self.H) / 4
        lo, hi = (init, init) if init is not None else (-s, s)
        self.free.append((None, "scalar", 0, lo, hi))
        return len(self.free) - 1

    def scalar_value(self, i: int) -> ad.Var:
        x = self._x if self._x is not None else ad.lift(self._current())
        return x[i]

    def _range(self, key):
        """Where a free parameter starts: anywhere on the canvas for points, a modest size for sizes."""
        x0, y0, x1, y1 = self.canvas
        if is_point(key):
            m = self.padding * 2
            return (x0 + m, y0 + m), (x1 - m, y1 - m)
        s = min(self.W, self.H)
        return 0.06 * s, 0.25 * s

    @property
    def canvas(self):
        return (self.x, self.y, self.x + self.W, self.y + self.H)

    def _memo(self) -> dict:
        """Where values are kept: within one energy evaluation while solving; otherwise for as long as the layout
        (the solution drawn) and the params stay the same, so a value read from many places is worked out once."""
        if self._x is not None:
            return self._cache
        tag = (self.solution, tuple(sorted((k, repr(v)) for k, v in self.params.items())))
        if self._layout_tag is None or self._layout_tag[0] is not tag[0] or self._layout_tag[1] != tag[1]:
            self._layout_tag, self._layout_cache = tag, {}
        return self._layout_cache

    def _value(self, shape, key) -> ad.Var:
        ck = (id(shape), key)
        memo = self._memo()
        if ck in memo:
            return memo[ck]
        spec = shape.spec.get(key)
        if spec is None:
            raise KeyError(f"{shape.name} has no parameter {key!r}")
        x = self._x if self._x is not None else ad.lift(self._current())
        if spec[0] == "fixed":
            v = ad.lift(spec[1])
        elif spec[0] == "free":
            v = x[spec[1]]
        elif spec[0] == "mixed":
            v = ad.stack([x[i] if i is not None else f for i, f in zip(spec[1], spec[2])])
        else:
            v = spec[1]()
            v = v if isinstance(v, PathData) else ad.lift(v)
        memo[ck] = v
        return v

    def _current(self) -> np.ndarray:
        if self.solution is None:
            self.solve()
        return self.solution.x

    # ---------------------------------------------------------------- shapes
    def _add(self, cls, name, params, style):
        self._names += 1
        s = cls(self, name or f"{cls.kind}{self._names}", params, style)
        self.shapes.append(s)
        return s

    def polyline(self, points, closed: bool = False, name=None, **style) -> Path:
        r"""A polyline (``closed``: a polygon) through ``points``: a list of points, each fixed, ``"?"`` / ``("?", y)``
        (free) or a function of other shapes (``lambda: A.center``), or one function returning all of them ($n \times 2$,
        for a curve sampled from other shapes). ``arrow="end"`` / ``"both"`` puts heads on an open path."""
        if callable(points):
            return self._add(Path, name, {"data": points}, dict(style, closed=closed))
        params = {f"p{i}": p for i, p in enumerate(points)}
        return self._add(Path, name, params, dict(style, closed=closed, count=len(params)))

    def circle(self, center=FREE, r=FREE, name=None, **style) -> Circle:
        return self._add(Circle, name, {"center": center, "r": r}, style)

    def rect(self, center=FREE, width=FREE, height=FREE, name=None, **style) -> Rect:
        return self._add(Rect, name, {"center": center, "width": width, "height": height}, style)

    def group(self, members, clip=None, name=None, **style) -> Group:
        """Shapes drawn together, in order, optionally clipped to the shape ``clip`` (the members and the clip are
        then not drawn on their own; the group takes the place of its first member)."""
        members = list(members)
        for m in members + ([clip] if clip is not None else []):
            m.style["_member"] = True
        g = self._add(Group, name, {}, dict(style, members=members, clip=clip))
        if members and members[0] in self.shapes:
            self.shapes.remove(g)
            self.shapes.insert(self.shapes.index(members[0]), g)
        return g

    def image(self, href: str, center=FREE, width=FREE, height=FREE, name=None, **style) -> Image:
        """A picture (an SVG, PNG or JPEG file) over the box of size ``width`` by ``height`` centred at ``center``."""
        return self._add(Image, name, {"center": center, "width": width, "height": height}, dict(style, href=href))

    def ellipse(self, center=FREE, rx=FREE, ry=FREE, name=None, **style) -> Ellipse:
        return self._add(Ellipse, name, {"center": center, "rx": rx, "ry": ry}, style)

    def line(self, start=FREE, end=FREE, name=None, **style) -> Line:
        return self._add(Line, name, {"start": start, "end": end}, style)

    def arrow(self, start=FREE, end=FREE, name=None, **style) -> Arrow:
        return self._add(Arrow, name, {"start": start, "end": end}, style)

    def polygon(self, points, center=FREE, scale=1.0, name=None, **style) -> Polygon:
        return self._add(Polygon, name, {"center": center, "scale": scale}, dict(style, points=np.asarray(points, float)))

    def text(self, text: str, center=FREE, size: float = 14.0, name=None, **style) -> Text:
        from .. import draw as sx
        box = sx.textbox(str(text), size)
        return self._add(Text, name, {"center": center}, dict(style, text=str(text), size=size, _w=box["w"], _h=box["h"]))

    def equation(self, tex: str, center=FREE, size: float = 16.0, name=None, **style) -> Equation:
        from .. import draw as sx
        box = sx.texbox(tex, size)
        return self._add(Equation, name, {"center": center}, dict(style, text=tex, size=size, _w=box["w"], _h=box["h"]))

    # ---------------------------------------------------------------- relations
    def ensure(self, name: str, *args, **kwargs):
        r"""A constraint that must hold (a name from ``CONSTRAINTS``, or a function returning violations that are $\le 0$ when it holds)."""
        f = name if callable(name) else CONSTRAINTS.get(name)
        if f is None:
            raise ValueError(f"no constraint {name!r}: {', '.join(sorted(CONSTRAINTS))}")
        self.constraints.append((getattr(f, "__name__", "constraint"), f, args, kwargs))
        self.solution = None
        return self

    def encourage(self, name: str, *args, weight: float = 1.0, **kwargs):
        """An objective made small, ``weight`` times its energy (a name from ``OBJECTIVES`` or a function)."""
        f = name if callable(name) else OBJECTIVES.get(name)
        if f is None:
            raise ValueError(f"no objective {name!r}: {', '.join(sorted(OBJECTIVES))}")
        self.objectives.append((getattr(f, "__name__", "objective"), f, args, kwargs, float(weight)))
        self.solution = None
        return self

    # ---------------------------------------------------------------- solving
    def _terms(self):
        """Every constraint's violations (a list of Vars), the implicit ones included."""
        out = []
        for _, f, args, kw in self.constraints:
            if self._active(f):
                out.append(f(*args, **kw))
        canvas = self.canvas
        for s in self.shapes:
            if s.style.get("on_canvas", True):
                out.append(CONSTRAINTS["onCanvas"](s, canvas, self.padding * 0.5))
            for key in ("r", "width", "height", "rx", "ry", "scale"):
                if key in s.spec and s.spec[key][0] == "free":
                    out.append(2.0 - s.v(key))
        return out

    def _active(self, f) -> bool:
        """Whether a relation takes part in the stage being solved (one without stages: in all)."""
        st = getattr(f, "stages", None)
        return st is None or self._stage is None or self._stage in st

    def _energy(self, xv: np.ndarray, mu: float):
        self._x, self._cache = ad.Var(xv), {}
        try:
            e = ad.lift(0.0)
            for _, f, args, kw, w in (o for o in self.objectives if self._active(o[1])):
                e = e + w * ad.lift(f(*args, **kw)).sum()
            pen = ad.lift(0.0)
            for t in self._terms():
                pen = pen + (ad.relu(ad.lift(t)) ** 2).sum()
            e = e + mu * pen
            e.backward()
            g = self._x.grad if self._x.grad is not None else np.zeros_like(xv)
            return float(e.value), np.asarray(g, float).copy()
        finally:
            self._x, self._cache = None, {}

    def _violation(self, xv: np.ndarray) -> float:
        self._x, self._cache = ad.Var(xv), {}
        try:
            return max([float(np.max(ad.lift(t).value)) for t in self._terms()] + [0.0])
        finally:
            self._x, self._cache = None, {}

    def _start(self, seed) -> np.ndarray:
        rng = np.random.default_rng(seed)
        return np.array([rng.uniform(lo, hi) for _, _, _, lo, hi in self.free], float)

    def solve(self, seed: int | None = None, tries: int = 4, keep_history: bool = True) -> Solution:
        """Find a layout from a random start (``seed``; default the diagram's). If constraints still fail, up to
        ``tries`` other starts are tried and the best kept. The result is :attr:`solution` and is returned."""
        seed = self.seed if seed is None else seed
        if not self.free:   # nothing to choose: the diagram is as given
            x = np.zeros(0)
            self.solution = Solution(x, self._violation(x), seed, [x])
            return self.solution
        best = None
        for k in range(max(1, tries)):
            hist = [] if keep_history else None
            x = self._start(seed + 7919 * k)
            state = {"mu": 1.0}
            for stage in self.layout or [None]:   # Penrose's stages in turn, each from where the last ended
                self._stage = stage
                x, v = solve(self._energy, self._violation, x, history=hist, state=state,
                             mu0=max(1.0, state["mu"] / 10))
            sol = Solution(x, v, seed + 7919 * k, hist or [x])
            if best is None or sol.violation < best.violation:
                best = sol
            if sol.ok:
                break
        self.solution = best
        return best

    def variations(self, n: int = 4, seed: int = 0) -> list:
        """``n`` different layouts (other starts), each satisfying the constraints where it can."""
        return [self.solve(seed=seed + 101 * i) for i in range(n)]

    def use(self, solution: Solution):
        """Show ``solution`` (one of :meth:`variations`)."""
        self.solution = solution
        return self

    # ---------------------------------------------------------------- drawing
    def draw(self, x: np.ndarray | None = None):
        """Draw every shape at the parameters ``x`` (default the solution), in the order they were made."""
        if x is not None:
            saved = self.solution
            self.solution = Solution(np.asarray(x, float), 0.0, None, [])
        elif self.solution is None:
            self.solve()
        try:
            order = list(self.shapes)
            slots = [i for i, s in enumerate(order) if callable(s.style.get("depth"))]
            if slots:   # shapes with a depth: far to near, in the places they hold
                far = sorted((order[i] for i in slots), key=lambda s: -s.style["depth"]())
                for i, s in zip(slots, far):
                    order[i] = s
            for s in order:
                if not s.style.get("hidden") and not s.style.get("_member"):
                    s.draw()
        finally:
            if x is not None:
                self.solution = saved

    __call__ = draw

    def settle(self, t: float):
        """Draw the layout a share ``t`` (0 to 1) of the way along the optimiser's path: the diagram finding its
        shape (ease it: the path moves fastest at first)."""
        if self.solution is None:
            self.solve()
        h = self.solution.history or [self.solution.x]
        f = float(np.clip(t, 0, 1)) * (len(h) - 1)
        i = min(int(f), len(h) - 2) if len(h) > 1 else 0
        x = h[i] if len(h) == 1 else (1 - (f - i)) * h[i] + (f - i) * h[i + 1]
        self.draw(x)

    def path(self, a: Solution, b: Solution, steps: int = 24, pull: float = 0.5) -> list:
        """Layouts from ``a`` to ``b`` that keep every constraint on the way: each step solved again, pulled
        (``pull`` times the squared distance) towards the straight blend of the two. Kept, so drawing them is free."""
        key = (id(a), id(b), steps, pull)
        cache = self.__dict__.setdefault("_paths", {})
        if key in cache:
            return cache[key]
        xs, x = [a.x.copy()], a.x.copy()
        for k in range(1, steps):
            target = a.x + (b.x - a.x) * (k / steps)

            def energy(z, mu, target=target):
                e, g = self._energy(z, mu)
                d = z - target
                return e + pull * float(d @ d), g + 2 * pull * d
            # each step starts feasible: from a high constraint weight, a few iterations keep it so
            x, _ = solve(energy, self._violation, x, iterations=30, mu0=1e3)
            xs.append(x.copy())
        xs.append(b.x.copy())
        cache[key] = xs
        return xs

    def between(self, a: Solution, b: Solution, t: float, keep: bool = True):
        """Draw the layout ``t`` of the way from solution ``a`` to ``b``: along :meth:`path`, so the constraints
        hold all the way (``keep=False``: the parameters simply blended)."""
        t = float(np.clip(t, 0, 1))
        if not keep:
            return self.draw((1 - t) * a.x + t * b.x)
        xs = self.path(a, b)
        f = t * (len(xs) - 1)
        i = min(int(f), len(xs) - 2)
        self.draw((1 - (f - i)) * xs[i] + (f - i) * xs[i + 1])
