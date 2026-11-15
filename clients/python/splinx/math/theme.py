r"""The look of the mathematics pack, with colour roles on the dark lecture palette and a cyclic phase colour loop.

Every figure of ``splinx.math`` takes its colours from one theme, so that the same role always has the same
colour across plots, maps and animations. This module defines those roles, lets a script override them for
everything drawn after, and provides the colour loops for phases (complex arguments) and densities used by
:mod:`~splinx.math.domain`, :mod:`~splinx.math.dynamics` and ``splinx.math.prob``.

    sm.math_theme()                       # the current roles (a Theme): bg, ink, soft, sky, violet, lilac, …
    sm.math_theme(bg="#FFFFFF", ink="#1F1F1F")   # override roles for everything drawn after
    sm.phase_colors(np.angle(w))          # hex colours of phases (sky, lilac, violet, deep and back to sky)
    sm.density_colors(v)                  # densities in [0, 1] to hex (background, deep, violet, sky, lilac)

Sky marks positive orientation ($\det > 0$, $\hat\imath$), violet negative ($\det < 0$, $\hat\jmath$), and in
the phase loop the positive reals ($\arg = 0$), the loop running sky, lilac, violet, deep counter-clockwise. No
orange, no red.
"""
from __future__ import annotations

from dataclasses import dataclass, fields, replace

import numpy as np

__all__ = ["Theme", "math_theme", "phase_colors", "density_lut", "density_colors"]


@dataclass(frozen=True)
class Theme:
    """The colour roles of the mathematics pack, as hex strings.

    ``pos`` and ``neg``: positive and negative orientation and sign; ``i``, ``j``, ``k``: the basis vectors;
    ``eigen``: eigenlines; ``grid``, ``major``, ``axis``: the plane."""

    bg: str = "#08072A"
    ink: str = "#ECE9FF"
    soft: str = "#9C9AE8"
    sky: str = "#1EAAF3"
    violet: str = "#6B67EE"
    lilac: str = "#C9C6FF"
    deep: str = "#1B3F8F"
    grid: str = "#22205A"
    major: str = "#3B3990"
    axis: str = "#9C9AE8"
    ghost: str = "#2A2866"
    pos: str = "#1EAAF3"
    neg: str = "#6B67EE"
    i: str = "#1EAAF3"
    j: str = "#6B67EE"
    k: str = "#C9C6FF"
    eigen: str = "#1EAAF3"
    panel: str = "#110F3A"


DARK = Theme()
_CURRENT = [DARK]


def math_theme(theme: Theme | None = None, **roles) -> Theme:
    """Return the current theme, or set some of its roles for everything drawn after.

    With ``roles`` (``bg="#fff"``, ``sky=…``) or a whole ``theme`` it sets the theme for everything drawn after and
    returns it; to reset to the default, pass ``sm.Theme()``."""
    if theme is not None or roles:
        base = theme if theme is not None else _CURRENT[0]
        unknown = set(roles) - {f.name for f in fields(Theme)}
        if unknown:
            raise ValueError(f"unknown theme roles: {sorted(unknown)}")
        _CURRENT[0] = replace(base, **roles)
    return _CURRENT[0]


def T() -> Theme:
    """Shorthand for the current theme (inside the pack)."""
    return _CURRENT[0]


# ---------------------------------------------------------------- the phase loop
def _hex_rgb(c: str) -> np.ndarray:
    return np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)], float) / 255


def _oklab(rgb):
    from ..anim.morphs import _to_oklab
    return _to_oklab(np.asarray(rgb, float))


def _rgb(lab):
    from ..anim.morphs import _from_oklab
    return _from_oklab(lab)


_LUTS: dict = {}


def phase_lut(n: int = 256, stops=None) -> np.ndarray:
    r"""A table of colours around the cyclic phase loop, mixed in OKLab.

    Returns ``n`` RGB colours (uint8, $n \times 3$) around the loop sky, lilac, violet, deep and back to sky. The phase
    $\varphi$ (mod $2\pi$) is entry $\lfloor n\varphi / 2\pi \rfloor$, so argument 0 (the positive reals) is sky."""
    t = math_theme()
    stops = tuple(stops or (t.sky, t.lilac, t.violet, t.deep))
    key = (n, stops)
    if key in _LUTS:
        return _LUTS[key]
    labs = np.array([_oklab(_hex_rgb(c)) for c in stops])
    m = len(stops)
    # a closed polyline through the stops in OKLab, walked at an even perceptual speed
    loop = np.vstack([labs, labs[:1]])
    seg = np.linalg.norm(np.diff(loop, axis=0), axis=1)
    at = np.r_[0.0, np.cumsum(seg)]
    s = np.arange(n) / n * at[-1]
    lab = np.stack([np.interp(s, at, loop[:, c]) for c in range(3)], 1)
    rgb = np.array([_rgb(c) for c in lab])
    out = np.clip(np.round(rgb * 255), 0, 255).astype(np.uint8)
    _LUTS[key] = out
    return out


def phase_colors(phase, n: int = 256):
    r"""Map phases in radians to hex colours on the cyclic phase loop.

    Phases (any shape, numbers or arrays) go on the loop sky, lilac, violet, deep and back to sky, argument 0 sky
    ($-\pi$ and $\pi$ the same colour). One number gives one hex string, an array a list (flattened)."""
    lut = phase_lut(n)
    p = np.asarray(phase, float)
    k = (np.floor(np.mod(p, 2 * np.pi) / (2 * np.pi) * n).astype(int)) % n
    hexes = ["#%02X%02X%02X" % tuple(c) for c in lut[k.ravel()]]
    return hexes[0] if p.ndim == 0 else hexes


# ---------------------------------------------------------------- the density ramp
def density_lut(n: int = 256, stops=None) -> np.ndarray:
    r"""A table of colours for densities, from the background up to the densest, mixed in OKLab.

    Returns ``n`` RGB colours (uint8, $n \times 3$) from the background up through deep, violet, sky and lilac, at an
    even perceptual speed: entry 0 is the background (no mass), entry $n - 1$ the densest. For densities, iso-bands
    and rasters (``splinx.math.prob``)."""
    t = math_theme()
    stops = tuple(stops or (t.bg, t.deep, t.violet, t.sky, t.lilac))
    key = ("density", n, stops)
    if key in _LUTS:
        return _LUTS[key]
    labs = np.array([_oklab(_hex_rgb(c)) for c in stops])
    seg = np.linalg.norm(np.diff(labs, axis=0), axis=1)
    at = np.r_[0.0, np.cumsum(seg)]
    s = np.linspace(0.0, at[-1], n)
    lab = np.stack([np.interp(s, at, labs[:, c]) for c in range(3)], 1)
    rgb = np.array([_rgb(c) for c in lab])
    out = np.clip(np.round(rgb * 255), 0, 255).astype(np.uint8)
    _LUTS[key] = out
    return out


def density_colors(v, n: int = 256):
    """Map values in the unit interval to hex colours on the density ramp.

    Values ``v`` in $[0, 1]$ (clipped) are looked up on :func:`density_lut`: 0 the background, 1 the densest. One
    number gives one hex string, an array a list (flattened)."""
    lut = density_lut(n)
    a = np.asarray(v, float)
    k = np.clip(np.round(np.nan_to_num(a) * (n - 1)), 0, n - 1).astype(int)
    hexes = ["#%02X%02X%02X" % tuple(c) for c in lut[k.ravel()]]
    return hexes[0] if a.ndim == 0 else hexes
