"""Domain colouring: a complex function painted by the phase of its values (the cyclic loop sky → lilac → violet →
deep → sky), its modulus as contour lines |f| = 2^k (or a shade rising between them), on a plot's window.

    P = sx.Plot(0, 0, 480, 270, (-2.4, 2.4), (-1.35, 1.35))
    sm.domain_color(P, lambda z: (z**2 - 1) / (z**2 + 1))      # a raster, quick enough to redraw every frame
    rgb = sm.domain_rgb(P, f, res=1.0)                         # just the pixels (uint8, rows top to bottom)

Phase φ = arg f(z) ∈ (−π, π] picks the colour (φ = 0 sky, ±π deep); around a zero of order k the loop runs k times
counter-clockwise, around a pole k times clockwise. Modulus lines are drawn a constant width in pixels: their
spacing comes from |∇ log|f|| = |f′/f| (the same as |∇ arg f|, by Cauchy–Riemann), and where they would crowd
closer than a few pixels (near a zero or a pole) they fade out instead of turning into a smudge.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from .theme import T, _hex_rgb, phase_lut

__all__ = ["domain_color", "domain_rgb"]

_GRIDS: dict = {}


def _grid(P, nx: int, ny: int):
    """Pixel centres of P's window as complex numbers, rows top (y high) to bottom; cached."""
    key = (P.xa, P.xb, P.ya, P.yb, nx, ny)
    z = _GRIDS.get(key)
    if z is None:
        if len(_GRIDS) > 16:
            _GRIDS.clear()
        x = P.xa + (np.arange(nx) + 0.5) / nx * (P.xb - P.xa)
        y = P.yb - (np.arange(ny) + 0.5) / ny * (P.yb - P.ya)
        z = _GRIDS[key] = x[None, :] + 1j * y[:, None]
    return z


def _auto_res() -> float:
    """Pixels per pt: 1 while previewing; when frames are rendered for a file, the render's scale (at most 2.5)."""
    from ..anim import export as _ex
    job = getattr(_ex, "_MP4_JOB", None)
    if job is not None:
        return float(min(2.5, max(1.0, job[2])))
    return 1.0


def domain_rgb(P, f, res: float | str = "auto", modulus: str | None = "lines", base: float = 2.0,
               line_width: float = 1.1, strength: float = 0.55, phase_lines: int = 0, brightness: float = 0.92,
               stops=None) -> np.ndarray:
    """The domain colouring of ``f`` over ``P``'s window as an RGB uint8 array (rows top to bottom), ``res``
    pixels per pt ("auto": 1 while previewing, the render's scale up to 2.5 for a file). ``modulus``: "lines"
    (|f| = base^k darkened toward the background, ``line_width`` px wide, ``strength`` 0–1), "shade" (a sawtooth
    brightening from one level to the next), or None. ``phase_lines``: n > 0 adds lines where arg f is a multiple
    of 2π/n. ``stops``: the phase loop's colours (default the theme's sky, lilac, violet, deep)."""
    if res == "auto":
        res = _auto_res()
    nx, ny = max(2, int(round(P.w * res))), max(2, int(round(P.h * res)))
    z = _grid(P, nx, ny)
    with np.errstate(all="ignore"):
        w = np.asarray(f(z), complex)
    if w.shape != z.shape:
        w = np.broadcast_to(w, z.shape).astype(complex)
    lut = phase_lut(256, stops).astype(np.float32)
    ph = np.angle(w)
    k = ((ph + np.pi) * (256 / (2 * np.pi))).astype(np.int32)
    np.clip(k, 0, 255, out=k)
    rgb = lut[k]
    if brightness != 1.0:
        rgb *= brightness
    bad = ~np.isfinite(w)
    if modulus is not None or phase_lines:
        with np.errstate(all="ignore"):
            L = np.log(np.abs(w)).astype(np.float32)
        L[~np.isfinite(L)] = 0.0
        # |∇ ln|f|| in "levels per pixel" (np.gradient: per pixel along each axis)
        gy, gx = np.gradient(L)
        g = np.hypot(gx, gy)
        if modulus == "lines" or phase_lines:
            bg = np.asarray(_hex_rgb(T().bg) * 255, np.float32)
            dark = np.zeros(L.shape, np.float32)
            if modulus == "lines":
                q = L / np.log(base)  # in levels
                d = np.abs(q - np.round(q))
                gl = g / np.log(base)
                dark = np.maximum(dark, _coverage(d, gl, line_width))
            if phase_lines:
                q = (ph + np.pi) * (phase_lines / (2 * np.pi))
                d = np.abs(q - np.round(q))
                gl = g * (phase_lines / (2 * np.pi))  # |∇ arg f| = |∇ ln|f||
                dark = np.maximum(dark, _coverage(d, gl, line_width))
            a = (strength * dark)[..., None]
            rgb = rgb * (1 - a) + bg * a
        elif modulus == "shade":
            q = L / np.log(base)
            fr = (q - np.floor(q)).astype(np.float32)
            rgb *= (0.72 + 0.28 * fr)[..., None]
    rgb[bad] = np.asarray(_hex_rgb(T().bg) * 255, np.float32)
    return np.clip(rgb + 0.5, 0, 255).astype(np.uint8)


def _coverage(d, gl, width):
    """How much of a pixel a level line covers: ``d`` the distance to the nearest level (in levels), ``gl`` levels
    per pixel; lines ``width`` px wide, fading out where levels come closer than ~3 px."""
    with np.errstate(all="ignore"):
        px = d / np.maximum(gl, 1e-12)  # distance in pixels
        cov = np.clip(0.5 * width + 0.5 - px, 0, 1)
        spacing = 1.0 / np.maximum(gl, 1e-12)
        fade = np.clip((spacing - 2.5) / 3.0, 0, 1)
    return (cov * fade).astype(np.float32)


def domain_color(P, f, res: float | str = "auto", modulus: str | None = "lines", base: float = 2.0,
                 line_width: float = 1.1, strength: float = 0.55, phase_lines: int = 0, brightness: float = 0.92,
                 stops=None, name: str = "domain"):
    """Paint the domain colouring of ``f`` (numpy complex arrays in, out) over ``P``'s window: one image, smooth
    (the renderer blends its pixels), quick enough for every frame of an animation (see :func:`domain_rgb` for the
    options). Returns what was placed."""
    rgb = domain_rgb(P, f, res, modulus, base, line_width, strength, phase_lines, brightness, stops)
    return _draw.image(rgb, P.x0, P.y0, P.w, P.h, name, smooth=True)
