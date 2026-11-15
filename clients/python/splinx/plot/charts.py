"""Tick values, colour bars and broken y axes, the chart helpers around a plot window.

These are the parts of a chart that sit beside or across a :class:`~splinx.draw.Plot` rather than inside it:
round tick values for any range, a colour bar that matches a colour map, and a plot whose y axis is cut so that
far-apart ranges share one figure.

The per-plot chart methods (``Plot.bars``, ``Plot.quiver``, ``Plot.cells``) live on ``Plot`` itself.
"""
from __future__ import annotations

import math

import numpy as np

from .. import draw as _d

__all__ = ["Broken", "colorbar", "nice_ticks"]


def _step(span: float, n: int) -> float:
    raw = span / max(n, 1)
    mag = 10 ** math.floor(math.log10(raw))
    return next(m * mag for m in (1, 2, 2.5, 5, 10) if m * mag >= raw * 0.999)


def nice_ticks(a: float, b: float, n: int = 5, fmt=None) -> list:
    """About ``n`` round tick values in a range, each with its LaTeX label.

    The values lie in $[a, b]$ with steps of $1$, $2$, $2.5$ or $5$ times $10^k$, returned as a list of
    ``(value, label)`` pairs, each label LaTeX in dollars. ``fmt`` is a format string or a function of the value returning LaTeX."""
    lo, hi = min(a, b), max(a, b)
    if not (math.isfinite(lo) and math.isfinite(hi)) or hi - lo <= 0:
        return []
    st = _step(hi - lo, n)
    first = math.ceil(lo / st - 1e-9) * st
    vals = [first + k * st for k in range(int((hi - first) / st + 1e-9) + 1)]
    k = math.floor(math.log10(st) + 1e-9)
    # 2.5 × 10^k needs one decimal more than 10^k does, but none from 25 up (25, 250: whole numbers)
    dec = max(0, -k + (1 if round(st / 10 ** k, 6) == 2.5 else 0))
    out = []
    for v in vals:
        v = 0.0 if abs(v) < st * 1e-9 else v
        if callable(fmt):
            lab = fmt(v)
        elif fmt:
            lab = f"${fmt.format(v)}$"
        else:
            lab = f"${v:.{dec}f}$"
        out.append((v, lab))
    return out


def colorbar(x, y, w, h, lo, hi, stops=None, ticks="auto", label=None, size=6.0, n=96):
    """A colour bar for a colour map, vertical or horizontal, with ticks and a label.

    It shows ``cmap(…, lo, hi, stops)`` in the box ``(x, y, w, h)``: vertical when $h > w$ (high values at the
    top, ticks on the right), horizontal otherwise (ticks below). Drawn as ``n`` vector slices. ``ticks``:
    "auto", a list of (value, label), or None. ``label`` goes above a vertical bar, to the right of a
    horizontal one."""
    stops = stops or _d.SEQ
    vertical = h > w
    vals = lo + (np.arange(n) + 0.5) / n * (hi - lo)
    C = _d.cmap(vals, lo, hi, stops)
    for k, (r, g, b) in enumerate(C):
        col = f"#{int(r):02X}{int(g):02X}{int(b):02X}"
        if vertical:  # slices overlap by 0.3 pt so no seams show between them
            top = y + h - (k + 1) * h / n
            _d.rect(x, top, w, h / n + (0.3 if k < n - 1 else 0), fill=col, stroke=None)
        else:
            _d.rect(x + k * w / n, y, w / n + (0.3 if k < n - 1 else 0), h, fill=col, stroke=None)
    _d.rect(x, y, w, h, fill=None, stroke=_d.INK, width=0.4)
    tk = nice_ticks(lo, hi, 4 if vertical else 5) if isinstance(ticks, str) else (ticks or [])
    for v, lab in tk:
        t = (v - lo) / (hi - lo)
        if vertical:
            yy = y + h - t * h
            _d.poly([[x + w, yy], [x + w + 2, yy]], stroke=_d.INK, width=0.4, fill=None)
            if lab:
                _d.tex(lab, x + w + 3.5, yy, size, _d.MUTED, "left", valign="middle")
        else:
            xx = x + t * w
            _d.poly([[xx, y + h], [xx, y + h + 2]], stroke=_d.INK, width=0.4, fill=None)
            if lab:
                _d.tex(lab, xx, y + h + 3.5, size, _d.MUTED, "center", valign="top")
    if label:
        if vertical:
            _d.tex(label, x, y - 4, size + 0.5, _d.INK, "left")
        else:
            _d.tex(label, x + w + 4, y + h / 2, size + 0.5, _d.INK, "left", valign="middle")


class Broken:
    """A plot with a cut y axis, so that far-apart ranges of values share one figure.

    It holds one :class:`~splinx.draw.Plot` per y range in ``ylims`` (bottom range first), stacked in the box
    ``(x0, y0, w, h)`` with ``gap`` pt between them and break marks on the axis. Heights follow
    ``ratios`` (default: the length of each range).

    Drawing methods (``line``, ``lines``, ``dots``, ``bars``, ``steps``, ``text``…) draw into every part, each
    clipped to its range; ``B.parts[k]`` is one part. ``B.frame(xt, yt, …)`` draws the axes, with y ticks
    placed in the part whose range holds them."""

    def __init__(self, x0, y0, w, h, xlim, ylims, gap=6.0, ratios=None):
        if len(ylims) < 2:
            raise ValueError("Broken needs two or more y ranges (bottom first); use Plot for one")
        self.x0, self.y0, self.w, self.h, self.gap = x0, y0, w, h, gap
        ratios = list(ratios) if ratios is not None else [abs(b - a) for a, b in ylims]
        tot = sum(ratios)
        avail = h - gap * (len(ylims) - 1)
        self.parts, bottom = [], y0 + h
        for (a, b), r in zip(ylims, ratios):
            ph = avail * r / tot
            self.parts.append(_d.Plot(x0, bottom - ph, w, ph, xlim, (a, b)))
            bottom -= ph + gap

    def __getattr__(self, name):
        if name.startswith("_") or not callable(getattr(_d.Plot, name, None)):
            raise AttributeError(name)

        def each(*args, **kw):
            if name == "text":  # a label goes to the part holding its y only
                y = args[2] if len(args) > 2 else kw.get("y")
                for p in self.parts:
                    if min(p.ya, p.yb) <= y <= max(p.ya, p.yb):
                        return getattr(p, name)(*args, **kw)
                return None
            return [getattr(p, name)(*args, **kw) for p in self.parts]

        return each

    def frame(self, xt=(), yt="auto", xl=None, yl=None, grid="y", size=None, mark=3.0):
        """Draws the axes of all parts, with a pair of break marks at each cut.

        The x ticks and label go at the bottom, the y ticks in their parts ("auto": nice ticks per part; none
        right at a cut), the y label at the top, and a pair of slanted break marks at each cut. ``grid``:
        True, "x", "y" (default: horizontal lines only, which stay clear of bar labels) or False."""
        size = _d.label_size(size)
        bottom, top = self.parts[0], self.parts[-1]
        if isinstance(xt, str):
            xt = _d.nice_ticks(bottom.xa, bottom.xb)
        for k, p in enumerate(self.parts):
            pyt = _d.nice_ticks(p.ya, p.yb, max(2, round(5 * p.h / self.h))) if isinstance(yt, str) else [
                (v, lab) for v, lab in yt if min(p.ya, p.yb) <= v <= max(p.ya, p.yb)]
            # a tick right at a cut would crowd the next part's tick: leave its label out
            pyt = [(v, lab) for v, lab in pyt if not ((k < len(self.parts) - 1 and p.Y(v) - p.y0 < 0.6 * size)
                                                      or (k > 0 and p.y0 + p.h - p.Y(v) < 0.6 * size))]
            gx = xt if grid in (True, "x") else []
            gy = pyt if grid in (True, "y") else []
            if gx or gy:
                _d.multi([[[p.X(a), p.y0], [p.X(a), p.y0 + p.h]] for a, _ in gx] +
                         [[[p.x0, p.Y(b)], [p.x0 + p.w, p.Y(b)]] for b, _ in gy], stroke=_d.HAIR, width=0.4, fill=None)
            _d.poly([[p.x0, p.y0], [p.x0, p.y0 + p.h]], stroke=_d.INK, width=0.6, fill=None)
            for b, lab in pyt:
                if lab:
                    _d.tex(lab, p.x0 - 3.5, float(p.Y(b)), size, _d.MUTED, "right", valign="middle")
            if k:  # break marks across the cut below this part
                for yy in (p.y0 + p.h, p.y0 + p.h + self.gap):
                    _d.poly([[p.x0 - mark, yy + mark * 0.5], [p.x0 + mark, yy - mark * 0.5]], stroke=_d.INK,
                            width=0.6, fill=None)
        b = bottom
        _d.poly([[b.x0, b.y0 + b.h], [b.x0 + b.w, b.y0 + b.h]], stroke=_d.INK, width=0.6, fill=None)
        for a, lab in xt:
            if lab:
                _d.tex(lab, float(b.X(a)), b.y0 + b.h + size + 3, size, _d.MUTED, "center")
        if xl:
            _d.tex(xl, b.x0 + b.w + 4, b.y0 + b.h + 2.5, size + 1, _d.INK, "left")
        if yl:
            _d.tex(yl, top.x0 + 3, top.y0 - 3, size + 1, _d.INK, "left")
