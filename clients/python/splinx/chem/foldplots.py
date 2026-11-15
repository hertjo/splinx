r"""Analysis panels for a folding trajectory, drawn at a frame so they play in step with the cartoon.

Each panel shows one view of a folding run (:func:`~splinx.chem.fold`): an observable over time, the native
contact map, or the energy against the fraction of native contacts $Q$. They are drawn at frame ``k`` (fractional
between frames, for example ``u * (len(f) - 1)``), so placed beside the 3D cartoon of the folding views they
advance with it, frame for frame::

    chem.fold_series(f, "q", x, y, w, h, k)        # Q over time up to now, the rest faint, a cursor on it
    chem.fold_series(f, "rmsd", x, y, w, h, k)     # RMSD to native (Å); also "rg" and "energy"
    chem.contact_map(f, x, y, size, k)             # native contacts: below the diagonal the target, above it the
                                                   # contacts formed now (they light up as they form)
    chem.fold_landscape(f, x, y, w, h, k)          # energy against Q over every frame: the funnel, the path so far
                                                   # and the state now

``opacity`` (0 to 1) fades a whole panel. Plain fonts (Inter by default) and palette colours only; minimal text: a
title, a value, a few ticks. Each panel is a few compound shapes per frame.
"""
from __future__ import annotations

import numpy as np

from ..plaintext import text as _text
from ..plaintext import textw as _textw
from .. import draw as _d

__all__ = ["fold_series", "contact_map", "fold_landscape", "nucleus_strip"]

INK, SOFT, SKY, VIOLET, LAV = "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#9A93F5"
_TITLES = {"q": ("native contacts", "Q", "{:.2f}"), "rmsd": ("RMSD to native", "", "{:.1f} Å"),
           "rg": ("radius of gyration", "", "{:.1f} Å"), "energy": ("energy", "", "{:.0f} ε")}


def _gauss1(a, sigma):
    if sigma <= 0 or len(a) < 3:
        return np.asarray(a, float)
    r = int(np.ceil(3 * sigma))
    w = np.exp(-0.5 * (np.arange(-r, r + 1) / sigma) ** 2)
    w /= w.sum()
    return np.convolve(np.r_[[a[0]] * r, a, [a[-1]] * r], w, "valid")


def _at(a, k):
    return float(np.interp(k, np.arange(len(a)), a))


def _limits(v, key):
    if key == "q":
        return 0.0, 1.0
    lo, hi = np.percentile(v, [1, 99]) if key == "energy" else (0.0, float(v.max()))
    return float(lo), float(hi + 0.05 * (hi - lo))


def fold_series(f, key: str, x: float, y: float, w: float, h: float, k: float, color: str = SKY,
                title: str | None = None, smooth: float = 1.5, ylim=None, size: float = 9.0, font: str | None = None,
                ticks=None, opacity: float = 1.0, spans=()):
    r"""Draws one observable of a folding run over time, up to frame ``k`` with a cursor and the rest faint.

    The panel fills the box (x, y, w, h). ``key`` is "q", "rmsd", "rg" or "energy" (or an array, one value per
    frame, with ``title``). ``smooth`` is the Gaussian $\sigma$ in frames for the curve (the value shown is the
    frame's own); ``ylim`` defaults to $[0, 1]$ for $Q$, else to the data's range; ``ticks`` are values marked at
    the left (default the ends).

    ``spans`` are stretches of frames marked as faint bands, each (k0, k1, label) or (k0, k1, label, k_mark) with a
    thin line at k_mark, for example the transition state:
    ``ts = chem.fold_transition(f); spans=[(ts.start, ts.end, "transition state", ts.peak)]``."""
    opacity = 100.0 * float(opacity)  # 0–1 here, percent for the shapes
    if isinstance(key, str):
        v = np.asarray(getattr(f, key), float)
        name, sym, fmt = _TITLES.get(key, (key, "", "{:.2f}"))
        if key == "energy" and hasattr(f, "energy_unit"):  # e.g. an MD's free energy in kT
            name = getattr(f, "energy_label", name)
            fmt = "{:.1f} " + f.energy_unit if f.energy_unit else "{:.1f}"
    else:
        v, name, sym, fmt = np.asarray(key, float), title or "", "", "{:.2f}"
        key = ""
    name = title if title is not None else name
    lo, hi = ylim if ylim is not None else _limits(v, key)
    F = len(v)
    s = np.clip(_gauss1(v, smooth), lo, hi)
    X = x + w * np.arange(F) / max(F - 1, 1)
    Y = y + h * (1 - (s - lo) / max(hi - lo, 1e-9))
    k = float(np.clip(k, 0, F - 1))
    m = int(np.floor(k)) + 1
    cx, cy = _at(X, k), _at(Y, k)
    _d.line(x, y + h, x + w, y + h, stroke=SOFT, width=0.5, opacity=0.5 * opacity)
    for sp in spans:
        x0, x1 = _at(X, sp[0]), _at(X, sp[1])
        _d.rect(x0, y, max(x1 - x0, 0.8), h, fill=LAV, stroke=None, opacity=0.13 * opacity)
        if len(sp) > 3 and sp[3] is not None:
            xm = _at(X, sp[3])
            _d.line(xm, y, xm, y + h, stroke=LAV, width=0.6, opacity=0.6 * opacity)
        if sp[2]:
            right = x1 + 4 + _textw(sp[2], size - 1.5, font=font) <= x + w
            _text(sp[2], x1 + 4 if right else x0 - 4, y + size, size - 1.5, LAV, "left" if right else "right",
                  font=font, opacity=opacity)
    tk = ticks if ticks is not None else ((lo, hi) if key != "q" else (0.0, 0.5, 1.0))
    for t in tk:
        ty = y + h * (1 - (t - lo) / max(hi - lo, 1e-9))
        if t != lo:
            _d.line(x, ty, x + w, ty, stroke=SOFT, width=0.35, opacity=0.22 * opacity)
        _text(f"{t:g}" if key == "q" else f"{t:.0f}", x - 5, ty + size * 0.33, size - 1.5, SOFT, "right", font=font,
              opacity=opacity)
    _d.poly(np.c_[X, Y], stroke=SOFT, width=0.8, fill=None, opacity=0.22 * opacity)
    P = np.r_[np.c_[X[:m], Y[:m]], [[cx, cy]]]
    _d.poly(P, stroke=color, width=1.6, fill=None, opacity=opacity)
    _d.line(cx, y, cx, y + h, stroke=SOFT, width=0.4, opacity=0.35 * opacity)
    _d.dot(cx, cy, 2.8, INK, opacity=opacity)
    _text(name, x, y - 7, size + 0.5, INK, font=font, weight="medium", opacity=opacity)
    val = fmt.format(v[int(round(k))])
    _text(f"{sym}  {val}" if sym else val, x + w, y - 7, size + 0.5, color, "right", font=font, weight="semibold",
          opacity=opacity)


def _cells(idx, x, y, c):
    """Closed squares (cell size c) at grid positions idx (m, 2) = (column, row)."""
    return [np.array([[x + i * c, y + j * c], [x + (i + 1) * c, y + j * c], [x + (i + 1) * c, y + (j + 1) * c],
                      [x + i * c, y + (j + 1) * c]]) for i, j in idx.tolist()]


def contact_map(f, x: float, y: float, size: float, k: float, color: str = SKY, target: str = VIOLET,
                title: str = "contact map", window: float = 2.0, size_text: float = 9.0, font: str | None = None,
                opacity: float = 1.0, flash=False, flash_color: str = INK, tau: float = 8.0):
    r"""Draws the native contacts of a folding run as a residue-by-residue map, the formed ones lighting up.

    The map is $n \times n$ in the square (x, y, size). Below the diagonal is every native contact (the target, in
    ``target``); above it the contacts formed at frame ``k`` (in ``color``, brighter the longer they have held over
    $\pm$ ``window`` frames), with the share formed as the value.

    With ``flash`` True a cell flashes (grows, in ``flash_color``) as its contact is made, by
    :meth:`Folding.contact_flash` (``tau``): with the 3D contact lines of ``world.add(f, contacts=True)`` (same
    ``tau``) they flash together."""
    opacity = 100.0 * float(opacity)  # 0–1 here, percent for the shapes
    n = f.native.shape[0]
    c = size / n
    F = len(f.formed)
    k = float(np.clip(k, 0, F - 1))
    a, b = max(int(np.floor(k - window)), 0), min(int(np.ceil(k + window)), F - 1)
    share = f.formed[a:b + 1].mean(0)
    _d.rect(x, y, size, size, fill=None, stroke=SOFT, width=0.5, opacity=0.5 * opacity)
    _d.line(x, y, x + size, y + size, stroke=SOFT, width=0.35, opacity=0.3 * opacity)
    i, j = f.contacts[:, 0], f.contacts[:, 1]
    _d.multi(_cells(np.c_[i, j], x, y, c), True, fill=target, stroke=None, opacity=0.55 * opacity)
    for lo, hi, op in ((0.15, 0.5, 0.35), (0.5, 0.85, 0.7), (0.85, 1.01, 1.0)):
        sel = (share >= lo) & (share < hi)
        if sel.any():
            _d.multi(_cells(np.c_[j[sel], i[sel]], x, y, c), True, fill=color, stroke=None, opacity=op * opacity)
    if flash is not False and len(i):
        pulse = np.asarray(f.contact_flash(tau) if flash is True else flash, float)
        kk = min(int(np.floor(k)), F - 2) if F > 1 else 0
        t = k - kk
        p = pulse[kk] + (pulse[min(kk + 1, F - 1)] - pulse[kk]) * t
        for lo, hi, op in ((0.08, 0.4, 0.35), (0.4, 0.75, 0.7), (0.75, 1.01, 1.0)):
            sel = (p >= lo) & (p < hi)
            if sel.any():
                g = 0.5 * c * (1.0 + 1.6 * p[sel])  # half size: the cell, grown by the pulse
                cx_, cy_ = x + (j[sel] + 0.5) * c, y + (i[sel] + 0.5) * c
                sq = [np.array([[a - h, b - h], [a + h, b - h], [a + h, b + h], [a - h, b + h]])
                      for a, b, h in zip(cx_.tolist(), cy_.tolist(), g.tolist())]
                _d.multi(sq, True, fill=flash_color, stroke=None, opacity=op * opacity)
    _text(title, x, y - 7, size_text + 0.5, INK, font=font, weight="medium", opacity=opacity)
    _text(f"{share.mean():.0%}" if len(share) else "", x + size, y - 7, size_text + 0.5, color, "right", font=font,
          weight="semibold", opacity=opacity)
    _text("N", x - 3, y + size_text * 0.33 + 2, size_text - 2, SOFT, "right", font=font, opacity=opacity)
    _text("C", x + size, y + size + size_text, size_text - 2, SOFT, "right", font=font, opacity=opacity)


def fold_landscape(f, x: float, y: float, w: float, h: float, k: float, color: str = SKY, title: str | None = None,
                   trail: int = 60, size_text: float = 9.0, font: str | None = None, opacity: float = 1.0):
    r"""Plots the energy of every frame against its fraction of native contacts, with the recent path and the state now.

    The panel fills the box (x, y, w, h) with energy against $Q$: faint dots for the whole run (the funnel: lower
    energy as more native contacts form), the path of the last ``trail`` frames before ``k`` and the state at ``k``
    as a dot. Energies beyond the 1st–99th percentile are left out (the hot coil's first frames). ``title`` defaults
    to "energy vs Q" (for an MD run, "free energy vs Q" unless it was given energies)."""
    opacity = 100.0 * float(opacity)  # 0–1 here, percent for the shapes
    if title is None:
        title = getattr(f, "energy_label", "energy") + " vs Q"
    E, Q = np.asarray(f.energy, float), np.asarray(f.q, float)
    lo, hi = np.percentile(E, [1, 99])
    hi += 0.05 * (hi - lo)
    lo -= 0.05 * (hi - lo)
    X = x + w * Q
    Y = y + h * (1 - (np.clip(E, lo, hi) - lo) / max(hi - lo, 1e-9))
    keep = (E >= lo) & (E <= hi)
    F = len(E)
    k = float(np.clip(k, 0, F - 1))
    _d.line(x, y + h, x + w, y + h, stroke=SOFT, width=0.5, opacity=0.5 * opacity)
    _d.line(x, y, x, y + h, stroke=SOFT, width=0.5, opacity=0.5 * opacity)
    _d.dots(np.c_[X[keep], Y[keep]], 1.1, SOFT, opacity=0.28 * opacity)
    m = int(np.floor(k)) + 1
    a = max(m - trail, 0)
    Xs, Ys = _gauss1(X, 1.5), _gauss1(Y, 1.5)
    P = np.r_[np.c_[Xs[a:m], Ys[a:m]], [[_at(Xs, k), _at(Ys, k)]]]
    if len(P) > 1:
        _d.poly(P, stroke=color, width=1.2, fill=None, opacity=0.8 * opacity)
    _d.dot(_at(X, k), _at(Y, k), 3.2, INK, opacity=opacity)
    _text(title, x, y - 7, size_text + 0.5, INK, font=font, weight="medium", opacity=opacity)
    _text("Q", x + w, y + h + size_text + 3, size_text - 1.5, SOFT, "right", font=font, opacity=opacity)
    _text("0", x, y + h + size_text + 3, size_text - 1.5, SOFT, "center", font=font, opacity=opacity)
    _text("E", x - 5, y + size_text * 0.33, size_text - 1.5, SOFT, "right", font=font, opacity=opacity)


def nucleus_strip(f, x: float, y: float, w: float, reveal=None, title: str = "when each residue settled",
                  size_text: float = 9.0, font: str | None = None, opacity: float = 1.0, **kw):
    r"""Draws the folding nucleus along the chain, one bar per residue coloured by when it settled.

    Bars run from the N to the C terminus in the colour of when each residue settled
    (:func:`~splinx.chem.foldview.nucleus_colors`; ``**kw`` go to :meth:`Folding.settled`), taller the earlier,
    with a small legend (early to late, the times in units of $\tau$) under it. ``reveal`` (n,) gives, per residue
    from 0 to 1, how far it is shown (for example :func:`~splinx.chem.foldview.nucleus_reveal`; None shows all)."""
    from .foldview import NUCLEUS, nucleus_colors, nucleus_range
    op = 100.0 * float(opacity)
    s = np.asarray(f.settled(**kw), float)
    n = len(s)
    cols = nucleus_colors(f, **kw)
    amt = np.ones(n) if reveal is None else np.clip(np.asarray(reveal, float), 0, 1)
    lo, hi = nucleus_range(f, **kw)
    early = 1 - (np.clip(s, lo, hi) - lo) / max(hi - lo, 1e-9)
    bw = w / n
    groups: dict = {}
    for r in range(n):
        if amt[r] <= 0.01:
            continue
        h = (5 + 13 * early[r]) * (0.4 + 0.6 * amt[r])
        c = "#%02X%02X%02X" % tuple(int(v) for v in np.clip(cols[r], 0, 255))
        a = round(float(amt[r]), 1)
        groups.setdefault((c, a), []).append(np.array([[x + r * bw + 0.4, y - h], [x + (r + 1) * bw - 0.4, y - h],
                                                       [x + (r + 1) * bw - 0.4, y], [x + r * bw + 0.4, y]]))
    _d.line(x, y + 0.5, x + w, y + 0.5, stroke=SOFT, width=0.4, opacity=0.4 * op)
    for (c, a), rects in groups.items():
        _d.multi(rects, True, fill=c, stroke=None, opacity=a * op)
    _text(title, x, y - 26, size_text + 0.5, INK, font=font, weight="medium", opacity=op)
    _text("N", x - 5, y - 1, size_text - 1.5, SOFT, "right", font=font, opacity=op)
    _text("C", x + w + 5, y - 1, size_text - 1.5, SOFT, font=font, opacity=op)
    # the legend: a gradient early → late with the times
    ly, lw = y + 14, min(w * 0.55, 150.0)
    m = 24
    from .render import _hex as _hx, _rgb as _rg, _from_lab, _to_lab
    lab = _to_lab(_rg(list(NUCLEUS)))
    for j in range(m):
        u = j / (m - 1) * (len(NUCLEUS) - 1)
        i = min(int(u), len(NUCLEUS) - 2)
        c = _hx(np.clip(_from_lab(lab[i] + (lab[i + 1] - lab[i]) * (u - i))[None], 0, 255))[0]
        _d.rect(x + j * lw / m, ly, lw / m + 0.3, 5, fill=c, stroke=None, opacity=op)
    t = np.asarray(f.time, float)
    u = getattr(f, "time_unit", "τ")
    fm = "{:.0f}" if u in ("τ", "frames") or t[int(hi)] >= 20 else "{:.1f}"
    _text(f"early  {fm.format(t[int(lo)])} {u}", x, ly + 15, size_text - 1.5, SOFT, font=font, opacity=op)
    _text(f"late  {fm.format(t[int(hi)])} {u}", x + lw, ly + 15, size_text - 1.5, SOFT, "right", font=font, opacity=op)
