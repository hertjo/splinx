r"""Live maths effects: the app's native domain colouring, conformal map and linear map, made from a script.

:func:`~splinx.math.domain.domain_color` and :class:`~splinx.math.conformal.ConformalGrid` draw with numpy, frame by
frame. The functions here place the document's own live effects instead (Effect › Mathematics), so the picture stays
editable in the app, every parameter is a Timeline track, and a frame is coloured natively (on the GPU on the canvas,
on the CPU in exports). f is text in the engine's syntax (``"(z^2 - a)/(z^2 + 1)"``); a name it uses that is not built
in is a complex parameter, set by keyword (``a=1``, ``a_im=0.5``) and keyable:

    P = sx.Plot(40, 40, 480, 270, (-2.4, 2.4), (-1.35, 1.35))
    d = sm.live_domain(P, "(z^2 - a)/(z^2 + 1)", a=1, marks=True)
    d.key("a", 0, 1.0)
    d.key("a", 2, -1.0)                      # the zeros travel; the picture is recoloured every frame
    g = sm.conformal_grid(P, "exp(z)", t=0)  # a grid of the window pushed through exp ...
    g.key("t", 0, 0.0)
    g.key("t", 3, 1.0)                       # ... morphing from the identity in 3 s
    sm.zeros_poles("(z^2 - 1)/(z^2 + 1)")    # ([(1, 1), (-1, 1)], [(1j, 1), (-1j, 1)]) as (point, order)

Linear maps work the same way: :func:`linear_plane` places a plane under a matrix (grid, basis, unit cell, det
readout; eigenlines, SVD, rows and a probe vector on request) whose matrix is a Timeline track, and
:meth:`LivePlane.to` moves it along a matrix path (``"auto"``: rotations turn rigidly, shears go straight, the polar
way round det 0) one step after another:

    L = sm.linear_plane(P, eigen=True)        # the identity
    L.to([[1, 1], [0, 1]], duration=1.5)      # a shear: keys step 0 → 1 at 0 s … 1.5 s
    L.apply([[0, -1], [1, 0]])                # then a quarter turn of what is there (step 1 → 2)
    L.inverse()                               # and back again: its inverse, step by step
    sm.eigen([[2, 1], [1, 2]])["values"]      # [[3, 0], [1, 0]]

Flows place the Vector Field, Flowing Particles and Flow in Space effects: a field is text (``"[y, -sin(x) -
damping*y]"``) or a preset (``"pendulum"``, ``"dipole"``, ``"vortex"``, ``"lorenz"`` …), its parameters keyword
numbers and Timeline tracks:

    V = sm.vector_field(P, preset="pendulum", trajectories=[(0.5, 2.3)])   # stream lines, nullclines, fixed points
    V.key("damping", 0, 0.25); V.key("damping", 3, 0.0)                   # spirals open into centres
    sm.flow_particles(over=V, count=4000, trail=0.4)                      # comets on the same window
    A = sm.attractor("lorenz", pair=1e-5, orbit=15)                       # two trajectories in a 3D scene
    sm.separation("lorenz")["lyapunov"]                                   # 0.906

Settings are the effects' parameters (``sx.help("math-live")``), in snake_case or camelCase: ``palette``
("splinx", "perceptual", "classic"), ``modulus`` ("lines", "shade", "none"), ``base``, ``phase_lines``,
``line_width``, ``strength``, ``brightness``, ``background``, ``marks``, ``mark_color``, ``functions`` and ``step``
(a sequence of functions, blended), and for the map ``homotopy`` ("linear", "power", "custom"), ``k``,
``tolerance``, ``clip``.
"""
from __future__ import annotations

import re

import numpy as np

__all__ = ["LiveEffect", "live_domain", "conformal_grid", "conformal_map", "ceval", "zeros_poles", "LivePlane", "linear_plane",
           "linear_map", "eigen", "matrix_path", "LiveConstruction", "construction", "construction_eval", "proof_template",
           "LiveField", "vector_field", "flow_particles", "LiveAttractor", "attractor", "separation_plot", "field_integrate",
           "field_fixed_points", "field_streamlines", "separation"]

DOMAIN = "math.domainColor"
MAP = "math.conformalMap"
LINEAR = "math.linearMap"
_COMMANDS = {DOMAIN: "math.domainColor", MAP: "math.conformalMap", LINEAR: "math.linearMap"}


def _session():
    from ..draw import session
    return session()


def _flush(s):
    if hasattr(s, "flush"):
        s.flush()


def _camel(name: str) -> str:
    """snake_case to the engine's camelCase; a parameter's imaginary part ``a_im`` is ``aIm``."""
    if name.endswith("_im"):
        return name[:-3] + "Im"
    return re.sub(r"_([a-z])", lambda m: m.group(1).upper(), name)


def _settings(opts: dict) -> dict:
    out = {}
    for k, v in opts.items():
        if v is None:
            continue
        if isinstance(v, complex):
            out[_camel(k)] = v.real
            out[_camel(k) + "Im"] = v.imag
        elif isinstance(v, (np.floating, np.integer)):
            out[_camel(k)] = float(v)
        else:
            out[_camel(k)] = v
    return out


def _window(P) -> dict:
    """The box and window of a Plot (``x0, y0, w, h`` and ``xa…yb``) or a rect ``(x, y, w, h)``."""
    if hasattr(P, "xa"):
        return {"x": P.x0, "y": P.y0, "width": P.w, "height": P.h,
                "cx": (P.xa + P.xb) / 2, "cy": (P.ya + P.yb) / 2, "span": P.xb - P.xa}
    x, y, w, h = P
    return {"x": x, "y": y, "width": w, "height": h}


class LiveEffect:
    """A live maths effect on an object: ``id`` is the object, ``effect`` the effect's id."""

    def __init__(self, oid: int, effect: str, params=()):
        self.id = int(oid)
        self.effect = effect
        self.params = list(params)

    def _prop(self, name: str) -> str:
        return f"effect:{self.effect}:/{_camel(name)}"

    def key(self, name: str, t: float, value: float, ease: str | None = None) -> dict:
        """Key a number (``"a"``, ``"a_im"``, ``"step"``, ``"span"``, ``"t"`` …) at ``t`` seconds."""
        from ..anim import keys
        return keys.key(self.id, self._prop(name), t, value, ease)

    def expression(self, name: str, expr: str | None) -> dict:
        """Drive a number by an expression of time (``"sin(tau * t / 4)"``); None removes it."""
        from ..anim import keys
        return keys.expression(self.id, self._prop(name), expr)

    def set(self, **settings) -> "LiveEffect":
        """Change settings (merged into the effect, one undo step)."""
        s = _session()
        _flush(s)
        s.ex(_COMMANDS.get(self.effect, self.effect), ids=[self.id], **_settings(settings))
        return self

    def __repr__(self) -> str:
        return f"LiveEffect({self.id}, {self.effect!r})"


def live_domain(P, f: str, **settings) -> LiveEffect:
    r"""Place a live domain colouring of ``f`` (text) on a Plot's box over its window (or a rect ``(x, y, w, h)``).

    The window is centred on the Plot's, as wide as its x range; its height follows the box, so pixels stay square.
    Every point is coloured by the phase of $f(z)$ and the modulus drawn as rings $|f| = b^k$ a constant width
    (``math.domainColor``). Returns a :class:`LiveEffect`."""
    s = _session()
    _flush(s)
    p = {**_window(P), "f": f, **_settings(settings)}
    r = s.ex("math.domainColor", **p)
    return LiveEffect(r["ids"][0], DOMAIN, r.get("params", []))


def conformal_grid(P, f: str = "z^2", step: float = 0.5, minor: int = 2, axes: bool = True, line_width: float = 1.0,
                   colors=None, **settings) -> LiveEffect:
    r"""A grid of a Plot's window pushed through ``f`` as a live effect (``math.grid``): lines $x = c$ (sky) and
    $y = c$ (violet) every ``step`` with ``minor`` fainter ones between, the axes, morphing with ``t`` from the
    identity (0) to f (1) along ``homotopy``. Sampled adaptively, so lines stay smooth; they break at poles and
    branch cuts. Returns a :class:`LiveEffect` on the grid's group."""
    s = _session()
    _flush(s)
    p = {**_window(P), "f": f, "step": step, "minor": minor, "axes": axes, "lineWidth": line_width, **_settings(settings)}
    if colors is not None:
        p["colors"] = list(colors)
    r = s.ex("math.grid", **p)
    return LiveEffect(r["id"], MAP, r.get("params", []))


def conformal_map(obj, f: str, P=None, **settings) -> LiveEffect:
    r"""Push any art through ``f`` (``math.conformalMap``): its box is read as a window on the plane (``P``'s window
    when given: its centre and x range), each point z goes to the map's image, fills and strokes kept. Returns a
    :class:`LiveEffect`."""
    s = _session()
    _flush(s)
    p = {"ids": [obj.id if hasattr(obj, "id") else int(obj)], "f": f, **_settings(settings)}
    if P is not None and hasattr(P, "xa"):
        p.update({"cx": (P.xa + P.xb) / 2, "cy": (P.ya + P.yb) / 2, "span": P.xb - P.xa})
    r = s.ex("math.conformalMap", **p)
    return LiveEffect(r["ids"][0], MAP, r.get("params", []))


def ceval(f: str, z, **params):
    """Evaluate ``f`` (text) at a number or an array of points with the engine (``math.eval``), principal branches.
    Not-finite values come back as nan."""
    s = _session()
    zs = np.asarray(z, complex)
    pts = [[float(w.real), float(w.imag)] for w in zs.ravel()]
    r = s.ex("math.eval", f=f, z=pts, params=_settings(params))
    vals = np.array([complex(v[0], v[1]) if v is not None else complex(np.nan, np.nan) for v in r["values"]])
    return complex(vals[0]) if zs.ndim == 0 else vals.reshape(zs.shape)


def zeros_poles(f: str, box=(-2.0, -2.0, 2.0, 2.0), cells: int = 64, **params):
    """The zeros and poles of ``f`` (text) in ``box`` = (x0, y0, x1, y1) by the argument principle (``math.zeros``):
    two lists of (point, order)."""
    s = _session()
    r = s.ex("math.zeros", f=f, window=[float(v) for v in box], cells=int(cells), params=_settings(params))
    def pts(lst):
        return [(complex(e["at"][0], e["at"][1]), int(e["order"])) for e in lst]
    return pts(r["zeros"]), pts(r["poles"])


# ---------------------------------------------------------------- linear maps
def _rows(M) -> list:
    """A matrix as rows of floats (an array, nested lists, or anything with ``numeric()``)."""
    if hasattr(M, "numeric"):
        M = M.numeric()
    return [[float(v) for v in row] for row in np.asarray(M, float)]


class LivePlane(LiveEffect):
    r"""A plane under a matrix in the document (:func:`linear_plane`): a clip group with a Linear Map effect.

    ``matrices`` is its sequence of matrices and ``step`` (a Timeline track) its place in it; :meth:`to`,
    :meth:`apply` and :meth:`inverse` append a matrix and key ``step`` from the last one to it, so each move runs
    along a matrix path (``path``: ``"auto"``, ``"linear"``, ``"polar"``, ``"exp"``). ``parts`` names every member
    (``"Grid"``, ``"î"``, ``"Eigenlines (pos)"`` …) by its id, to restyle or hide."""

    def __init__(self, oid: int, parts: dict, matrix):
        super().__init__(oid, LINEAR)
        self.parts = dict(parts)
        self.matrices = [np.asarray(matrix, float)]
        self.end = 0.0

    def matrix(self) -> np.ndarray:
        """The last matrix of the sequence."""
        return self.matrices[-1]

    def to(self, M, at: float | None = None, duration: float = 1.0, ease: str | None = "smooth",
           path: str | None = None) -> "LivePlane":
        """Move to ``M`` from ``at`` seconds (default: when the last move ends) over ``duration``."""
        at = self.end if at is None else float(at)
        n = len(self.matrices)
        self.matrices.append(np.asarray(_rows(M), float))
        s = _session()
        _flush(s)
        settings = {"matrices": [_rows(m) for m in self.matrices]}
        if path is not None:
            settings["path"] = path
        s.ex("math.linearMap", ids=[self.id], **settings)
        self.key("step", at, float(n - 1), ease)
        self.key("step", at + float(duration), float(n), ease)
        self.end = at + float(duration)
        return self

    def apply(self, M, at: float | None = None, duration: float = 1.0, ease: str | None = "smooth",
              path: str | None = None) -> "LivePlane":
        """Compose: what is there, then ``M`` (the matrix becomes $M A$)."""
        return self.to(np.asarray(_rows(M), float) @ self.matrix(), at, duration, ease, path)

    def inverse(self, at: float | None = None, duration: float = 1.0, ease: str | None = "smooth",
                path: str | None = None) -> "LivePlane":
        """Undo the last move: apply the inverse of the last step's matrix (back to the matrix before it)."""
        if len(self.matrices) < 2:
            return self.to(np.linalg.inv(self.matrix()), at, duration, ease, path)
        last = self.matrices[-1] @ np.linalg.inv(self.matrices[-2])
        return self.apply(np.linalg.inv(last), at, duration, ease, path)

    def __repr__(self) -> str:
        return f"LivePlane({self.id}, {len(self.matrices)} matrices)"


def linear_plane(P, M=None, **settings) -> LivePlane:
    r"""Place a plane under the matrix ``M`` (default the identity) on a Plot's box over its window, as the app's
    Linear Map effect (``math.linearPlane``): the grid bent with no holes, a faint grid before it, $\hat\imath$ (sky)
    and $\hat\jmath$ (violet), the unit cell filled by the sign of det, a det readout. On request (keywords):
    ``eigen`` (eigenlines and λ), ``svd`` (the unit circle, its ellipse and the singular vectors), ``rows`` (the
    row view), ``probe=(x, y)`` (a vector, its image and the column walk), ``circle``, ``orientation``; ``theme``
    ("dark", "light"), ``grid`` and ``minor`` (the grid's step), ``path`` ("auto", "linear", "polar", "exp"),
    ``t``. Returns a :class:`LivePlane`."""
    s = _session()
    _flush(s)
    M = np.eye(2) if M is None else M
    p = {**_window(P), "matrix": _rows(M), **_settings(settings)}
    if "probe" in p and p["probe"] is not None:
        p["probe"] = [float(v) for v in p["probe"]]
    r = s.ex("math.linearPlane", **p)
    return LivePlane(r["id"], r.get("parts", {}), _rows(M))


def linear_map(obj, M, P=None, **settings) -> LiveEffect:
    r"""Push any art through the matrix ``M`` about the window's origin (``math.linearMap``): the art's box is the
    window (``P``'s when given: its centre and x range), curves kept exactly. Key ``t`` to move it along the path
    from the identity. Returns a :class:`LiveEffect`."""
    s = _session()
    _flush(s)
    p = {"ids": [obj.id if hasattr(obj, "id") else int(obj)], "matrix": _rows(M), **_settings(settings)}
    if P is not None and hasattr(P, "xa"):
        p.update({"cx": (P.xa + P.xb) / 2, "cy": (P.ya + P.yb) / 2, "span": P.xb - P.xa})
    r = s.ex("math.linearMap", **p)
    return LiveEffect(r["ids"][0], LINEAR)


def eigen(M) -> dict:
    """What a 2×2 or 3×3 matrix does, from the engine (``math.eigen``): ``kind``, ``values``, ``lines``, ``det``,
    ``svd``, ``polar``, ``log`` …"""
    return _session().ex("math.eigen", matrix=_rows(M))


def matrix_path(M, t=None, path: str = "auto", start=None) -> dict:
    """The matrices along the engine's path from ``start`` (the identity) to ``M`` at ``t`` (a number or a list):
    ``{path, note, matrices, det}`` (``math.matrixPath``)."""
    p = {"to": _rows(M), "path": path}
    if start is not None:
        p["from"] = _rows(start)
    if t is not None:
        p["t"] = [float(v) for v in np.atleast_1d(t)]
    return _session().ex("math.matrixPath", **p)


# ---------------------------------------------------------------- constructions and proofs
CONSTRUCTION = "math.construction"
PART = "math.constructionPart"


def _style(style: dict, point: bool = False) -> dict:
    """The Python construction's style keywords as the engine's (``col``, ``w``, ``fill``, ``dash``, ``r``…)."""
    out = {}
    for k, v in style.items():
        if v is None:
            continue
        if k == "col":
            out["fill" if point else "stroke"] = v
        elif k == "w":
            out["width"] = float(v)
        elif k == "dash":
            out["dash"] = bool(v)
        elif k in ("fill", "stroke", "width", "opacity", "r", "label", "show", "radius", "arcs", "right", "offset",
                   "digits", "x", "y"):
            out[k] = list(v) if isinstance(v, tuple) else v
    return out


class LiveConstruction(LiveEffect):
    r"""A construction in the document (:func:`construction`): a clip group with a Construction effect whose members
    are drawn from it every frame, so moving a free point (:meth:`move`, a key, or a drag on the canvas) moves
    everything built from it. The builders mirror :class:`~splinx.math.construct.Construction` and return the new
    object's name, which later builders take as input:

        G = sm.construction(P)
        A, B = G.point(-2, 0, "A"), G.point(2, 0, "B")
        c = G.circle(A, B)
        X = G.intersect(c, G.circle(B, A), 0, "X")
        G.move("B", t=None, x=3, at=2)          # keyed: B slides to x = 3 by 2 s, X follows

    ``parts`` maps each object to its members' ids (``shape``, ``label``, ``sector``)."""

    def __init__(self, oid: int, parts: dict):
        super().__init__(oid, CONSTRUCTION)
        self.parts = dict(parts)
        self._n = 0

    # ------------------------------------------------------------ building
    def _name(self, label):
        if label:
            return str(label)
        self._n += 1
        return f"o{self._n}"

    def add(self, name: str, kind: str, of=(), style=None, **params) -> str:
        """Add one object ``{kind, of, …}`` (``math.construction.add``) and return its name."""
        d = {"kind": kind, "of": [str(o) for o in of], **params}
        if style:
            d["style"] = style
        s = _session()
        _flush(s)
        r = s.ex("math.construction.add", id=self.id, objects={name: d})
        self.parts = r.get("parts", self.parts)
        return name

    def point(self, x, y, label=None, **style) -> str:
        """A free point (keyable: ``key(name, "x", t, v)``)."""
        return self.add(self._name(label), "point", (), _style(style, True), x=float(x), y=float(y))

    def on(self, obj, t, label=None, **style) -> str:
        """A point on a circle (``t`` radians), an arc or a line (0 at its first point, 1 at its second)."""
        return self.add(self._name(label), "on", (obj,), _style(style, True), t=float(t))

    def midpoint(self, A, B, label=None, **style) -> str:
        return self.add(self._name(label), "midpoint", (A, B), _style(style, True))

    def foot(self, Q, line, label=None, **style) -> str:
        return self.add(self._name(label), "foot", (Q, line), _style(style, True))

    def intersect(self, a, b, which: int = 0, label=None, **style) -> str:
        """An intersection of two lines or circles; ``which`` keeps its branch while the figure moves."""
        return self.add(self._name(label), "intersect", (a, b), _style(style, True), which=int(which))

    def centroid(self, A, B, C, label=None, **style) -> str:
        return self.add(self._name(label), "centroid", (A, B, C), _style(style, True))

    def circumcenter(self, A, B, C, label=None, **style) -> str:
        return self.add(self._name(label), "circumcenter", (A, B, C), _style(style, True))

    def orthocenter(self, A, B, C, label=None, **style) -> str:
        return self.add(self._name(label), "orthocenter", (A, B, C), _style(style, True))

    def incenter(self, A, B, C, label=None, **style) -> str:
        return self.add(self._name(label), "incenter", (A, B, C), _style(style, True))

    def line(self, A, B, label=None, **style) -> str:
        return self.add(self._name(label), "line", (A, B), _style(style))

    def segment(self, A, B, label=None, **style) -> str:
        return self.add(self._name(label), "segment", (A, B), _style(style))

    def ray(self, A, B, label=None, **style) -> str:
        return self.add(self._name(label), "ray", (A, B), _style(style))

    def perpendicular(self, line, Q, label=None, **style) -> str:
        return self.add(self._name(label), "perpendicular", (line, Q), _style(style))

    def parallel(self, line, Q, label=None, **style) -> str:
        return self.add(self._name(label), "parallel", (line, Q), _style(style))

    def bisector(self, A, B, label=None, **style) -> str:
        return self.add(self._name(label), "bisector", (A, B), _style(style))

    def angle_bisector(self, A, V, B, label=None, **style) -> str:
        return self.add(self._name(label), "angleBisector", (A, V, B), _style(style))

    def tangent(self, circle, P, which: int = 0, label=None, **style) -> str:
        """A tangent from ``P`` to ``circle`` (from a point on it: the tangent there)."""
        return self.add(self._name(label), "tangent", (circle, P), _style(style), which=int(which))

    def circle(self, center, through, label=None, **style) -> str:
        """The circle about ``center`` through a point, or of radius ``through`` (a number)."""
        if isinstance(through, (int, float, np.floating)):
            return self.add(self._name(label), "circle", (center,), _style(style), r=float(through))
        return self.add(self._name(label), "circle", (center, through), _style(style))

    def circumcircle(self, A, B, C, label=None, **style) -> str:
        return self.add(self._name(label), "circumcircle", (A, B, C), _style(style))

    def incircle(self, A, B, C, label=None, **style) -> str:
        return self.add(self._name(label), "incircle", (A, B, C), _style(style))

    def arc(self, O, A, B, label=None, **style) -> str:
        """The arc about ``O`` from ``A`` counter-clockwise to the ray ``O B``."""
        return self.add(self._name(label), "arc", (O, A, B), _style(style))

    def polygon(self, *points, label=None, **style) -> str:
        return self.add(self._name(label), "polygon", points, _style(style))

    def reflect(self, obj, mirror, label=None, **style) -> str:
        """``obj`` reflected in a line, or turned half way round a point."""
        return self.add(self._name(label), "reflect", (obj, mirror), _style(style))

    def rotate(self, obj, center, angle: float, label=None, **style) -> str:
        """``obj`` turned ``angle`` degrees about ``center`` (keyable: ``key(name, "angle", …)``)."""
        return self.add(self._name(label), "rotate", (obj, center), _style(style), angle=float(angle))

    def translate(self, obj, A, B, t: float = 1.0, label=None, **style) -> str:
        """``obj`` moved by ``t`` times the vector from ``A`` to ``B`` (keyable ``t``)."""
        return self.add(self._name(label), "translate", (obj, A, B), _style(style), t=float(t))

    def angle(self, A, V, B, label=None, readout: bool = False, arcs: int = 1, **style) -> str:
        """The angle $AVB$: arcs (a square when right) and a wedge; ``readout`` labels it with its degrees."""
        st = _style(style)
        st["arcs"] = int(arcs)
        name = self._name(label)
        if readout:
            st["label"] = f"{{{name}}}"
        return self.add(name, "angle", (A, V, B), st)

    def length(self, A, B=None, label=None, **style) -> str:
        return self.add(self._name(label), "length", (A,) if B is None else (A, B), _style(style))

    def area(self, obj, label=None, **style) -> str:
        return self.add(self._name(label), "area", (obj,), _style(style))

    def calc(self, expr: str, label=None, **style) -> str:
        """A formula of measures by name (``"a + b + g"``); its label shows the value."""
        return self.add(self._name(label), "calc", (), _style(style), expr=expr)

    def locus(self, point, driver, start: float, end: float, n: int = 240, trace: bool = False, param: str = "t",
              label=None, **style) -> str:
        """The path of ``point`` while ``param`` of ``driver`` (a free point's ``x``/``y``, an on-point's ``t``)
        runs from ``start`` to ``end``; ``trace`` draws it only up to the driver's value now."""
        return self.add(self._name(label), "locus", (point, driver), _style(style), param=param, **{"from": float(start)},
                        to=float(end), n=int(n), trace=bool(trace))

    def equal_ticks(self, seg, n: int = 1, B=None, label=None, **style) -> str:
        return self.add(self._name(label), "ticks", (seg,) if B is None else (seg, B), _style(style), n=int(n))

    def parallel_marks(self, seg, n: int = 1, B=None, label=None, **style) -> str:
        return self.add(self._name(label), "parallelMarks", (seg,) if B is None else (seg, B), _style(style), n=int(n))

    # ------------------------------------------------------------ moving and asking
    def move(self, name: str, x=None, y=None, t=None, angle=None, to=None, at: float | None = None,
             ease: str | None = None) -> dict:
        """Move a free number (``math.construction.move``); ``to`` is a page point (a point on a circle or line goes
        to the nearest place on it); with ``at`` the numbers are keyed there."""
        p = {"id": self.id, "name": name}
        for k, v in (("x", x), ("y", y), ("t", t), ("angle", angle)):
            if v is not None:
                p[k] = float(v)
        if to is not None:
            p["to"] = [float(to[0]), float(to[1])]
        if at is not None:
            p["at"] = float(at)
        if ease is not None:
            p["ease"] = ease
        s = _session()
        _flush(s)
        return s.ex("math.construction.move", **p)

    def key(self, name: str, param: str, t: float, value: float, ease: str | None = None) -> dict:
        """Key a free number: ``key("A", "x", 1.5, 2.0)`` (``effect:math.construction:/objects/A/x``)."""
        from ..anim import keys
        return keys.key(self.id, f"effect:{CONSTRUCTION}:/objects/{name}/{param}", t, value, ease)

    def reveal(self, name: str, t: float, duration: float = 0.9, ease: str = "smooth") -> None:
        """Draw ``name``'s members on from ``t`` over ``duration`` (keys of their ``draw``)."""
        from ..anim import keys
        for mid in self.parts.get(name, {}).values():
            keys.key(mid, f"effect:{PART}:/draw", t, 0.0, ease)
            keys.key(mid, f"effect:{PART}:/draw", t + duration, 1.0)

    def values(self) -> dict:
        """Every object's value now (``math.construction.list``)."""
        return _session().ex("math.construction.list", id=self.id)["values"]

    def proof(self, steps, **opts) -> dict:
        """Play a proof on this construction (``math.proof``): steps as dicts with ``kind``, ``statement``, ``show``,
        ``mark``, ``highlight``, ``hide``, ``move``, ``t`` | ``word`` | ``say`` and ``at``, ``duration``."""
        s = _session()
        _flush(s)
        return s.ex("math.proof", id=self.id, steps=list(steps), **_settings(opts))

    def __repr__(self) -> str:
        return f"LiveConstruction({self.id}, {len(self.parts)} objects)"


def construction(P, objects: dict | None = None, **settings) -> LiveConstruction:
    r"""Place a construction on a Plot's box over its window (or a rect ``(x, y, w, h)``), as the app's Construction
    effect (``math.construction.create``). ``objects`` may define everything at once (``{name: {kind, of, …}}``);
    the builders of :class:`LiveConstruction` add more. Settings: ``theme`` ("dark", "light"), ``background``,
    ``labels``, ``line_width``, ``point_size``, ``label_size``."""
    s = _session()
    _flush(s)
    r = s.ex("math.construction.create", **_window(P), objects=objects or {}, **_settings(settings))
    return LiveConstruction(r["id"], r.get("parts", {}))


def construction_eval(objects: dict, set: dict | None = None) -> dict:
    """Every object of a construction worked out by the engine, without a document (``math.construction.eval``)."""
    p = {"objects": objects}
    if set:
        p["set"] = set
    return _session().ex("math.construction.eval", **p)["values"]


def proof_template(name: str, **settings) -> dict:
    """A classical proof ready to play (``math.proof.template``): ``"thales"``, ``"angleSum"``, ``"pythagoras"``,
    ``"inscribedAngle"``; ``narrate=True`` says a line per step and starts each on its word. Returns ``{id,
    equation, steps, end, readouts}``."""
    s = _session()
    _flush(s)
    return s.ex("math.proof.template", name=name, **_settings(settings))


# ---------------------------------------------------------------- flows
FIELD = "math.field"
FLOW = "math.flow"
FLOW3D = "math.flow3d"
SEPARATION = "math.separationPlot"


def _field_text(f):
    """A field as the engine's text: a string as it is, a pair or triple of component strings bracketed."""
    if f is None or isinstance(f, str):
        return f
    return "[" + ", ".join(str(c) for c in f) + "]"


def _field_args(f, preset, settings) -> dict:
    p = _settings(settings)
    if f is not None:
        p["f"] = _field_text(f)
    if preset is not None:
        p["preset"] = preset
    return p


class LiveField(LiveEffect):
    r"""A phase portrait in the document (:func:`vector_field`): a clip group with a Vector Field effect whose members
    are drawn from the field every frame. ``parts`` names the members (``"Stream lines 1"`` slow … ``"Separatrices"``,
    ``"Stable points"``, ``"Trajectory 1"``) by id; ``points`` are the fixed points the engine found (as
    :func:`field_fixed_points` gives them). Key a parameter (``V.key("damping", t, v)``), ``"time"``, ``"phase"``
    (streaks) or ``"draw"`` (stream lines growing); :meth:`grow` reveals a trajectory."""

    def __init__(self, oid: int, parts: dict, points: list, params=()):
        super().__init__(oid, FIELD, params)
        self.parts = dict(parts)
        self.points = list(points)

    def grow(self, name: str = "Trajectory 1", at: float = 0.0, duration: float = 2.0, ease: str | None = "smooth") -> "LiveField":
        """Draw a member (a trajectory, the separatrices, a nullcline) from nothing to whole over ``duration``."""
        from ..anim import keys
        oid = self.parts[name]
        keys.key(oid, "effect:math.fieldPart:/draw", at, 0.0, ease)
        keys.key(oid, "effect:math.fieldPart:/draw", at + float(duration), 1.0, ease)
        return self

    def set(self, **settings) -> "LiveField":
        """Change settings of the Vector Field effect (merged into it)."""
        s = _session()
        _flush(s)
        s.ex("effect.setParams", ids=[self.id], index=0, params=_settings(settings))
        return self

    def __repr__(self) -> str:
        return f"LiveField({self.id}, {len(self.parts)} members, {len(self.points)} fixed points)"


def vector_field(P, f=None, preset: str | None = None, **settings) -> LiveField:
    r"""Place a phase portrait of the plane field ``f`` (text ``"[u, v]"`` in x, y, t, or two component strings) or a
    ``preset`` on a Plot's box over its window (or a rect ``(x, y, w, h)``, the preset's window), as the app's Vector
    Field effect (``math.field``): even-spaced stream lines coloured by speed with arrows, dashed nullclines, fixed
    points classified by the Jacobian, separatrices. Keywords: the field's parameters (``damping=0.3``), ``spacing``,
    ``bands``, ``arrow_gap``, ``streaks``, ``quiver``, ``eigen``, ``trajectories=[(x, y), …]``, ``duration``,
    ``theme`` ("dark", "light"), ``nullclines``, ``separatrices``, ``points``, ``streamlines``, ``arrows``. Returns a
    :class:`LiveField`."""
    s = _session()
    _flush(s)
    p = {**_window(P), **_field_args(f, preset, settings)}
    if "trajectories" in p and p["trajectories"] is not None:
        p["trajectories"] = [[float(a), float(b)] for a, b in p["trajectories"]]
    r = s.ex("math.field", **p)
    return LiveField(r["id"], r.get("parts", {}), r.get("points", []), r.get("params", []))


def flow_particles(P=None, f=None, preset: str | None = None, over=None, **settings) -> LiveEffect:
    r"""Particles carried by a plane field as the app's Flowing Particles effect (``math.flow``): ``count`` dots or
    comets (``trail`` time units long), born at seeded places every ``life`` time units, moved by RK4 steps, so every
    frame is the same each time it is drawn (on the GPU on the canvas, on the CPU in exports). On a Plot's box and
    window, a rect, or ``over`` a :class:`LiveField` (its field, parameters and window). The flow's clock follows the
    Timeline (``rate`` scales it). Keywords: ``count``, ``life``, ``trail``, ``dt``, ``seed``, ``seeds`` ("region",
    "grid", "ball", "points"), ``ball_x``, ``ball_y``, ``radius``, ``points``, ``size``, ``tail_width``, ``colors``,
    ``speed_max``, ``blend`` ("normal", "add"), ``fade``. Returns a :class:`LiveEffect`."""
    s = _session()
    _flush(s)
    p = _field_args(f, preset, settings)
    if over is not None:
        p["over"] = int(over.id if hasattr(over, "id") else over)
    elif P is not None:
        p.update(_window(P))
    if "points" in p and p["points"] is not None:
        p["points"] = [[float(a), float(b)] for a, b in p["points"]]
    r = s.ex("math.flow", **p)
    return LiveEffect(r["ids"][0], FLOW, r.get("params", []))


class LiveAttractor:
    r"""A system in space in a 3D scene (:func:`attractor`): ``id`` is the scene group, ``members`` its trajectories
    (``"Trajectory"``, or ``"Trajectory A"`` and ``"B"`` with ``pair``, or ``"Cloud"``) by id."""

    def __init__(self, oid: int, members: dict, params=()):
        self.id = int(oid)
        self.members = dict(members)
        self.params = list(params)

    def key(self, name: str, t: float, value: float, ease: str | None = None) -> list:
        """Key a number of every member's Flow in Space effect (``"rho"``, ``"time"``, ``"unit"`` …)."""
        from ..anim import keys
        return [keys.key(m, f"effect:{FLOW3D}:/{_camel(name)}", t, value, ease) for m in self.members.values()]

    def orbit(self, t0: float, t1: float, a0: float, a1: float, ease: str | None = None) -> None:
        """Turn the camera about the vertical from ``a0`` to ``a1`` degrees between ``t0`` and ``t1`` s."""
        from ..anim import keys
        keys.key(self.id, "effect:threeD.scene:/rotateZ", t0, a0, ease)
        keys.key(self.id, "effect:threeD.scene:/rotateZ", t1, a1, ease)

    def __repr__(self) -> str:
        return f"LiveAttractor({self.id}, {list(self.members)})"


def attractor(preset: str = "lorenz", f=None, **settings) -> LiveAttractor:
    r"""A system in space drawn in a 3D scene (``math.flow3d``): the trajectory from ``start`` drawing itself as the
    Timeline plays (``mode="trajectory"``, a fading tail cut into depth-sorted pieces) or a ``cloud`` of ``count``
    comets from a small ball. ``pair=1e-5`` (or ``(dx, dy, dz)``) adds a second trajectory that far away, ``orbit``
    turns the camera (degrees per second), ``scene`` adds to an existing scene. The system's parameters are keywords
    (``rho=28``). Returns a :class:`LiveAttractor`."""
    s = _session()
    _flush(s)
    p = _field_args(f, None if f is not None else preset, settings)
    for k in ("start", "centre", "pair", "origin"):
        if k in p and isinstance(p[k], (tuple, list, np.ndarray)):
            p[k] = [float(v) for v in p[k]]
    r = s.ex("math.flow3d", **p)
    return LiveAttractor(r["id"], r.get("members", {}), r.get("params", []))


def separation_plot(rect=None, preset: str = "lorenz", f=None, **settings) -> dict:
    r"""The distance between two trajectories that start ``delta`` apart, on a log scale against time, drawn up to the
    Timeline's time with the dashed line of growth at the largest Lyapunov exponent (``math.separationPlot``).
    ``rect`` is ``(x, y, w, h)``. Returns ``{id, lyapunov, final}``."""
    s = _session()
    _flush(s)
    p = _field_args(f, None if f is not None else preset, settings)
    if rect is not None:
        x, y, w, h = rect
        p.update({"x": x, "y": y, "width": w, "height": h})
    for k in ("start", "delta"):
        if k in p and isinstance(p[k], (tuple, list, np.ndarray)):
            p[k] = [float(v) for v in p[k]]
    return s.ex("math.separationPlot", **p)


def field_integrate(f=None, start=None, t1: float = 10.0, preset: str | None = None, method: str = "rk4", **opts) -> tuple:
    r"""Integrate a field with the engine (``math.integrate``): RK4 with a fixed step (``dt``) or adaptive ``"rk45"``
    (``tol``). Returns ``(t, points)`` as arrays."""
    p = {**_field_args(f, preset, {}), "t1": float(t1), "method": method}
    if start is not None:
        p["start"] = [float(v) for v in start]
    params = {k: v for k, v in opts.items() if k not in ("dt", "tol", "every", "t0")}
    p.update({k: float(v) for k, v in opts.items() if k in ("dt", "tol", "every", "t0")})
    if params:
        p["params"] = _settings(params)
    r = _session().ex("math.integrate", **p)
    return np.array(r["t"]), np.array(r["points"])


def field_fixed_points(f=None, box=None, preset: str | None = None, nullclines: bool = False, separatrices: bool = False,
                       **params) -> dict:
    r"""The fixed points of a plane field from the engine (``math.fixedPoints``), each with ``name`` ("stable spiral",
    "saddle" …), ``kind``, ``stable``, ``trace``, ``det``, ``jacobian`` and eigenvalues; with ``nullclines`` and
    ``separatrices`` the curves too. ``box`` is (x0, y0, x1, y1)."""
    p = {**_field_args(f, preset, {}), "nullclines": nullclines, "separatrices": separatrices}
    if box is not None:
        p["window"] = [float(v) for v in box]
    if params:
        p["params"] = _settings(params)
    return _session().ex("math.fixedPoints", **p)


def field_streamlines(f=None, box=None, spacing: float | None = None, preset: str | None = None, t: float = 0.0,
                      **params) -> list:
    r"""Evenly spaced stream lines of a plane field from the engine (``math.streamlines``, Jobard–Lefer): a list of
    (k, 2) arrays in data units, no two lines closer than half of ``spacing`` (data units; default a thirtieth of the
    box), each in the field's direction."""
    p = {**_field_args(f, preset, {}), "t": float(t)}
    if box is not None:
        p["window"] = [float(v) for v in box]
    if spacing is not None:
        p["spacing"] = float(spacing)
    if params:
        p["params"] = _settings(params)
    return [np.array(l) for l in _session().ex("math.streamlines", **p)["lines"]]


def separation(preset: str = "lorenz", f=None, delta=(1e-8, 0.0, 0.0), t1: float = 30.0, start=None, **params) -> dict:
    r"""Two trajectories ``delta`` apart side by side (``math.separation``): ``{t, distance, log10, lyapunov,
    doubling}``."""
    p = {**_field_args(f, None if f is not None else preset, {}), "delta": [float(v) for v in delta], "t1": float(t1)}
    if start is not None:
        p["start"] = [float(v) for v in start]
    if params:
        p["params"] = _settings(params)
    return _session().ex("math.separation", **p)
