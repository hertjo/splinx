"""Colour arithmetic for deck palettes, with colour-space conversions, WCAG contrast and mixes.

The palettes of ``splinx.deck`` are derived and checked with these functions: conversions between hex strings,
sRGB, OKLab and OKLCh, the WCAG luminance and contrast ratio, and mixes that match the LaTeX colour package's
``a!t!b`` notation or blend perceptually in OKLab.

Everything works on plain floats (sRGB in 0..1) so it has no dependency beyond numpy, and the same numbers come
out on every platform.
"""
from __future__ import annotations

import math
import re

import numpy as np

__all__ = ["hex_rgb", "rgb_hex", "oklab", "oklab_rgb", "oklch", "oklch_hex", "luminance", "contrast", "mix",
           "is_hex", "normalize_hex", "in_gamut"]

_HEX = re.compile(r"#?([0-9A-Fa-f]{6}|[0-9A-Fa-f]{3})")


def is_hex(s) -> bool:
    """Whether ``s`` is a hex colour string of three or six digits, with or without ``#``."""
    return isinstance(s, str) and _HEX.fullmatch(s.strip()) is not None


def normalize_hex(s: str) -> str:
    """Normalises a hex colour to the form ``"#AABBCC"``.

    ``"#abc"``, ``"aabbcc"`` and ``"#AABBCC"`` all give ``"#AABBCC"``; anything else raises ``ValueError``."""
    if not is_hex(s):
        raise ValueError(f"not a hex colour: {s!r} (want #RRGGBB)")
    h = s.strip().lstrip("#")
    if len(h) == 3:
        h = "".join(c * 2 for c in h)
    return "#" + h.upper()


def hex_rgb(s: str) -> tuple:
    """A hex colour as an sRGB triple with components from 0 to 1."""
    h = normalize_hex(s)
    return tuple(int(h[i:i + 2], 16) / 255 for i in (1, 3, 5))


def rgb_hex(rgb) -> str:
    """An sRGB triple with components from 0 to 1 (clipped) as a hex colour ``"#RRGGBB"``."""
    return "#" + "".join(f"{int(round(min(1.0, max(0.0, float(c))) * 255)):02X}" for c in rgb)


def _lin(c):
    c = np.asarray(c, float)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def _gam(c):
    c = np.asarray(c, float)
    return np.where(c <= 0.0031308, 12.92 * c, 1.055 * np.abs(c) ** (1 / 2.4) * np.sign(c) - 0.055)


_M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929],
                [0.2119034982, 0.6806995451, 0.1073969566],
                [0.0883024619, 0.2817188376, 0.6299787005]])
_M2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468],
                [1.9779984951, -2.4285922050, 0.4505937099],
                [0.0259040371, 0.7827717662, -0.8086757660]])
_M2i = np.linalg.inv(_M2)
_M1i = np.linalg.inv(_M1)


def oklab(rgb):
    """Converts sRGB colours with components from 0 to 1 to OKLab.

    Both arrays have shape ``(…, 3)``, so this works on one colour or an array of them. In OKLab, $L$ lies in
    $[0, 1]$ and $a$ and $b$ lie roughly within $\\pm 0.4$."""
    c = _lin(rgb)
    return np.cbrt(c @ _M1.T) @ _M2.T


def _oklab_linear(lab):
    lms = np.asarray(lab, float) @ _M2i.T
    return (lms ** 3) @ _M1i.T


def in_gamut(lab, eps: float = 1e-4) -> bool:
    """Whether an OKLab colour lies in the sRGB gamut, up to a tolerance ``eps``."""
    c = _oklab_linear(lab)
    return bool(np.all(c >= -eps) and np.all(c <= 1 + eps))


def oklab_rgb(lab):
    """Converts OKLab colours to sRGB with components from 0 to 1, clipped to the gamut."""
    return np.clip(_gam(np.clip(_oklab_linear(lab), 0, 1)), 0, 1)


def oklch(s: str) -> tuple:
    """A hex colour in OKLCh, as lightness, chroma and hue in degrees."""
    L, a, b = oklab(np.array(hex_rgb(s)))
    return float(L), float(math.hypot(a, b)), float(math.degrees(math.atan2(b, a)) % 360)


def oklch_hex(L: float, C: float, h: float) -> str:
    """Converts an OKLCh colour to hex.

    Out-of-gamut colours keep their lightness and hue and lose chroma until they fit."""
    L = min(1.0, max(0.0, L))
    lo, hi = 0.0, max(0.0, C)

    def lab(c):
        return np.array([L, c * math.cos(math.radians(h)), c * math.sin(math.radians(h))])

    if in_gamut(lab(hi)):
        return rgb_hex(oklab_rgb(lab(hi)))
    for _ in range(24):
        mid = (lo + hi) / 2
        if in_gamut(lab(mid)):
            lo = mid
        else:
            hi = mid
    return rgb_hex(oklab_rgb(lab(lo)))


def luminance(s: str) -> float:
    """WCAG 2 relative luminance of a hex colour."""
    r, g, b = (float(x) for x in _lin(hex_rgb(s)))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a: str, b: str) -> float:
    """The WCAG 2 contrast ratio of two hex colours, from 1 to 21.

    Body text wants a ratio of at least $4.5$, large or bold text and non-text marks at least $3$."""
    la, lb = luminance(a), luminance(b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)


def mix(a: str, b: str, t: float, space: str = "srgb") -> str:
    """Mixes two colours, taking a share $t$ of ``a`` and $1 - t$ of ``b``.

    ``space="srgb"`` mixes the gamma-encoded values as the LaTeX colour notation ``a!t!b`` does, with ``t`` from
    0 to 1, so ``mix(main, "#FFFFFF", 0.2)`` is ``main!20!white``; ``"oklab"`` mixes perceptually."""
    t = min(1.0, max(0.0, float(t)))
    if space == "oklab":
        la, lb = oklab(np.array(hex_rgb(a))), oklab(np.array(hex_rgb(b)))
        return rgb_hex(oklab_rgb(la * t + lb * (1 - t)))
    ra, rb = hex_rgb(a), hex_rgb(b)
    return rgb_hex([x * t + y * (1 - t) for x, y in zip(ra, rb)])
