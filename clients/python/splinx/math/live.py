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

Settings are the effects' parameters (``sx.help("math.live")``), in snake_case or camelCase: ``palette``
("splinx", "perceptual", "classic"), ``modulus`` ("lines", "shade", "none"), ``base``, ``phase_lines``,
``line_width``, ``strength``, ``brightness``, ``background``, ``marks``, ``mark_color``, ``functions`` and ``step``
(a sequence of functions, blended), and for the map ``homotopy`` ("linear", "power", "custom"), ``k``,
``tolerance``, ``clip``.
"""
from __future__ import annotations

import re

import numpy as np

__all__ = ["LiveEffect", "live_domain", "conformal_grid", "conformal_map", "ceval", "zeros_poles", "LivePlane", "linear_plane",
           "linear_map", "eigen", "matrix_path"]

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
