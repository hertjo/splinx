r"""Domain colouring, which paints a complex function by the phase of its values with its modulus as contour lines.

A complex function of a complex variable has a four-dimensional graph; domain colouring shows it in the plane by
giving every point the colour of the phase of $f(z)$ and drawing the modulus as level lines. Zeros and poles
appear as points where every colour meets, their order as how often the colours wind round. This module paints
it on a plot's window, as a raster quick enough for animation or as crisp vector sectors for stills and PDFs.
The same look is shared with :mod:`~splinx.math.sphere` and :mod:`~splinx.math.series` through
:func:`colouring`.

    P = sx.Plot(0, 0, 480, 270, (-2.4, 2.4), (-1.35, 1.35))
    sm.domain_color(P, lambda z: (z**2 - 1) / (z**2 + 1))      # a raster, quick enough to redraw every frame
    rgb = sm.domain_rgb(P, f, res=1.0)                         # just the pixels (uint8, rows top to bottom)

The phase $\varphi = \arg f(z)$ picks the colour on the cyclic loop sky, lilac, violet, deep and back to sky
($\varphi = 0$ is sky, the others following counter-clockwise). Around a zero of order $k$ the loop runs $k$
times counter-clockwise, around a pole $k$ times clockwise. The modulus is shown as contour lines
$\lvert f\rvert = 2^k$ (or a shade rising between them), drawn a constant width in pixels: their spacing comes
from

$$\bigl\lvert \nabla \log \lvert f\rvert \bigr\rvert = \Bigl\lvert \frac{f'}{f} \Bigr\rvert
= \lvert \nabla \arg f \rvert$$

(the last equality by Cauchy–Riemann), and where they would crowd closer than a few pixels (near a zero or a
pole) they fade out instead of turning into a smudge.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from .theme import T, _hex_rgb, phase_lut

__all__ = ["domain_color", "domain_rgb", "domain_color_vector", "phase_sectors", "phase_net", "colouring", "phase_wheel",
           "phase_wheel_stops"]

# The colouring options every domain colouring takes (domain_color / domain_rgb, RiemannSphere, SphereMap,
# PowerSeriesDisc), with domain_color's defaults.
COLOURING = {"stops": None, "modulus": "lines", "base": 2.0, "line_width": 1.1, "strength": 0.55,
             "phase_lines": 0, "brightness": 0.92}


def colouring(**options) -> dict:
    r"""Build a colouring spec that gives several domain-colouring pictures the same look.

    ``colouring=sm.colouring(stops=[…], strength=0.3)`` gives :func:`domain_color`, RiemannSphere, SphereMap and
    PowerSeriesDisc the same look. Any of the options may be given; the rest stay each picture's own default:

    - ``stops``: the phase loop's colours (argument 0 the first; default the theme's sky, lilac, violet, deep);
    - ``modulus``: "lines" ($\lvert f\rvert = b^k$ with $b$ = ``base``, ``line_width`` px, darkened by ``strength``
      from 0 to 1), "shade" or None;
    - ``base``: the ratio $b$ between neighbouring modulus lines;
    - ``phase_lines``: $n$ lines $\arg f = 2\pi k/n$;
    - ``brightness``: of the phase colours."""
    return _norm(options, "colouring")


def _same(a, b) -> bool:
    try:
        return bool(a == b) if not isinstance(a, np.ndarray) else False
    except (TypeError, ValueError):
        return False


def _norm(spec, where: str) -> dict:
    """A colouring spec checked: known keys, modulus "lines" | "shade" | None (False / "none": None), stops a
    list of hex colours (at least two)."""
    if spec is None:
        return {}
    if not isinstance(spec, dict):
        raise TypeError(f"{where}: colouring is a dict of {', '.join(COLOURING)} (sm.colouring(…)), "
                        f"not {type(spec).__name__}")
    bad = [k for k in spec if k not in COLOURING]
    if bad:
        raise TypeError(f"{where}: unknown colouring option {bad[0]!r} (the options: {', '.join(COLOURING)})")
    out = dict(spec)
    if "modulus" in out:
        m = out["modulus"]
        if m is False or (isinstance(m, str) and m.lower() == "none"):
            m = None
        if m not in (None, "lines", "shade"):
            raise ValueError(f'{where}: modulus is "lines", "shade" or None, not {m!r}')
        out["modulus"] = m
    if out.get("stops") is not None:
        st = out["stops"]
        if isinstance(st, str) or len(st) < 2 or not all(isinstance(c, str) and c.startswith("#") for c in st):
            raise ValueError(f"{where}: stops is a list of at least two #rrggbb colours, not {st!r}")
        out["stops"] = tuple(st)
    return out


def colouring_options(where: str, defaults: dict | None = None, spec=None, **given) -> dict:
    """Resolve all seven colouring options for a picture from its defaults, a shared spec and direct options.

    Later sources win: ``COLOURING``, then the picture's own ``defaults``, then the ``colouring=`` spec, then the
    options given directly (those not None; ``modulus=False`` turns the lines off)."""
    out = {**COLOURING, **(defaults or {}), **_norm(spec, where)}
    out.update(_norm({k: v for k, v in given.items() if v is not None}, where))
    return out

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
    """Pixels per pt: 1 while previewing (less in a quick preview: :func:`splinx.draw.quick`); when frames are
    rendered for a file, the render's scale (at most 2.5)."""
    from ..anim import export as _ex
    job = getattr(_ex, "_MP4_JOB", None)
    if job is not None:
        return float(min(2.5, max(1.0, job[2])))
    return float(_draw.raster_scale())


FILE_RES = 4.0
"""Pixels per pt of a flat raster (a domain colouring, a fractal, a bifurcation diagram) in a document written to a
file: 4, the 288 dpi at which pages are usually rasterised (a 480 × 270 pt figure as 1920 × 1080 pixels)."""
MAX_PIXELS = 3840 * 2160
"""At most this many pixels in one such raster: a larger box gets fewer pixels per pt."""


def _raster_res(w: float, h: float) -> float:
    """Pixels per pt for a flat raster of ``w`` by ``h`` pt drawn now, matching the output's device pixels: a video's
    render scale while its frames are rendered, :data:`FILE_RES` in a document written to a file, 1 while previewing
    (times a quick preview's scale), and at most :data:`MAX_PIXELS` in all."""
    from ..anim import export as _ex
    job = getattr(_ex, "_MP4_JOB", None)
    if job is not None:
        r = max(1.0, float(job[2]))
    elif _draw._DOC_SIZE is not None and not _draw.live():
        r = FILE_RES * float(_draw.raster_scale())
    else:
        r = float(_draw.raster_scale())
    return float(min(r, np.sqrt(MAX_PIXELS / max(float(w) * float(h), 1e-9))))


def domain_rgb(P, f, res: float | str = "auto", modulus: str | None = "lines", base: float = 2.0,
               line_width: float = 1.1, strength: float = 0.55, phase_lines: int = 0, brightness: float = 0.92,
               stops=None, colouring=None) -> np.ndarray:
    r"""Compute the domain colouring of a complex function over a plot's window as an RGB array.

    The result is a uint8 array (rows top to bottom) at ``res`` pixels per pt ("auto": the output's device pixels,
    1 while previewing, 4 in a document written to a file, a video's render scale; see :data:`FILE_RES`). The lines
    are anti-aliased by their exact coverage of each pixel and keep their width in pt at any ``res``. Options:

    - ``modulus``: "lines" ($\lvert f\rvert = b^k$ with $b$ = ``base``, darkened toward the background,
      ``line_width`` pt wide, ``strength`` from 0 to 1), "shade" (a sawtooth brightening from one level to the
      next), or None;
    - ``phase_lines``: $n > 0$ adds lines where $\arg f$ is a multiple of $2\pi/n$;
    - ``stops``: the phase loop's colours (default the theme's sky, lilac, violet, deep);
    - ``colouring``: a shared spec (:func:`colouring`); options given here that differ from their defaults override
      it."""
    if colouring is not None:
        own = {"stops": stops, "modulus": modulus, "base": base, "line_width": line_width, "strength": strength,
               "phase_lines": phase_lines, "brightness": brightness}
        o = colouring_options("domain_rgb", None, colouring,
                              **{k: v for k, v in own.items() if not _same(v, COLOURING[k])})
        stops, modulus, base, line_width = o["stops"], o["modulus"], o["base"], o["line_width"]
        strength, phase_lines, brightness = o["strength"], o["phase_lines"], o["brightness"]
    else:
        modulus = _norm({"modulus": modulus}, "domain_rgb")["modulus"]
    res = _raster_res(P.w, P.h) if res == "auto" else float(res)
    nx, ny = max(2, int(round(P.w * res))), max(2, int(round(P.h * res)))
    z = _grid(P, nx, ny)
    with np.errstate(all="ignore"):
        w = np.asarray(f(z), complex)
    if w.shape != z.shape:
        w = np.broadcast_to(w, z.shape).astype(complex)
    rgb = colorize(w, modulus, base, line_width, strength, phase_lines, brightness, stops, ppt=nx / max(P.w, 1e-9))
    return np.clip(rgb + 0.5, 0, 255).astype(np.uint8)


def colorize(w, modulus: str | None = "lines", base: float = 2.0, line_width: float = 1.1, strength: float = 0.55,
             phase_lines: int = 0, brightness: float = 0.92, stops=None, ppt: float = 1.0) -> np.ndarray:
    """Colour a 2D array of complex values by phase and modulus, as float RGB.

    Returns float RGB (0 to 255) for ``w`` (one value per pixel, neighbours side by side): the phase on the loop
    (argument 0 sky), with modulus lines or shade and phase lines as in :func:`domain_rgb` (their widths in pt, at
    ``ppt`` pixels per pt)."""
    lut = phase_lut(256, stops).astype(np.float32)
    ph = np.angle(w)
    ph[~np.isfinite(ph)] = 0.0
    k = (np.mod(ph, 2 * np.pi) * (256 / (2 * np.pi))).astype(np.int32)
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
                dark = np.maximum(dark, _coverage(d, gl, line_width, ppt))
            if phase_lines:
                q = ph * (phase_lines / (2 * np.pi))
                d = np.abs(q - np.round(q))
                gl = g * (phase_lines / (2 * np.pi))  # |∇ arg f| = |∇ ln|f||
                dark = np.maximum(dark, _coverage(d, gl, line_width, ppt))
            a = (strength * dark)[..., None]
            rgb = rgb * (1 - a) + bg * a
        elif modulus == "shade":
            q = L / np.log(base)
            fr = (q - np.floor(q)).astype(np.float32)
            rgb *= (0.72 + 0.28 * fr)[..., None]
    rgb[bad] = np.asarray(_hex_rgb(T().bg) * 255, np.float32)
    return rgb


def _coverage(d, gl, width, ppt=1.0):
    """How much of a pixel a level line covers: ``d`` the distance to the nearest level (in levels), ``gl`` levels
    per pixel; lines ``width`` pt wide at ``ppt`` pixels per pt, fading out where levels come closer than ~3 pt."""
    with np.errstate(all="ignore"):
        px = d / np.maximum(gl, 1e-12)  # distance in pixels
        cov = np.clip(0.5 * width * ppt + 0.5 - px, 0, 1)
        spacing = 1.0 / np.maximum(gl, 1e-12) / ppt  # in pt
        fade = np.clip((spacing - 2.5) / 3.0, 0, 1)
    return (cov * fade).astype(np.float32)


def domain_color(P, f, mode: str = "raster", res: float | str = "auto", modulus: str | None = "lines",
                 base: float = 2.0, line_width: float = 1.1, strength: float = 0.55, phase_lines: int = 0,
                 brightness: float = 0.92, stops=None, name: str = "domain", colouring=None, live: bool = False,
                 **vector):
    """Paint the domain colouring of a complex function over a plot's window, as a raster or as vector sectors.

    ``f`` takes and returns numpy complex arrays. ``mode="raster"`` gives one image, smooth (the renderer blends its
    pixels) and quick enough for every frame of an animation (see :func:`domain_rgb` for the options;
    ``colouring=sm.colouring(…)`` shares them with RiemannSphere, SphereMap and PowerSeriesDisc). ``mode="vector"``
    gives crisp phase sectors as paths, for stills and PDFs (see :func:`domain_color_vector`; ``n=`` sectors).
    ``live=True`` with ``f`` as text (``"(z^2 - 1)/(z^2 + 1)"``) places the app's native, keyable effect instead
    (:func:`~splinx.math.live.live_domain`; parameters of f by keyword in ``vector``) and returns its
    :class:`~splinx.math.live.LiveEffect`. Returns what was placed."""
    if live:
        from .live import live_domain
        if not isinstance(f, str):
            raise TypeError("live=True needs f as text, e.g. \"(z^2 - 1)/(z^2 + 1)\"")
        mod = "none" if modulus is None else modulus
        return live_domain(P, f, modulus=mod, base=base, line_width=line_width, strength=strength,
                           phase_lines=phase_lines, brightness=brightness, **vector)
    if colouring is not None:
        own = {"stops": stops, "modulus": modulus, "base": base, "line_width": line_width, "strength": strength,
               "phase_lines": phase_lines, "brightness": brightness}
        o = colouring_options("domain_color", None, colouring,
                              **{k: v for k, v in own.items() if not _same(v, COLOURING[k])})
        stops, modulus, base, line_width = o["stops"], o["modulus"], o["base"], o["line_width"]
        strength, phase_lines, brightness = o["strength"], o["phase_lines"], o["brightness"]
    if mode == "vector":
        return domain_color_vector(P, f, modulus=modulus, base=base, stops=stops, **vector)
    if mode != "raster":
        raise ValueError('mode: "raster" or "vector"')
    rgb = domain_rgb(P, f, res, modulus, base, line_width, strength, phase_lines, brightness, stops)
    return _draw.image(rgb, P.x0, P.y0, P.w, P.h, name, smooth=True)


# ---------------------------------------------------------------- vector: a quadtree triangle mesh
class _Mesh:
    """A conforming triangle mesh of a plot's window refined where the phase (and the modulus) of f bends: a
    quadtree of square cells, balanced (neighbours differ by one level at most), each leaf a fan of triangles about
    its centre through its corners and the midpoints its finer neighbours share. ``V`` data points, ``F`` triangles
    (counter-clockwise in data, y up), ``W`` $= f(V)$."""

    def __init__(self, P, f, n: int = 12, cell: float = 12.0, min_cell: float = 0.35, tol: float = 0.2,
                 base: float = 2.0, modulus: bool = True, max_leaves: int = 150000):
        self.P = P
        nbx = max(1, int(np.ceil(P.w / cell)))
        nby = max(1, int(np.ceil(P.h / cell)))
        D = max(0, int(np.ceil(np.log2(max(cell / min_cell, 1.0)))))
        S = 1 << (D + 1)  # lattice steps per base cell (centres of the finest cells are lattice points)
        self.nbx, self.nby, self.D, self.S = nbx, nby, D, S
        self.cw, self.ch = (P.xb - P.xa) / nbx, (P.yb - P.ya) / nby
        cell_pt = max(P.w / nbx, P.h / nby)

        def ev(lx, ly):
            z = (P.xa + lx / S * self.cw) + 1j * (P.ya + ly / S * self.ch)
            with np.errstate(all="ignore"):
                w = np.asarray(f(z), complex)
            return np.broadcast_to(w, z.shape) if w.shape != z.shape else w

        lnb = np.log(base)
        sector = 2 * np.pi / n
        # Refine level by level. A leaf splits where a sector boundary (or a modulus level) passes through it and
        # the straight interpolation of f/|f| (log|f|) from its corners would put it more than ``tol`` pt off at
        # the centre or an edge's middle; or where anything there is not finite or the phase turns too far.
        I, J = np.meshgrid(np.arange(nbx), np.arange(nby), indexing="ij")
        front = [(0, I.ravel(), J.ravel())]
        leaves = []
        count = nbx * nby
        while front:
            lv, I, J = front.pop()
            s = S >> lv
            if lv >= D or count > max_leaves:
                leaves.append((lv, I, J))
                continue
            size = cell_pt / (1 << lv)
            x0, y0 = I * s, J * s
            h = s // 2
            c = [ev(x0, y0), ev(x0 + s, y0), ev(x0 + s, y0 + s), ev(x0, y0 + s)]
            mids = [ev(x0 + h, y0 + h), ev(x0 + h, y0), ev(x0 + s, y0 + h), ev(x0 + h, y0 + s), ev(x0, y0 + h)]
            groups = [(c[0], c[1], c[2], c[3]), (c[0], c[1]), (c[1], c[2]), (c[2], c[3]), (c[3], c[0])]
            with np.errstate(all="ignore"):
                uc = mids[0] / np.abs(mids[0])
                rel = np.stack([np.angle(v / np.abs(v) / uc) for v in c + mids[1:]], 0)
                bad = ~np.isfinite(rel).all(0) | (np.abs(rel).max(0) > np.pi / 2)
                lo, hi = rel.min(0), rel.max(0)
                phc = np.angle(uc) + np.pi
                near = np.floor((phc + lo - 1e-3) / sector) != np.floor((phc + hi + 1e-3) / sector)
                spread = np.maximum(hi - lo, 1e-9)
                err = np.zeros(len(I))
                for m, cs in zip(mids, groups):
                    avg = sum(v / np.abs(v) for v in cs) / len(cs)
                    err = np.maximum(err, np.abs(np.angle((m / np.abs(m)) / avg)))
                split = bad | (near & (err * size / spread > tol))
                if modulus:
                    Ls = np.stack([np.log(np.abs(v)) / lnb for v in c + mids], 0)
                    Llo, Lhi = Ls.min(0), Ls.max(0)
                    lnear = np.floor(Llo - 1e-3) != np.floor(Lhi + 1e-3)
                    lerr = np.zeros(len(I))
                    for m, cs in zip(mids, groups):
                        lerr = np.maximum(lerr, np.abs(np.log(np.abs(m)) / lnb - sum(np.log(np.abs(v)) / lnb for v in cs) / len(cs)))
                    split |= ~np.isfinite(Ls).all(0) | (lnear & (lerr * size / np.maximum(Lhi - Llo, 1e-9) > tol))
            if (~split).any():
                leaves.append((lv, I[~split], J[~split]))
            if split.any():
                Is, Js = I[split], J[split]
                ci = np.concatenate([2 * Is, 2 * Is + 1, 2 * Is, 2 * Is + 1])
                cj = np.concatenate([2 * Js, 2 * Js, 2 * Js + 1, 2 * Js + 1])
                count += 3 * len(Is)
                front.append((lv + 1, ci, cj))
        self._build(self._balance(leaves), ev)

    def _balance(self, leaves):
        """Split leaves until no two neighbours are more than one level apart."""
        D = self.D
        by = {}
        for lv, I, J in leaves:
            by.setdefault(lv, []).append(np.stack([I, J], 1))
        by = {lv: np.concatenate(v) for lv, v in by.items()}
        big = np.int64(1) << 32

        def enc(a):
            return a[:, 0].astype(np.int64) * big + a[:, 1]
        while True:
            keys = {lv: np.sort(enc(a)) for lv, a in by.items() if len(a)}
            splits = {}
            for lv, a in by.items():
                if lv < 2 or not len(a):
                    continue
                nx, ny = self.nbx << lv, self.nby << lv
                for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    b = a + np.array([di, dj])
                    b = b[(b[:, 0] >= 0) & (b[:, 0] < nx) & (b[:, 1] >= 0) & (b[:, 1] < ny)]
                    for m in range(lv - 1):
                        if m not in keys:
                            continue
                        c = b >> (lv - m)
                        k = enc(c)
                        hit = np.isin(k, keys[m])
                        if hit.any():
                            splits.setdefault(m, []).append(np.unique(c[hit], axis=0))
            if not splits:
                break
            for m, parts in splits.items():
                c = np.unique(np.concatenate(parts), axis=0)
                kc = enc(c)
                a = by[m]
                by[m] = a[~np.isin(enc(a), kc)]
                kids = np.concatenate([2 * c, 2 * c + [1, 0], 2 * c + [0, 1], 2 * c + [1, 1]])
                by[m + 1] = np.concatenate([by.get(m + 1, np.zeros((0, 2), np.int64)), kids])
        return [(lv, a[:, 0], a[:, 1]) for lv, a in sorted(by.items()) if len(a) and lv <= D + 1]

    def _build(self, leaves, ev):
        S = self.S
        LV = np.concatenate([np.full(len(I), lv) for lv, I, J in leaves])
        I = np.concatenate([I for lv, I, J in leaves]).astype(np.int64)
        J = np.concatenate([J for lv, I, J in leaves]).astype(np.int64)
        s = (S >> LV).astype(np.int64)
        h = s // 2
        x0, y0 = I * s, J * s
        big = np.int64(1) << 32
        # the 8 boundary slots counter-clockwise: corner, midpoint, corner, …, and the centre
        bx = np.stack([x0, x0 + h, x0 + s, x0 + s, x0 + s, x0 + h, x0, x0], 1)
        by = np.stack([y0, y0, y0, y0 + h, y0 + s, y0 + s, y0 + s, y0 + h], 1)
        corner = np.zeros(8, bool)
        corner[::2] = True
        ck = (bx[:, corner] * big + by[:, corner]).ravel()
        cornerset = np.unique(ck)
        allk = bx * big + by
        present = np.isin(allk, cornerset)
        present[:, corner] = True
        cen = (x0 + h) * big + (y0 + h)
        uk, inv = np.unique(np.concatenate([allk[present], cen]), return_inverse=True)
        ids = np.full(allk.shape, -1, np.int64)
        ids[present] = inv[:present.sum()]
        cid = inv[present.sum():]
        # each present slot to the next present one (cyclic): a fan triangle (centre, slot, next)
        tris = []
        for k in range(8):
            nxt = np.full(len(I), -1, np.int64)
            for o in range(7, 0, -1):
                j = (k + o) % 8
                nxt = np.where(present[:, j], ids[:, j], nxt)
            m = present[:, k]
            tris.append(np.stack([cid[m], ids[m, k], nxt[m]], 1))
        self.F = np.concatenate(tris)
        lx, ly = uk // big, uk % big
        self.V = np.stack([self.P.xa + lx / S * self.cw, self.P.ya + ly / S * self.ch], 1)
        self.W = ev(lx.astype(float), ly.astype(float))

    def pt(self, V):
        P = self.P
        return np.stack([P.X(V[:, 0]), P.Y(V[:, 1])], 1)


def _attrs(M, base):
    r"""Vertex attributes $x$, $y$, $\cos\varphi$, $\sin\varphi$, $\log_b \lvert f\rvert$ (zeros and poles: phase 0
    vector, log clamped)."""
    with np.errstate(all="ignore"):
        a = np.abs(M.W)
        u = M.W / a
        L = np.log(a) / np.log(base)
    ok = np.isfinite(u)
    u = np.where(ok, u, 0)
    L = np.where(np.isfinite(L), L, np.nan)
    return np.column_stack([M.V, u.real, u.imag, L])


def _half(A, F, B, theta, keep_left=True):
    r"""The part of the triangles where $\operatorname{Im}(e^{-i\theta} u) \ge 0$ ($\arg u \in [\theta, \theta + \pi]$);
    ``keep_left=False``: $\le 0$."""
    from ..three.iso import clip
    s = A[:, 3] * np.cos(theta) - A[:, 2] * np.sin(theta)
    A2 = np.column_stack([A, s if keep_left else -s])
    A3, F3, B3 = clip(F, A2, A2.shape[1] - 1, 0.0, B)
    return A3[:, :-1], F3, B3


def _region_d(M, A, F, B, min_area=0.02):
    from ..three.iso import outline, outline_d
    if not len(F):
        return ""
    order, starts = outline(F, len(A), B)
    return outline_d(M.pt(A[:, :2]), order, starts, min_points=3, tol=0.25, min_area=min_area)


def phase_sectors(P, f, n: int = 12, **mesh):
    r"""Cut a plot's window into the exact regions where a complex function's phase lies in each of n equal sectors.

    For $k = 0, \dots, n - 1$ it returns the triangles (data points, faces) where

    $$\arg f \in \Bigl[-\pi + \frac{2\pi k}{n},\; -\pi + \frac{2\pi (k + 1)}{n}\Bigr),$$

    cut from the refined mesh by two half-planes in the plane of $f/\lvert f\rvert$ (linear on each triangle). Their
    areas add up to the window's."""
    from ..three.iso import boundary
    M = _Mesh(P, f, n=n, modulus=False, **mesh)
    A = _attrs(M, 2.0)
    B = boundary(M.F, len(A))
    out = []
    for k in range(n):
        t0, t1 = -np.pi + 2 * np.pi * k / n, -np.pi + 2 * np.pi * (k + 1) / n
        A1, F1, B1 = _half(A, M.F, B, t0, True)
        A2, F2, _ = _half(A1, F1, B1, t1, False)
        out.append((A2[:, :2], F2))
    return out


def _segments_at(V, F, s, level, cond=None):
    """Marching triangles: the segments (k, 2, 2) where the vertex values ``s`` cross ``level`` (and ``cond``,
    a value interpolated the same way, is > 0 at the crossing)."""
    v = s[F] - level
    up = v >= 0
    pts, ok = [], []
    for a, b in ((0, 1), (1, 2), (2, 0)):
        cross = up[:, a] != up[:, b]
        with np.errstate(all="ignore"):
            t = v[:, a] / (v[:, a] - v[:, b])
        t = np.where(cross, t, 0.0)
        p = V[F[:, a]] + (V[F[:, b]] - V[F[:, a]]) * t[:, None]
        if cond is not None:
            c = cond[F[:, a]] + (cond[F[:, b]] - cond[F[:, a]]) * t
            cross &= c > 0
        pts.append(p)
        ok.append(cross)
    ok = np.stack(ok, 1)
    two = ok.sum(1) == 2
    P3 = np.stack(pts, 1)[two]
    o = ok[two]
    first = np.argmax(o, 1)
    second = 2 - np.argmax(o[:, ::-1], 1)
    r = np.arange(len(P3))
    return np.stack([P3[r, first], P3[r, second]], 1)


def _segments_d(S):
    if not len(S):
        return ""
    S = np.round(S, 2)
    return ("M%g,%gL%g,%g" * len(S)) % tuple(S.ravel().tolist())


def _chains(S):
    """Segments (k, 2, 2) joined end to end into polylines: [(points, closed)]."""
    if not len(S):
        return []
    keys = np.round(S.reshape(-1, 2), 4)
    _, node = np.unique(keys, axis=0, return_inverse=True)
    node = node.ravel()
    a, b = node[0::2], node[1::2]
    nn = int(node.max()) + 1
    inc = [[] for _ in range(nn)]
    for i, (x, y) in enumerate(zip(a.tolist(), b.tolist())):
        inc[x].append(i)
        inc[y].append(i)
    used = np.zeros(len(S), bool)
    out = []

    def walk(start_node, seg):
        pts, cur = [start_node], start_node
        while seg is not None:
            used[seg] = True
            nxt = b[seg] if a[seg] == cur else a[seg]
            pts.append(nxt)
            cur = nxt
            seg = next((j for j in inc[cur] if not used[j]), None)
        return pts
    pos = np.zeros((nn, 2))
    pos[a] = S[:, 0]
    pos[b] = S[:, 1]
    for v in range(nn):  # open chains first, from their ends
        if len(inc[v]) == 1 and not used[inc[v][0]]:
            out.append((pos[walk(v, inc[v][0])], False))
    for i in range(len(S)):
        if not used[i]:
            p = walk(int(a[i]), i)
            out.append((pos[p], p[0] == p[-1]))
    return out


def _lines_d(S, box=None):
    """Polylines through the segments S; with ``box`` (x0, y0, x1, y1) open chains that end inside it (a level
    cut short where it crowds near a zero or a pole) are left out."""
    parts = []
    for P, closed in _chains(S):
        if len(P) < 2:
            continue
        if box is not None and not closed:
            x0, y0, x1, y1 = box
            ends = P[[0, -1]]
            on = (np.abs(ends[:, 0] - x0) < 1e-3) | (np.abs(ends[:, 0] - x1) < 1e-3) | \
                 (np.abs(ends[:, 1] - y0) < 1e-3) | (np.abs(ends[:, 1] - y1) < 1e-3)
            if not on.all():
                continue
        parts.append(_draw._d(np.round(P, 2), closed))
    return " ".join(parts)


def _modulus_segments(M, A, levels, min_gap):
    r"""Contour segments of $\log \lvert f\rvert$ at the integer levels (pt), left out where levels crowd closer than
    ``min_gap`` pt."""
    L = A[:, 4]
    V = M.pt(A[:, :2])
    fin = np.isfinite(L[M.F]).all(1)
    F = M.F[fin]
    if not len(F):
        return np.zeros((0, 2, 2))
    Lf = L[F]
    # |∇L| in levels per pt on each triangle
    p0, p1, p2 = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]
    e1, e2 = p1 - p0, p2 - p0
    det = e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]
    d1, d2 = Lf[:, 1] - Lf[:, 0], Lf[:, 2] - Lf[:, 0]
    with np.errstate(all="ignore"):
        gx = (d1 * e2[:, 1] - d2 * e1[:, 1]) / det
        gy = (d2 * e1[:, 0] - d1 * e2[:, 0]) / det
    g = np.hypot(gx, gy)
    F = F[np.isfinite(g) & (g < 1.0 / min_gap)]
    lo, hi = np.nanmin(L[F]) if len(F) else 0, np.nanmax(L[F]) if len(F) else 0
    out = []
    for lev in levels if levels is not None else range(int(np.floor(lo)), int(np.ceil(hi)) + 1):
        out.append(_segments_at(V, F, L, lev))
    return np.concatenate(out) if out else np.zeros((0, 2, 2))


_VEC_CACHE: dict = {}


def _box(P):
    return (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)


def _vec_key(P, f, *opts):
    return (id(f), P.x0, P.y0, P.w, P.h, P.xa, P.xb, P.ya, P.yb, opts)


def domain_color_vector(P, f, n: int = 12, modulus: str | None = "lines", base: float = 2.0, stops=None,
                        line_width: float = 0.6, line_opacity: float = 55.0, min_gap: float = 2.5, cache: bool = True,
                        **mesh) -> dict:
    r"""Paint the domain colouring of a complex function as vector paths, crisp at any zoom, for stills and PDFs.

    There are ``n`` phase sectors, each the colour of its middle phase, painted as wedges $\arg f \in [\theta_k, \dots)$
    one over the other. Each is cut by two nested half-plane clips (so neighbouring sectors never leave a hairline
    between them) from a quadtree triangle mesh refined where the phase bends. Modulus lines $\lvert f\rvert = b^k$
    ($b$ = ``base``) go on top (``modulus="lines"``; None: none). The paths of an (f, window, options) are cached, so
    a still held over many frames costs nothing after the first. Returns {"sectors": [path data], "lines": path
    data}."""
    key = _vec_key(P, f, n, modulus, base, stops, min_gap, tuple(sorted(mesh.items())))
    got = _VEC_CACHE.get(key) if cache else None
    if got is None:
        got = _vector_paths(P, f, n, modulus, base, stops, min_gap, **mesh)
        if cache:
            if len(_VEC_CACHE) > 24:
                _VEC_CACHE.clear()
            _VEC_CACHE[key] = got
    s = _draw.session()
    from .. import check as _check
    _check.add(_check.Item("shape", (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h), _draw._origin()))
    for d, col in got["sectors"]:
        if d:
            s.queue("path.create", d=d, closed=True, appearance={"fill": col, "stroke": None})
    if got["lines"]:
        s.queue("path.create", d=got["lines"], closed=False,
                appearance={"fill": None, "stroke": T().bg, "width": line_width, "cap": "round", "join": "round",
                            "opacity": line_opacity})
    return got


def _vector_paths(P, f, n, modulus, base, stops, min_gap, **mesh):
    from ..three.iso import boundary
    from .theme import phase_colors
    M = _Mesh(P, f, n=n, base=base, modulus=modulus == "lines", **mesh)
    A = _attrs(M, base)
    F = M.F
    B = boundary(F, len(A))
    th = -np.pi + 2 * np.pi * np.arange(n) / n
    lut = phase_lut(256, stops)

    def col(k):
        c = th[k] + np.pi / n
        i = int(np.floor(np.mod(c, 2 * np.pi) / (2 * np.pi) * 256)) % 256
        return "#%02X%02X%02X" % tuple(lut[i])
    # Painted one over another: the window in sector 0's colour, then for k = 1 … n−1 the wedge from θ_k to the
    # middle of a sector painted later (to π for the last). Each sector edge is then the start edge of exactly one
    # wedge, lying over its neighbour's colour, and every far edge is covered whole by a later wedge: no hairline
    # of anything else along an edge, wherever the renderer's antialiasing puts it.
    delta = 2 * np.pi / n
    sectors = [(_region_d(M, A, F, B, 0.0), col(0))]
    for k in range(1, n):
        far = np.pi if k == n - 1 else min(th[k] + np.pi - delta / 2, np.pi - delta / 2)
        A1, F1, B1 = _half(A, F, B, th[k], True)
        A2, F2, B2 = _half(A1, F1, B1, far, False)
        sectors.append((_region_d(M, A2, F2, B2), col(k)))
    lines = ""
    if modulus == "lines":
        lines = _lines_d(_modulus_segments(M, A, None, min_gap), _box(P))
    del phase_colors
    return {"sectors": sectors, "lines": lines, "triangles": len(F)}


def phase_net(P, f, n: int = 12, base: float = 2.0, phase: bool = True, modulus: bool = True, color=None,
              width: float = 0.7, opacity: float = 70.0, min_gap: float = 2.5, cache: bool = True, **mesh):
    r"""Draw the net of phase and modulus lines of a complex function, which cross at right angles where it is
    conformal.

    Over ``P``'s window it draws the isochromatic lines $\arg f = -\pi + 2\pi k/n$ (each in its phase's colour, or
    ``color``) and the modulus lines $\lvert f\rvert = b^k$ with $b$ = ``base`` (``color`` or the theme's ink),
    crossing at right angles wherever $f'(z) \ne 0$. They are vector paths from the refined mesh (cached like
    :func:`domain_color_vector`)."""
    key = _vec_key(P, f, "net", n, base, phase, modulus, min_gap, tuple(sorted(mesh.items())))
    got = _VEC_CACHE.get(key) if cache else None
    if got is None:
        M = _Mesh(P, f, n=n, base=base, modulus=modulus, **mesh)
        A = _attrs(M, base)
        V = M.pt(A[:, :2])
        ph = []
        if phase:
            for k in range(n):
                t = -np.pi + 2 * np.pi * k / n
                s = A[:, 3] * np.cos(t) - A[:, 2] * np.sin(t)
                c = A[:, 2] * np.cos(t) + A[:, 3] * np.sin(t)  # the ray, not the whole line through 0
                ph.append((_lines_d(_segments_at(V, M.F, s, 0.0, c)), t))
        got = {"phase": ph, "modulus": _lines_d(_modulus_segments(M, A, None, min_gap), _box(P)) if modulus else ""}
        if cache:
            if len(_VEC_CACHE) > 24:
                _VEC_CACHE.clear()
            _VEC_CACHE[key] = got
    from .theme import phase_colors
    s = _draw.session()
    look = {"fill": None, "width": width, "cap": "round", "join": "round", "opacity": opacity}
    for d, t in got["phase"]:
        if d:
            s.queue("path.create", d=d, closed=False, appearance={**look, "stroke": color or phase_colors(t)})
    if got["modulus"]:
        s.queue("path.create", d=got["modulus"], closed=False, appearance={**look, "stroke": color or T().ink})
    return got


def phase_wheel_stops(stops=None, brightness: float = 0.92) -> list:
    r"""The phase loop as gradient stops, for a conic gradient mixed in OKLab (``method="perceptual"``).

    The loop's colours (default the theme's sky, lilac, violet, deep) sit at offsets proportional to the OKLab
    distance walked from the first, and the first closes the loop at 1, so the gradient runs the loop at an even
    perceptual speed exactly as :func:`domain_rgb` colours phases. Each colour is darkened by ``brightness``, as the
    domain colouring's are."""
    from .theme import _oklab, math_theme
    t = math_theme()
    loop = list(stops or (t.sky, t.lilac, t.violet, t.deep))
    labs = np.array([_oklab(_hex_rgb(c)) for c in loop + loop[:1]])
    at = np.r_[0.0, np.cumsum(np.linalg.norm(np.diff(labs, axis=0), axis=1))]
    at = at / at[-1]

    def dim(c):
        r, g, b = np.clip(np.asarray(_hex_rgb(c)) * brightness, 0, 1)
        return "#%02x%02x%02x" % (round(r * 255), round(g * 255), round(b * 255))

    return [{"offset": float(o), "color": dim(c)} for o, c in zip(at, loop + loop[:1])]


def phase_wheel(x: float, y: float, r: float, hole: float = 0.0, stops=None, brightness: float = 0.92,
                hue: bool = False, **look):
    r"""Draw the key of a phase portrait: a disc coloured by angle, with $\arg = 0$ to the right.

    The disc (or a ring, with ``hole`` the inner radius) is filled with a conic gradient that sweeps the phase loop
    of :func:`domain_rgb` once around ``(x, y)``, counter-clockwise as the argument grows, so it reads the colours
    of :func:`domain_color` back as angles. With ``hue=True`` it is the plain hue wheel instead: red, green, blue
    and back to red mixed around the hue wheel (Hue Counterclockwise), for HSV-style domain colourings. Other
    keyword arguments (``stroke``, ``width``…) are the shape's look; it has no stroke by default.

        P = sx.Plot(0, 0, 360, 270, (-2, 2), (-1.5, 1.5)); sm.domain_color(P, lambda z: z**3 - 1)
        sm.phase_wheel(410, 60, 34, hole=14)                     # the key beside the plot"""
    from .. import draw as sx
    if hue:
        stops_, method = ["#ff0000", "#00ff00", "#0000ff", "#ff0000"], "hue-counterclockwise"
    else:
        stops_, method = phase_wheel_stops(stops, brightness), "perceptual"
    fill = sx.gradient(stops_, kind="conic", center=(x, y), radius=r, mirror=True, method=method)
    look.setdefault("stroke", None)
    if hole > 0:
        from ..geo.shapes import annulus
        return annulus(x, y, r, hole, fill=fill, **look)
    return sx.circle(x, y, r, fill=fill, **look)
