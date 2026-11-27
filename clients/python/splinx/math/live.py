r"""Live complex functions: the app's native domain colouring and conformal map, made from a script.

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

Settings are the effects' parameters (``sx.help("math.live")``), in snake_case or camelCase: ``palette``
("splinx", "perceptual", "classic"), ``modulus`` ("lines", "shade", "none"), ``base``, ``phase_lines``,
``line_width``, ``strength``, ``brightness``, ``background``, ``marks``, ``mark_color``, ``functions`` and ``step``
(a sequence of functions, blended), and for the map ``homotopy`` ("linear", "power", "custom"), ``k``,
``tolerance``, ``clip``.
"""
from __future__ import annotations

import re

import numpy as np

__all__ = ["LiveEffect", "live_domain", "conformal_grid", "conformal_map", "ceval", "zeros_poles"]

DOMAIN = "math.domainColor"
MAP = "math.conformalMap"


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
        cmd = "math.domainColor" if self.effect == DOMAIN else "math.conformalMap"
        s.ex(cmd, ids=[self.id], **_settings(settings))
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
