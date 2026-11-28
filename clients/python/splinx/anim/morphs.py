"""Shape morphs, in which drawings are captured as cubic Bézier paths, put in correspondence and interpolated.

A morph turns one drawing into another continuously, which is how an equation is rearranged on screen or a square
becomes a circle. This module captures what a drawing function draws, decides which shape becomes which, and draws
any in-between; the transitions of the timeline (``Transform`` and its relatives) are built on it.

    square = lambda: sx.rect(40, 40, 80, 80, fill="#0500b5", stroke=None)
    circle = lambda: sx.circle(220, 80, 45, fill="#0500b5", stroke=None)
    sx.morph(square, circle, 0.5)                      # the shape half way, in a scene or a figure
    sx.play(sx.Transform(square, circle), duration=1.5)

A drawing (a function that draws with :mod:`splinx.draw`, or a :class:`Drawing`) is captured as items: one per drawn
shape, each a list of subpaths of cubic segments with its look. Two drawings correspond item by item, in drawing
order (or by key, see :func:`key`). Within a pair of items, subpaths are paired by kind (open or closed, and winding
for fills) and position. Each pair is resampled to the same number of segments, spread by arc length (the curves
themselves are kept exactly, since segments are only split), and a closed pair is rotated (and turned around when the
windings differ) so its starting points line up with the least travel. A subpath without a partner shrinks into, or
grows out of, a point. The in-between shape blends the two outlines about their centres while the centre travels a
straight line (or an arc: ``arc=`` degrees).
"""
from __future__ import annotations

import hashlib
import json
import math
import re
from contextlib import contextmanager

import numpy as np

from .. import check as _check
from .. import draw as _draw
from ..client import Pending, source, source_of

__all__ = ["Drawing", "Item", "capture", "morph", "parse_path", "path_d", "resample", "Morph", "lerp_color", "key", "partial"]

_TOK = re.compile(r"[MmLlHhVvCcSsQqTtZzAa]|[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")


# ---------------------------------------------------------------- path data
def _line(p, q):
    p, q = np.asarray(p, float), np.asarray(q, float)
    return np.array([p, p + (q - p) / 3, p + 2 * (q - p) / 3, q])


def parse_path(d: str) -> list:
    """Parse SVG path data into a list ``[(segments, closed)]`` of subpaths.

    ``segments`` is an (n, 4, 2) array of cubic Bézier control points. Lines and quadratic curves become cubics;
    arcs become lines (the drawing API doesn't emit them)."""
    toks = _TOK.findall(d or "")
    subs, segs = [], []
    cur = start = np.zeros(2)
    last_c = None  # the previous cubic's second control point (for S)
    last_q = None  # the previous quadratic's control point (for T)
    cmd, i = None, 0

    def num():
        nonlocal i
        v = float(toks[i])
        i += 1
        return v

    def finish(closed):
        nonlocal segs
        if segs:
            subs.append((np.array(segs, float), closed))
        segs = []

    while i < len(toks):
        t = toks[i]
        if t.isalpha():
            cmd = t
            i += 1
            if cmd in "Zz":
                if segs and np.hypot(*(cur - start)) > 1e-9:
                    segs.append(_line(cur, start))
                finish(True)
                cur = start.copy()
                last_c = last_q = None
                continue
        elif cmd is None:
            i += 1
            continue
        rel = cmd.islower()
        base = cur if rel else np.zeros(2)
        C = cmd.upper()
        try:
            if C == "M":
                finish(False)
                cur = base + [num(), num()]
                start = cur.copy()
                cmd = "l" if rel else "L"  # following pairs are lines
                last_c = last_q = None
            elif C == "L":
                p = base + [num(), num()]
                segs.append(_line(cur, p))
                cur, last_c, last_q = p, None, None
            elif C == "H":
                x = num()
                p = np.array([x + (cur[0] if rel else 0), cur[1]])
                segs.append(_line(cur, p))
                cur, last_c, last_q = p, None, None
            elif C == "V":
                y = num()
                p = np.array([cur[0], y + (cur[1] if rel else 0)])
                segs.append(_line(cur, p))
                cur, last_c, last_q = p, None, None
            elif C == "C":
                c1, c2, p = base + [num(), num()], base + [num(), num()], base + [num(), num()]
                segs.append(np.array([cur, c1, c2, p]))
                cur, last_c, last_q = p, c2, None
            elif C == "S":
                c1 = 2 * cur - last_c if last_c is not None else cur.copy()
                c2, p = base + [num(), num()], base + [num(), num()]
                segs.append(np.array([cur, c1, c2, p]))
                cur, last_c, last_q = p, c2, None
            elif C in "QT":
                if C == "Q":
                    q = base + [num(), num()]
                else:
                    q = 2 * cur - last_q if last_q is not None else cur.copy()
                p = base + [num(), num()]
                segs.append(np.array([cur, cur + 2 / 3 * (q - cur), p + 2 / 3 * (q - p), p]))
                cur, last_c, last_q = p, None, q
            elif C == "A":
                for _ in range(5):
                    num()
                p = base + [num(), num()]
                segs.append(_line(cur, p))
                cur, last_c, last_q = p, None, None
            else:
                i += 1
        except (IndexError, ValueError):
            break
    finish(False)
    return subs


_FORMATS: dict = {}


def path_d(subs, digits: int = 2) -> str:
    """Format a list ``[(segments, closed)]`` of subpaths as SVG path data with absolute M, C and Z commands.

    One format string per segment count, so a subpath is formatted in one step (this runs for every shape of every
    frame of a morph)."""
    out = []
    i, subs = 0, [(sg, c) for sg, c in subs if len(sg)]
    while i < len(subs):
        # a run of subpaths with as many segments: one format string, one formatting step
        m, closed = len(subs[i][0]), bool(subs[i][1])
        j = i
        while j < len(subs) and len(subs[j][0]) == m and bool(subs[j][1]) == closed:
            j += 1
        key = (m, closed, digits)
        f = _FORMATS.get(key)
        if f is None:
            n = f"%.{digits}f,%.{digits}f"
            f = _FORMATS[key] = "M" + n + " " + " ".join(["C" + " ".join([n] * 3)] * m) + (" Z" if closed else "")
        run = np.stack([sg for sg, _ in subs[i:j]])                     # (k, m, 4, 2)
        vals = np.concatenate([run[:, 0, 0], run[:, :, 1:].reshape(j - i, -1)], 1)
        out.append(" ".join([f] * (j - i)) % tuple(vals.ravel().tolist()))
        i = j
    return " ".join(out)


# ---------------------------------------------------------------- curves
_T8 = np.linspace(0, 1, 9)
_B8 = np.stack([(1 - _T8) ** 3, 3 * (1 - _T8) ** 2 * _T8, 3 * (1 - _T8) * _T8 ** 2, _T8 ** 3], 1)  # (9, 4)


def _lengths(segs) -> np.ndarray:
    pts = np.einsum("tk,nkd->ntd", _B8, segs)
    return np.hypot(*np.diff(pts, axis=1).transpose(2, 0, 1)).sum(1)


def _split(seg, t):
    a, b, c, d = seg
    ab, bc, cd = a + (b - a) * t, b + (c - b) * t, c + (d - c) * t
    abc, bcd = ab + (bc - ab) * t, bc + (cd - bc) * t
    m = abc + (bcd - abc) * t
    return np.array([a, ab, abc, m]), np.array([m, bcd, cd, d])


def _pieces(seg, k):
    """The cubic split into k pieces of equal parameter length."""
    out, rest = [], seg
    for j in range(k - 1):
        left, rest = _split(rest, 1.0 / (k - j))
        out.append(left)
    out.append(rest)
    return out


def partial(segs, p: float) -> np.ndarray:
    """Return the first fraction ``p`` (from 0 to 1) of a curve by arc length, as segments with the last one split."""
    segs = np.asarray(segs, float)
    if p >= 1 or not len(segs):
        return segs.copy()
    if p <= 0:
        return segs[:0].copy()
    L = _lengths(segs)
    cum = np.cumsum(L)
    goal = p * cum[-1]
    k = int(np.searchsorted(cum, goal))
    k = min(k, len(segs) - 1)
    before = cum[k - 1] if k else 0.0
    t = (goal - before) / L[k] if L[k] > 1e-12 else 1.0
    head, _ = _split(segs[k], min(1.0, max(0.0, t)))
    return np.concatenate([segs[:k], head[None]])


def resample(segs, m: int) -> np.ndarray:
    """Return the same curve as ``m`` segments of about equal arc length.

    ``m`` must be at least the number of segments the curve has; the curve itself is unchanged, only split."""
    segs = np.asarray(segs, float)
    n = len(segs)
    if m <= n:
        return segs.copy()
    L = _lengths(segs)
    total = L.sum()
    target = L / total * m if total > 1e-12 else np.full(n, m / n)
    k = np.maximum(1, np.floor(target)).astype(int)
    while k.sum() < m:
        k[np.argmax(target - k)] += 1
    while k.sum() > m:
        j = np.argmax(np.where(k > 1, k - target, -np.inf))
        k[j] -= 1
    out = []
    for s, kk in zip(segs, k):
        out.extend(_pieces(s, int(kk)))
    return np.array(out)


def _reverse(segs):
    return segs[::-1, ::-1].copy()


def _area(segs) -> float:
    """Signed area of a closed path (shoelace over its sampled outline; positive: clockwise on screen, y down)."""
    pts = np.einsum("tk,nkd->ntd", _B8[:-1], segs).reshape(-1, 2)
    x, y = pts[:, 0], pts[:, 1]
    return 0.5 * float(np.dot(x, np.roll(y, -1)) - np.dot(y, np.roll(x, -1)))


def _centroid(segs):
    pts = np.einsum("tk,nkd->ntd", _B8[:-1], segs).reshape(-1, 2)
    return pts.mean(0)


def _align_closed(a, b):
    """b rotated (its starting segment changed) to line up with a: least summed squared anchor distance."""
    A, B = a[:, 0], b[:, 0]
    m = len(A)
    idx = (np.arange(m)[:, None] + np.arange(m)[None, :]) % m  # idx[r, i] = (i + r) % m
    cost = ((B[idx] - A[None]) ** 2).sum((1, 2))
    return np.roll(b, -int(np.argmin(cost)), axis=0)


# ---------------------------------------------------------------- captured drawings
class Item:
    """One drawn shape, holding its subpaths and its look.

    The subpaths are ``[(segments, closed)]``; the look is fill, stroke, width, dash, cap and opacity."""

    __slots__ = ("subs", "look", "key", "meta", "src", "raw")

    def __init__(self, subs, look, key=None, meta=None, src=None):
        self.subs, self.look, self.key, self.meta = subs, dict(look), key, dict(meta or {})
        self.raw = None  # the path data it was captured from (drawn again as it is, not formatted anew)
        # The script line that drew it (splinx.client.source): drawn again, the object records it.
        self.src = src

    def points(self) -> np.ndarray:
        return np.concatenate([s.reshape(-1, 2) for s, _ in self.subs]) if self.subs else np.zeros((0, 2))

    def bbox(self):
        P = self.points()
        if not len(P):
            return (0.0, 0.0, 0.0, 0.0)
        return (float(P[:, 0].min()), float(P[:, 1].min()), float(P[:, 0].max()), float(P[:, 1].max()))

    def center(self) -> np.ndarray:
        x0, y0, x1, y1 = self.bbox()
        return np.array([(x0 + x1) / 2, (y0 + y1) / 2])

    def transformed(self, M) -> "Item":
        r"""Return this item under the affine map ``M``, with stroke widths scaled along.

        ``M`` is a $2 \times 3$ matrix $[A \mid b]$ acting as $x \mapsto A x + b$."""
        M = np.asarray(M, float)
        subs = [(s @ M[:, :2].T + M[:, 2], c) for s, c in self.subs]
        look = dict(self.look)
        k = math.sqrt(abs(np.linalg.det(M[:, :2])))
        if look.get("width") is not None and look.get("stroke"):
            look["width"] = look["width"] * k
        if look.get("dash"):
            look["dash"] = [v * k for v in look["dash"]]
        return Item(subs, look, self.key, self.meta, self.src)

    def d(self) -> str:
        return path_d(self.subs)


class ImageRef:
    """A captured raster image (from ``sx.image``) with its pixels, smoothing and digest.

    An :class:`Item` with ``meta["image"]`` is an image placed in its outline's box, a rectangle that moves and
    scales carry along and opacity fades. The pixels are never encoded again; the digest names the image already
    sent."""

    __slots__ = ("arr", "smooth", "digest", "name")

    def __init__(self, arr, smooth=False, digest=None, name="img"):
        self.arr, self.smooth, self.name = arr, bool(smooth), name
        self.digest = digest or _draw._image_digest(arr, smooth)

    def __repr__(self):
        return f"ImageRef({self.digest.hex()})"

    __str__ = __repr__


def _image(it: Item):
    """The :class:`ImageRef` of an image item, else None."""
    return it.meta.get("image") if it.meta else None


class Drawing:
    """A list of captured items that draws them again when called.

    It can therefore stand wherever a drawing function can."""

    def __init__(self, items=None):
        self.items: list[Item] = list(items or [])

    def __call__(self):
        emit(self.items)

    def __len__(self):
        return len(self.items)

    def bbox(self):
        boxes = [it.bbox() for it in self.items if it.subs]
        if not boxes:
            return (0.0, 0.0, 0.0, 0.0)
        b = np.array(boxes)
        return (float(b[:, 0].min()), float(b[:, 1].min()), float(b[:, 2].max()), float(b[:, 3].max()))

    def center(self) -> np.ndarray:
        x0, y0, x1, y1 = self.bbox()
        return np.array([(x0 + x1) / 2, (y0 + y1) / 2])

    def transformed(self, M) -> "Drawing":
        return Drawing([it.transformed(M) for it in self.items])

    def shifted(self, dx, dy) -> "Drawing":
        return self.transformed([[1, 0, dx], [0, 1, dy]])

    def digest(self) -> str:
        h = hashlib.sha1()
        for it in self.items:
            h.update(json.dumps([it.look, it.key, sorted((k, str(v)) for k, v in it.meta.items())], sort_keys=True,
                                default=str).encode())
            for s, c in it.subs:
                h.update(np.round(s, 3).tobytes())
                h.update(b"Z" if c else b"-")
        return h.hexdigest()


_PARSE_CACHE: dict = {}


def _parsed(d: str) -> list:
    """:func:`parse_path` of ``d``, kept: a scene captured every frame (a transition, an inset) draws mostly the
    same shapes each time, so each is parsed once. The arrays are shared, read-only (transforms make new ones)."""
    subs = _PARSE_CACHE.get(d)
    if subs is None:
        subs = parse_path(d)
        for sg, _ in subs:
            sg.flags.writeable = False
        if len(_PARSE_CACHE) > 4096:
            _PARSE_CACHE.clear()
        _PARSE_CACHE[d] = subs
    return list(subs)


class _Capture:
    """Stands in for a Session while a drawing function runs: keeps each shape as an :class:`Item`."""

    kind = "capture"

    def __init__(self, forward: tuple = ()):
        self.items: list[Item] = []
        self._queue: list = []
        self.prelude = None
        self.requests = 0
        # commands that aren't shapes, kept as they are to be sent on afterwards (a camera's redraw forwards the
        # frame's finish pass, which applies to the whole frame and doesn't move with the view)
        self.forward, self.forwarded = tuple(forward), []

    hints: list = []

    def hinted(self, latex: str, extra=()) -> str:
        """The label with every occurrence of each hinted part (and ``extra`` ``(part, tag)``) wrapped in
        ``\\morphid`` (longest parts first)."""
        from ..tex import tag_parts
        return tag_parts(latex, list(self.hints) + list(extra))

    def next_group(self) -> int:
        """A new number for the glyphs of one label."""
        self.groups = getattr(self, "groups", 0) + 1
        return self.groups

    def queue(self, command, **p):
        from .export import _ellipse_d, _rect_d

        ap = p.get("appearance") or {}
        if command == "path.create":
            d = p.get("d")
        elif command == "shape.ellipse":
            d = _ellipse_d(p["x"], p["y"], p["width"], p["height"])
        elif command == "shape.rectangle":
            d = _rect_d(p["x"], p["y"], p["width"], p["height"], p.get("radius", 0))
        elif command == "transparency.set":
            for i in p.get("ids") or []:
                if isinstance(i, int) and 1 <= i <= len(self.items):
                    self.items[i - 1].look["opacity"] = p.get("opacity", 100)
            d = None
        elif command in self.forward:
            self.forwarded.append((command, p))
            d = None
        else:
            raise NotImplementedError(f"transitions can't capture `{command}`; draw it with sx.add() instead")
        if d:
            look = {"fill": ap.get("fill"), "stroke": ap.get("stroke"),
                    "width": ap.get("width", 1.0) if ap.get("stroke") else 0.0,
                    "dash": ap.get("dash"), "cap": ap.get("cap", "butt"), "opacity": ap.get("opacity", 100)}
            subs = _parsed(d)
            if subs:
                self.items.append(Item(subs, look, "/".join(_KEYS) or None, p.get("_meta"), source()))
                self.items[-1].raw = d
        h = Pending(self, "engine.execute", {"command": command, "params": p}, "?")
        h.done = True
        h._result = {"id": len(self.items)}
        return h

    def place_array(self, arr, x, y, w, h, smooth=False, opacity=None, digest=None, name="img"):
        """``sx.image`` in a capture: an image item, its box as its outline (no encoding)."""
        from .export import _rect_d
        x, y, w, h = float(x), float(y), float(w), float(h)
        look = {"fill": None, "stroke": None, "width": 0.0, "dash": None, "cap": "butt",
                "opacity": 100 if opacity is None else opacity}
        meta = {"image": ImageRef(arr, smooth, digest, name or "img")}
        self.items.append(Item(_parsed(_rect_d(x, y, w, h)), look, "/".join(_KEYS) or None, meta, source()))
        h_ = Pending(self, "engine.execute", {"command": "file.place", "params": {}}, "?")
        h_.done = True
        h_._result = {"id": len(self.items)}
        return h_

    def ex(self, command, **p):
        raise NotImplementedError(f"transitions can't capture `{command}` (read-backs); draw it with "
                                  "sx.add() instead")

    def call(self, method, params=None):
        raise NotImplementedError(f"transitions can't capture `{method}`")

    def flush(self):
        pass

    def _run_prelude(self):
        pass


def capture(obj, hints=None) -> Drawing:
    """Capture what a drawing function draws as a :class:`Drawing`, without sending anything to the engine.

    A Drawing is returned as it is. ``hints`` is a list ``[(latex part, tag)]``: in LaTeX labels, those parts are
    tagged as if written ``\\morphid{tag}{part}``."""
    if isinstance(obj, Drawing):
        return obj
    if not callable(obj):
        raise TypeError(f"expected a drawing function or a Drawing, not {type(obj).__name__}")
    rec = _Capture()
    rec.hints = list(hints or [])
    saved, saved_items = _draw._S, _check.items()
    _draw._S = rec
    try:
        obj()
    finally:
        _draw._S = saved
        _check._items[:] = saved_items
    return Drawing(rec.items)


def _appearance(look: dict) -> dict:
    ap = {"fill": look.get("fill") or None, "stroke": look.get("stroke") or None}
    if ap["stroke"]:
        ap.update(width=look.get("width", 1.0), cap=look.get("cap") or "butt", join="round", dash=look.get("dash"))
    op = look.get("opacity", 100)
    if op is not None and op < 100:
        ap["opacity"] = round(max(0.0, float(op)), 2)
    return ap


def emit(items):
    """Draw items, consecutive ones with the same look (and source line) as one compound path."""
    s = _draw.session()
    run, run_look, run_src = [], None, None

    def flush():
        if run:
            ap = _appearance(run_look)
            closed = all(c for it in run for _, c in it.subs)
            raw = run[0].raw if len(run) == 1 else None
            with source_of(run_src):
                s.queue("path.create", d=raw or path_d([sc for it in run for sc in it.subs]), closed=closed,
                        appearance=ap)

    for it in items:
        if not it.subs or (it.look.get("opacity", 100) or 0) <= 0:
            continue
        ref = _image(it)
        if ref is not None:
            # an image, in its box: drawn in its place among the paths (by its digest: no encoding)
            flush()
            run, run_look, run_src = [], None, None
            x0, y0, x1, y1 = it.bbox()
            op = it.look.get("opacity", 100)
            with source_of(it.src):
                _draw.image(ref.arr, x0, y0, x1 - x0, y1 - y0, ref.name, smooth=ref.smooth,
                            opacity=None if op is None or op >= 100 else op, _digest=ref.digest)
            continue
        if not (it.look.get("fill") or it.look.get("stroke")):
            continue
        if run and it.look == run_look and it.src is run_src:
            run.append(it)
        else:
            flush()
            run, run_look, run_src = [it], it.look, it.src
    flush()


# ---------------------------------------------------------------- colours (OKLab)
def _rgb(c):
    """'#rgb' / '#rrggbb' (/ '#rrggbbaa', alpha ignored) → floats in [0, 1]; None for anything else."""
    if not isinstance(c, str) or not c.startswith("#"):
        return None
    h = c[1:]
    if len(h) in (3, 4):
        h = "".join(ch * 2 for ch in h[:3])
    if len(h) not in (6, 8):
        return None
    try:
        return np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)], float) / 255
    except ValueError:
        return None


def _to_oklab(rgb):
    c = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
    lms = np.array([[0.4122214708, 0.5363325363, 0.0514459929],
                    [0.2119034982, 0.6806995451, 0.1073969566],
                    [0.0883024619, 0.2817188376, 0.6299787005]]) @ c
    return np.array([[0.2104542553, 0.7936177850, -0.0040720468],
                     [1.9779984951, -2.4285922050, 0.4505937099],
                     [0.0259040371, 0.7827717662, -0.8086757660]]) @ np.cbrt(lms)


def _from_oklab(lab):
    lms = np.array([[1, 0.3963377774, 0.2158037573],
                    [1, -0.1055613458, -0.0638541728],
                    [1, -0.0894841775, -1.2914855480]]) @ lab
    c = np.array([[4.0767416621, -3.3077115913, 0.2309699292],
                  [-1.2684380046, 2.6097574011, -0.3413193965],
                  [-0.0041960863, -0.7034186147, 1.7076147010]]) @ lms ** 3
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, 12.92 * c, 1.055 * c ** (1 / 2.4) - 0.055)


_MIXES: dict = {}


def lerp_color(a: str, b: str, t: float) -> str:
    """Return the colour a fraction ``t`` of the way from ``a`` to ``b``, mixed in OKLab.

    OKLab is perceptually even, so there is no muddy middle and the lightness changes steadily. Both colours are
    hex; anything else switches half way."""
    t = min(1.0, max(0.0, float(t)))
    key = (a, b, round(t, 5))
    c = _MIXES.get(key)
    if c is None:
        if len(_MIXES) > 65536:
            _MIXES.clear()
        c = _MIXES[key] = _lerp_color(a, b, t)
    return c


def _lerp_color(a, b, t):
    ra, rb = _rgb(a), _rgb(b)
    if ra is None or rb is None:
        return a if t < 0.5 else b
    if t == 0:
        return a
    if t == 1:
        return b
    c = _from_oklab(_to_oklab(ra) + (_to_oklab(rb) - _to_oklab(ra)) * t)
    return "#" + "".join(f"{round(float(v) * 255):02X}" for v in c)


def _mix_looks(la: dict, lb: dict, s: float) -> list:
    """The look(s) of an in-between: colours mixed in OKLab, widths and opacity linearly. A fill (or stroke) only
    one end has fades in or out, so then the fill and the stroke come apart: ``[(look, kind)]`` with kind
    ``both`` | ``fill`` | ``stroke``."""
    u = min(1.0, max(0.0, s))
    op = (la.get("opacity", 100) or 0) * (1 - u) + (lb.get("opacity", 100) or 0) * u
    fa, fb, sa, sb = la.get("fill"), lb.get("fill"), la.get("stroke"), lb.get("stroke")
    fill = lerp_color(fa, fb, u) if fa and fb else (fa or fb)
    fk = 1.0 if fa and fb else (1 - u if fa else u)
    stroke = lerp_color(sa, sb, u) if sa and sb else (sa or sb)
    sk = 1.0 if sa and sb else (1 - u if sa else u)
    wa, wb = (la.get("width") or 0) if sa else None, (lb.get("width") or 0) if sb else None
    width = max(0.0, wa + (wb - wa) * s) if sa and sb else (wa if sa else wb)
    side = la if u < 0.5 else lb
    dash = side.get("dash") if side.get("stroke") else (la.get("dash") or lb.get("dash"))
    cap = (side if side.get("stroke") else (la if sa else lb)).get("cap", "butt")
    base = {"dash": dash, "cap": cap}
    if (not fill or fk == 1) and (not stroke or sk == 1):
        return [({**base, "fill": fill, "stroke": stroke, "width": width or 0.0, "opacity": op}, "both")]
    out = []
    if fill:
        out.append(({**base, "fill": fill, "stroke": None, "width": 0.0, "opacity": op * fk}, "fill"))
    if stroke:
        out.append(({**base, "fill": None, "stroke": stroke, "width": width or 0.0, "opacity": op * sk}, "stroke"))
    return out


# ---------------------------------------------------------------- correspondence
def _arc_point(a, b, s, arc_deg):
    """The point a fraction s of the way from a to b: a straight line, or an arc turning ``arc_deg`` degrees."""
    arc_deg = max(-359.0, min(359.0, float(arc_deg)))
    if abs(arc_deg) < 1e-6 or np.allclose(a, b):
        return a + (b - a) * s
    th = math.radians(arc_deg)
    v = b - a
    o = (a + b) / 2 + np.array([-v[1], v[0]]) / (2 * math.tan(th / 2))
    c, sn = math.cos(th * s), math.sin(th * s)
    r = a - o
    return o + np.array([c * r[0] - sn * r[1], sn * r[0] + c * r[1]])


# How high a travelling glyph passes over its line, in sizes of its label (the engine's CLEAR, 1.3 em)
TRAVEL_CLEAR = 1.3


def _travel_point(a, b, s, arc_deg, lift):
    """Where a travelling glyph is a fraction s of the way from a to b (as equation steps move it): it rises first,
    glides across and lands, ``lift`` over the line (or under it, as the sign of ``arc_deg`` says: positive passes
    over going right and under going left)."""
    def smooth(v):
        v = min(1.0, max(0.0, v))
        return v * v * (3 - 2 * v)
    across = smooth((s - 0.12) / 0.76)
    up = math.sqrt(max(0.0, math.sin(math.pi * min(1.0, max(0.0, s)))))
    over = (arc_deg >= 0) == (b[0] >= a[0])
    return np.array([a[0] + (b[0] - a[0]) * across, a[1] + (b[1] - a[1]) * across + (-lift if over else lift) * up])


def _sub_cost(a, b, ca, cb, sa, sb):
    """How badly subpath a (of an item centred ca, sized sa) fits b: distance of the normalised centroids plus
    the difference in size."""
    pa, pb = (_centroid(a) - ca) / sa, (_centroid(b) - cb) / sb
    la, lb = max(_lengths(a).sum() / sa, 1e-6), max(_lengths(b).sum() / sb, 1e-6)
    return float(np.hypot(*(pa - pb)) + 0.5 * abs(math.log(la / lb)))


def _straight(segs) -> bool:
    """Is every segment a straight line (its control points on the chord, a third of the way in)?"""
    p0, p1, p2, p3 = segs[:, 0], segs[:, 1], segs[:, 2], segs[:, 3]
    return bool(np.allclose(p1, p0 + (p3 - p0) / 3, atol=1e-6) and np.allclose(p2, p0 + 2 * (p3 - p0) / 3, atol=1e-6))


def _same_outline(a, b, tol: float = 0.02) -> bool:
    """Do two subpaths with as many segments have the same control points, up to position and size?"""
    def norm(x):
        p = x.reshape(-1, 2)
        p = p - p.mean(0)
        return p / max(float(np.abs(p).max()), 1e-9)
    return float(np.abs(norm(a) - norm(b)).max()) < tol


class _Pair:
    """Two items put in correspondence: per subpath pair, both outlines about their item's centre with equal
    segment counts; the look of each end."""

    fade = None  # "out" / "in": a glyph merging into / splitting from a partner another glyph has too
    lift = 0.0   # a glyph that travels (equation steps): how high it passes over (or under) the line, in points

    def __init__(self, a: Item, b: Item, arc: float = 0.0):
        self.a, self.b, self.arc = a, b, arc
        self.ca, self.cb = a.center(), b.center()
        ba, bb = a.bbox(), b.bbox()
        sa = max(ba[2] - ba[0], ba[3] - ba[1], 1e-6)
        sb = max(bb[2] - bb[0], bb[3] - bb[1], 1e-6)
        self.sa, self.sb = sa, sb
        ia, ib = _image(a), _image(b)
        self.image = None if ia is None and ib is None else ("same" if ia is not None and ib is not None and
                                                             ia.digest == ib.digest else "cross")
        if self.image:
            self.subs = []
            return
        filled = bool(a.look.get("fill") or b.look.get("fill"))
        A = [(s - self.ca, c) for s, c in a.subs]
        B = [(s - self.cb, c) for s, c in b.subs]
        # one winding convention for both: the largest closed subpath of b turns the way a's does
        def main_sign(subs):
            closed = [(abs(_area(s)), np.sign(_area(s))) for s, c in subs if c]
            return max(closed)[1] if closed else 0

        if main_sign(A) and main_sign(B) and main_sign(A) != main_sign(B):
            B = [(_reverse(s) if c else s, c) for s, c in B]

        def kind(s, c):
            return (c, np.sign(_area(s)) if c and filled else 0)

        pairs, left_b = [], list(range(len(B)))
        cand = sorted((_sub_cost(A[i][0], B[j][0], np.zeros(2), np.zeros(2), sa, sb), i, j)
                      for i in range(len(A)) for j in range(len(B)) if kind(*A[i]) == kind(*B[j]))
        used_a = set()
        for _, i, j in cand:
            if i in used_a or j not in left_b:
                continue
            used_a.add(i)
            left_b.remove(j)
            pairs.append((i, j))
        out = []
        for i, j in sorted(pairs):
            out.append(self._match(A[i], B[j]))
        # without a partner: shrink into (grow out of) the point where it sits, mapped into the other item
        for i in range(len(A)):
            if i not in used_a:
                s, c = A[i]
                p = _centroid(s) * (sb / sa)
                out.append((s, np.broadcast_to(p, s.shape).copy(), c))
        for j in left_b:
            s, c = B[j]
            p = _centroid(s) * (sa / sb)
            out.append((np.broadcast_to(p, s.shape).copy(), s, c))
        self.subs = out

    @staticmethod
    def _match(sa, sb):
        (a, ca), (b, cb) = sa, sb
        # The same outline (moved, scaled): its own segments line up already. Otherwise enough segments to
        # spread by arc length for a good correspondence.
        # Two polygons with as many sides: corner to corner.
        if len(a) == len(b) and (_same_outline(a, b) or (_straight(a) and _straight(b))):
            m = len(a)
        else:
            m = max(len(a), len(b), 16)
        a, b = resample(a, m), resample(b, m)
        if ca and cb:
            # line up the starting points; for an outline drawn the other way round, also try it reversed
            b1 = _align_closed(a, b)
            if np.sign(_area(a)) != np.sign(_area(b)):
                b2 = _align_closed(a, _reverse(b))
                if ((b2[:, 0] - a[:, 0]) ** 2).sum() < ((b1[:, 0] - a[:, 0]) ** 2).sum():
                    b1 = b2
            b = b1
        elif not ca and not cb:
            rb = _reverse(b)
            if ((rb - a) ** 2).sum() < ((b - a) ** 2).sum():
                b = rb
        return a, b, ca and cb

    def at(self, s: float, arc: float | None = None) -> list:
        """The in-between at s (0: a, 1: b; beyond them the outline carries on, for easings that overshoot): one
        item, or two (fill and stroke) when only one end has a fill or a stroke."""
        if s == 0:
            return [] if self.fade == "in" else [self.a]
        if s == 1:
            return [] if self.fade == "out" else [self.b]
        if self.lift and arc is None:
            c = _travel_point(self.ca, self.cb, s, self.arc, self.lift)
        else:
            c = _arc_point(self.ca, self.cb, s, self.arc if arc is None else arc)
        if self.image:
            return self._image_at(s, c)
        if self.fade:
            # an extra glyph keeps its own outline: it flies into (out of) its partner, resized to it, fading
            it, own, other = (self.a, self.sa, self.sb) if self.fade == "out" else (self.b, self.sb, self.sa)
            g = s if self.fade == "out" else 1 - s
            k = 1 + (other / own - 1) * g
            o = it.center()
            moved = it.transformed([[k, 0, c[0] - k * o[0]], [0, k, c[1] - k * o[1]]])
            look = _mix_looks(self.a.look, self.b.look, s)[0][0]
            moved.look.update(fill=look.get("fill") or moved.look.get("fill"))
            return [_faded(moved, 1 - s / 0.7 if self.fade == "out" else (s - 0.3) / 0.7)]
        subs = [((1 - s) * a + s * b + c, closed) for a, b, closed in self.subs]
        end = self.b if s >= 0.5 else self.a
        return [Item(subs, look, end.key, None, end.src) for look, _ in _mix_looks(self.a.look, self.b.look, s)]

    def _image_at(self, s: float, c) -> list:
        """An image's in-between: its box travels (centre on the path, size blended) and its opacity blends; two
        different images (or an image and a shape) cross-fade in that box, the new one over the old."""
        ba, bb = self.a.bbox(), self.b.bbox()
        w = (ba[2] - ba[0]) * (1 - s) + (bb[2] - bb[0]) * s
        h = (ba[3] - ba[1]) * (1 - s) + (bb[3] - bb[1]) * s
        box = (c[0] - w / 2, c[1] - h / 2, c[0] + w / 2, c[1] + h / 2)
        oa, ob = self.a.look.get("opacity", 100) or 0, self.b.look.get("opacity", 100) or 0
        if self.image == "same":
            it = _boxed(self.b if s >= 0.5 else self.a, box)
            it.look["opacity"] = oa + (ob - oa) * s
            return [it]
        # the old one stays opaque under the new one until half way (no dip in the middle), then goes
        u = min(1.0, max(0.0, s))
        return [x for x in (_faded(_boxed(self.a, box), min(1.0, 2 * (1 - u))), _faded(_boxed(self.b, box), u))
                if (x.look.get("opacity", 100) or 0) > 0]


def _boxed(it: Item, box) -> Item:
    """The item scaled and moved so its bounding box is ``box``."""
    x0, y0, x1, y1 = it.bbox()
    kx = (box[2] - box[0]) / (x1 - x0) if x1 - x0 > 1e-9 else 1.0
    ky = (box[3] - box[1]) / (y1 - y0) if y1 - y0 > 1e-9 else 1.0
    return it.transformed([[kx, 0, box[0] - kx * x0], [0, ky, box[1] - ky * y0]])


def _faded(it: Item, k: float) -> Item:
    look = dict(it.look)
    look["opacity"] = (look.get("opacity", 100) or 0) * max(0.0, min(1.0, k))
    return Item(it.subs, look, it.key, it.meta, it.src)


UNMATCHED = ("fade", "scale", "morph")


def _scaled(it: Item, k: float) -> Item:
    c = it.center()
    return it.transformed([[k, 0, c[0] * (1 - k)], [0, k, c[1] * (1 - k)]])


def _lcs(x: list, y: list) -> list:
    """Index pairs of a longest common subsequence of x and y."""
    n, m = len(x), len(y)
    L = np.zeros((n + 1, m + 1), int)
    for i in range(n - 1, -1, -1):
        for j in range(m - 1, -1, -1):
            L[i, j] = L[i + 1, j + 1] + 1 if x[i] == y[j] else max(L[i + 1, j], L[i, j + 1])
    out, i, j = [], 0, 0
    while i < n and j < m:
        if x[i] == y[j]:
            out.append((i, j))
            i, j = i + 1, j + 1
        elif L[i + 1, j] >= L[i, j + 1]:
            i += 1
        else:
            j += 1
    return out


def resample_points(P, m):
    """Return a closed polygon resampled to ``m`` points evenly spaced along it."""
    P = np.asarray(P, float)
    Q = np.r_[P, P[:1]]
    L = np.r_[0, np.cumsum(np.hypot(*np.diff(Q, axis=0).T))]
    s = np.linspace(0, L[-1], m, endpoint=False)
    return np.c_[np.interp(s, L, Q[:, 0]), np.interp(s, L, Q[:, 1])]


def _signature(it: Item):
    """An item's outline, centred and scaled to unit size, each subpath (largest first) as 32 points evenly
    spaced along it, and its aspect: what glyphs of the same shape share whatever their size and the label
    they come from."""
    x0, y0, x1, y1 = it.bbox()
    size = max(x1 - x0, y1 - y0, 1e-6)
    c = np.array([(x0 + x1) / 2, (y0 + y1) / 2])
    t = np.linspace(0, 1, 9)[:-1]
    B = np.stack([(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t ** 2, t ** 3], 1)
    areas = [abs(_area(sg)) for sg, _ in it.subs]
    total = max(sum(areas), 1e-9)
    # largest first; subpaths of about the same size (the bars of =) by position
    order = sorted(range(len(it.subs)), key=lambda i: (-round(areas[i] / total, 2),
                                                       *np.round(_centroid(it.subs[i][0]) - c, 1)[::-1]))
    subs = [it.subs[i] for i in order]
    outl = [resample_points((np.einsum("tk,nkd->ntd", B, sg).reshape(-1, 2) - c) / size, 32) for sg, _ in subs]
    return ((x1 - x0) / size, (y1 - y0) / size), outl


_ROLL = (np.arange(32)[:, None] + np.arange(32)[None, :]) % 32


def _alike(sa, sb, tol: float = 0.05) -> bool:
    """Do two signatures show the same shape (up to where each outline starts and which way it runs)?"""
    (aa, pa), (ab, pb) = sa, sb
    if len(pa) != len(pb) or abs(aa[0] - ab[0]) > 0.1 or abs(aa[1] - ab[1]) > 0.1:
        return False
    for p, q in zip(pa, pb):
        best = min(np.sqrt(((q[_ROLL] - p[None]) ** 2).sum(-1)).mean(1).min(),
                   np.sqrt(((q[::-1][_ROLL] - p[None]) ** 2).sum(-1)).mean(1).min())
        if best > tol:
            return False
    return True


def _shape_classes(items: list) -> list:
    """A class number per item: items whose outlines are alike share one (so a glyph is recognised in another
    label even when the typesetter emitted its outline a little differently, or at another size)."""
    reps, out = [], []
    for it in items:
        sig = _signature(it)
        for k, r in enumerate(reps):
            if _alike(sig, r):
                out.append(k)
                break
        else:
            reps.append(sig)
            out.append(len(reps) - 1)
    return out


def _match_glyphs(A: list, B: list, copies: bool) -> tuple:
    """Pairs ``(i, j)`` of glyph items of A and B, the unpaired ones of each, and ``{pair: "out" | "in"}`` for
    the extra glyphs of tagged parts that merge (fading out) / split (fading in).

    Glyphs tagged alike (``\\morphid``, ``match=``) pair among themselves; the rest pair by the longest common
    subsequence of glyphs (so whatever keeps its order stays together; identical glyphs first, then glyphs of
    the same shape, such as a 2 in an exponent and on the line), then the same glyphs left over on both sides in
    order (so moved terms fly to their new places). With ``copies``, a glyph left over on one side pairs with a glyph of the same identity on the other
    anyway (an expansion copies a term out of the original; terms merge back)."""
    pairs, la, lb = [], list(range(len(A))), list(range(len(B)))
    fading: dict = {}
    cls = _shape_classes(A + B)
    ids = {id(it): c for it, c in zip(A + B, cls)}
    exact = {id(it): it.meta.get("glyph") for it in A + B}
    gid = lambda it: ids[id(it)]
    tags_b = {B[j].meta.get("tag") for j in lb} - {None}
    for tag in [t for t in dict.fromkeys(A[i].meta.get("tag") for i in la) if t in tags_b]:
        ta = [i for i in la if A[i].meta.get("tag") == tag]
        tb = [j for j in lb if B[j].meta.get("tag") == tag]
        sub = [(ta[p], tb[q]) for p, q in _lcs([gid(A[i]) for i in ta], [gid(B[j]) for j in tb])]
        ra = [i for i in ta if i not in {p for p, _ in sub}]
        rb = [j for j in tb if j not in {q for _, q in sub}]
        sub += list(zip(ra, rb))
        # tagged parts of different lengths: the extra glyphs split from / merge into the nearest, fading in / out
        # on the way (so the part ends as crisp single glyphs, not copies stacked mid-shape)
        for i in ra[len(rb):]:
            sub.append((i, min(tb, key=lambda j: abs(B[j].center()[0] - A[i].center()[0]))))
            fading[sub[-1]] = "out"
        for j in rb[len(ra):]:
            sub.append((min(ta, key=lambda i: abs(B[j].center()[0] - A[i].center()[0])), j))
            fading[sub[-1]] = "in"
        pairs += sub
        la = [i for i in la if i not in ta]
        lb = [j for j in lb if j not in tb]
    # the same glyph (same font and size) first, then the same shape (a 2 in an exponent and on the line)
    for p, q in _lcs([(gid(A[i]), exact[id(A[i])]) for i in la], [(gid(B[j]), exact[id(B[j])]) for j in lb]):
        pairs.append((la[p], lb[q]))
    done_a, done_b = {i for i, _ in pairs}, {j for _, j in pairs}
    la = [i for i in la if i not in done_a]
    lb = [j for j in lb if j not in done_b]
    for p, q in _lcs([gid(A[i]) for i in la], [gid(B[j]) for j in lb]):
        pairs.append((la[p], lb[q]))
    done_a, done_b = {i for i, _ in pairs}, {j for _, j in pairs}
    la = [i for i in la if i not in done_a]
    lb = [j for j in lb if j not in done_b]
    for i in list(la):  # the same glyph, out of order
        j = next((j for j in lb if gid(B[j]) == gid(A[i])), None)
        if j is not None:
            pairs.append((i, j))
            la.remove(i)
            lb.remove(j)
    if copies:
        for i in list(la):
            js = [j for j in range(len(B)) if gid(B[j]) == gid(A[i])]
            if js:
                pairs.append((i, min(js, key=lambda j: np.hypot(*(B[j].center() - A[i].center())))))
                la.remove(i)
        for j in list(lb):
            is_ = [i for i in range(len(A)) if gid(A[i]) == gid(B[j])]
            if is_:
                pairs.append((min(is_, key=lambda i: np.hypot(*(B[j].center() - A[i].center()))), j))
                lb.remove(j)
    return pairs, la, lb, fading


class Morph:
    """The correspondence between two drawings, computed once, from which any in-between is drawn.

    :meth:`items` gives the in-between at a fraction ``s`` of the way.

    Shapes drawn inside ``with sx.key(name):`` pair with the shapes of the same key in the other drawing (in
    drawing order), the others with each other in drawing order. LaTeX glyphs pair by glyph instead (see
    :func:`_match_glyphs`): ``match={"part of a": "part of b"}`` tags LaTeX parts to pair, as ``\\morphid`` does
    in the source. A shape left without a partner does what ``unmatched`` says: ``"fade"`` out or in where it is,
    ``"scale"`` down to (up from) its centre while fading, or ``"morph"`` into (out of) the nearest shape of its
    key on the other side, so one shape can split into several or several merge into one. The default is
    ``"morph"`` within a key that both drawings have, else ``"fade"``; a glyph left over pairs with the same glyph
    on the other side when there is one (it is copied out of it, or merges into it).

    ``shapes=True`` pairs every shape the way glyphs pair, by its outline (up to position and size), whatever the
    drawing order (as :class:`~splinx.anim.timeline.TransformMatchingShapes` does). With ``arc="auto"`` each
    shape's arc grows with how far it travels (a nudge stays straight, a term crossing the line swings round the others).
    """

    def __init__(self, a, b, arc=0.0, unmatched: str | None = None, match: dict | None = None,
                 shapes: bool = False, guard: bool = False, cancel=None, strike: str | None = None):
        if unmatched is not None and unmatched not in UNMATCHED:
            raise ValueError(f"unmatched must be one of {', '.join(UNMATCHED)}, not {unmatched!r}")
        hints = list((match or {}).items())
        self.a = capture(a, [(p, f"match{k}") for k, (p, _) in enumerate(hints)])
        self.b = capture(b, [(q, f"match{k}") for k, (_, q) in enumerate(hints)])
        self.unmatched = unmatched
        self.replaced = False
        self.carry = None
        self.advice = None
        self.struck: list = []   # [(group, [items])]: struck out (cancel), then gone
        self.strike = strike
        # two LaTeX labels: the engine pairs their glyphs, as equation steps do (see splinx.anim.equations)
        self.engine = None
        if not shapes:
            from .equations import engine_pairs
            # leftover glyphs pair with copies only where the figure package's own matching would copy them
            self.engine = engine_pairs(self.a, self.b, hints=dict(hints) or None, cancel=cancel,
                                       copies=unmatched is None and not (guard and not hints), force=not guard)
        if self.engine is not None:
            self.carry = self.engine["carry"]
        if guard and not hints and not shapes and self.engine is None:
            self.carry = carried(self.a, self.b)
        if guard and (self.engine["replace"] if self.engine is not None else not hints and not shapes):
            if self.carry is not None and self.carry < CARRY_MIN:
                # two different equations: a statement giving way to another, not letters flying about
                self.replaced = True
                self.pairs = []
                self.gone = [(it, False) for it in self.a.items]
                self.new = [(it, False) for it in self.b.items]
                self._lift = 0.35 * float(np.median([it.meta.get("size") or 12 for it in self.a.items + self.b.items]))
                self.advice = (
                    f"a morph between two different equations (only {round(100 * self.carry)} % of the glyphs carry over) "
                    "is shown as one replacing the other. If the new one follows from the first, Write it below it (a "
                    "derivation keeps both on screen); if it rewrites the first, pair the parts that become each other: "
                    "sx.TransformMatchingTex(a, b, key_map={...}). sx.Transform(a, b, force=True) morphs anyway.")
                return
            unmatched = unmatched or ("fade" if self.carry is not None else None)
        buckets: dict = {}
        for side, d in ((0, self.a), (1, self.b)):
            for i, it in enumerate(d.items):
                buckets.setdefault(it.key, ([], []))[side].append(i)
        self.pairs, self.gone, self.new = [], [], []  # pairs: (b index, a index, _Pair)

        tag_names = {f"match{k}": p for k, (p, _) in enumerate(hints)}

        def auto(v, x: Item, y: Item) -> float:
            if v != "auto":
                return float(v or 0.0)
            return auto_arc(x, y)

        def arc_for(x: Item, y: Item) -> float:
            """``arc``: degrees, or ``{name: degrees}`` by key, ``\\morphid`` tag or ``match=`` part ("*": the rest)."""
            if not isinstance(arc, dict):
                return auto(arc, x, y)
            for it in (x, y):
                for name in (it.key, it.meta.get("tag"), tag_names.get(it.meta.get("tag"))):
                    if name is not None and name in arc:
                        return auto(arc[name], x, y)
            return auto(arc.get("*", 0.0), x, y)

        def pair(i, j):
            x, y = self.a.items[i], self.b.items[j]
            self.pairs.append((j, i, _Pair(x, y, arc_for(x, y))))

        def dist(i, j):
            return np.hypot(*(self.b.items[j].center() - self.a.items[i].center()))

        eng_a = {i for p in (self.engine or {}).get("pairs", ()) for i in (p[0],) if i is not None}
        eng_b = {j for p in (self.engine or {}).get("pairs", ()) for j in (p[1],) if j is not None}
        if self.engine is not None:
            arc_auto = arc == "auto" or (isinstance(arc, dict) and not arc)
            groups: dict = {}
            for i, j, motion, deg, group, travel in self.engine["pairs"]:
                if motion == "cancel":
                    groups.setdefault(group, []).append(self.a.items[i])
                elif motion == "fadeOut":
                    self.gone.append((self.a.items[i], unmatched == "scale"))
                elif motion == "fadeIn":
                    self.new.append((self.b.items[j], unmatched == "scale"))
                else:
                    x, y = self.a.items[i], self.b.items[j]
                    self.pairs.append((j, i, _Pair(x, y, deg if arc_auto else arc_for(x, y))))
                    self.pairs[-1][2].fade = {"merge": "out", "split": "in"}.get(motion)
                    if travel and arc_auto:
                        # far, or across the relation: it lifts clear of the line, glides and lands
                        self.pairs[-1][2].lift = TRAVEL_CLEAR * float(x.meta.get("size") or 12)
            self.struck = sorted(groups.items(), key=lambda g: (g[0] is None, g[0] or 0))

        for key, (ia, ib) in buckets.items():
            ia = [i for i in ia if i not in eng_a]
            ib = [j for j in ib if j not in eng_b]
            ga = [i for i in ia if shapes or "glyph" in self.a.items[i].meta]
            gb = [j for j in ib if shapes or "glyph" in self.b.items[j].meta]
            pa = [i for i in ia if i not in set(ga)]
            pb = [j for j in ib if j not in set(gb)]
            n = min(len(pa), len(pb))
            for i, j in zip(pa[:n], pb[:n]):
                pair(i, j)
            shape_mode = unmatched or ("morph" if key is not None and ia and ib else "fade")
            left = [(pa[n:], pb[n:], shape_mode)]
            if ga or gb:
                gp, la, lb, fading = _match_glyphs([self.a.items[i] for i in ga], [self.b.items[j] for j in gb],
                                                   copies=unmatched is None)
                for p, q in gp:
                    pair(ga[p], gb[q])
                    self.pairs[-1][2].fade = fading.get((p, q))
                left.append(([ga[p] for p in la], [gb[q] for q in lb], unmatched or "fade"))
            for ra, rb, mode in left:
                if mode == "morph" and ia and ib:
                    for i in ra:
                        pair(i, min(ib, key=lambda j: dist(i, j)))
                    for j in rb:
                        pair(min(ia, key=lambda i: dist(i, j)), j)
                else:
                    scale = mode == "scale"
                    self.gone += [(self.a.items[i], scale) for i in ra]
                    self.new += [(self.b.items[j], scale) for j in rb]
        # in the order of b; a glyph fading as it merges / splits under the one that stays
        self.pairs.sort(key=lambda p: (p[0], p[2].fade is None, p[1]))

    def items(self, s: float) -> list:
        if s == 0:
            return list(self.a.items)
        if s == 1:
            return list(self.b.items)
        u = min(1.0, max(0.0, s))
        if self.replaced:   # the old statement lifts away and fades; the new one rises into place
            from .. import check as _check
            _check.advise(self.advice)
            k = u * u * (3 - 2 * u)
            out = [_faded(_moved(it, -self._lift * k), 1 - k / 0.6) for it, _ in self.gone]
            return out + [_faded(_moved(it, self._lift * (1 - k)), (k - 0.4) / 0.6) for it, _ in self.new]
        out = []
        if self.struck:
            # struck out first: a strike draws across each cancelled part, which shrinks and fades; then the rest
            # closes up (as equation steps play it)
            out += self._strikes(u)
            s = u = min(1.0, max(0.0, (u - STRUCK_CLOSE) / (1 - STRUCK_CLOSE)))
            if u == 0:
                return out + [it for _, _, p in self.pairs for it in p.at(0)] + [it for it, _ in self.gone]
        for it, scale in self.gone:   # beneath the rest, as they leave
            out.append(_faded(_scaled(it, 1 - u) if scale else it, 1 - u / 0.6))
        out += [it for _, _, p in self.pairs for it in p.at(s)]
        for it, scale in self.new:
            out.append(_faded(_scaled(it, u) if scale else it, (u - 0.4) / 0.6))
        return out

    def _strikes(self, u: float) -> list:
        """The cancelled parts at ``u``: each struck by a rising diagonal that draws on, then shrinking a little
        and fading with it."""
        def smooth(v):
            v = min(1.0, max(0.0, v))
            return v * v * (3 - 2 * v)
        # parts marked \cancel{…} in the source are shown struck at rest: their strikes are there from the start
        draw = 1.0 if (self.engine or {}).get("marked") else smooth(u / STRIKE)
        gone = smooth((u - STRIKE) / (STRUCK - STRIKE))
        if gone >= 1:
            return []
        out = []
        for _, items in self.struck:
            boxes = np.array([it.bbox() for it in items])
            x0, y0, x1, y1 = boxes[:, 0].min(), boxes[:, 1].min(), boxes[:, 2].max(), boxes[:, 3].max()
            c = np.array([(x0 + x1) / 2, (y0 + y1) / 2])
            k = 1 - 0.25 * gone
            M = [[k, 0, c[0] * (1 - k)], [0, k, c[1] * (1 - k)]]
            out += [_faded(it.transformed(M), 1 - gone) for it in items]
            if draw > 0:
                h = max(y1 - y0, 0.6 * (x1 - x0))
                pad = 0.18 * h
                p0 = np.array([x0 - 0.6 * pad, y1 + 0.4 * pad])
                p1 = np.array([x1 + 0.6 * pad, y0 - 0.4 * pad])
                q = p0 + (p1 - p0) * draw
                w = max(0.1 * h, 0.6) / 2
                d = q - p0
                n = np.array([-d[1], d[0]]) / max(float(np.hypot(*d)), 1e-9) * w
                pts = [p0 + n, q + n, q - n, p0 - n]
                path = "M " + " L ".join(f"{p[0]:.3f} {p[1]:.3f}" for p in pts) + " Z"
                ink = self.strike or items[0].look.get("fill") or "#000000"
                strike = Item(_parsed(path), {"fill": ink, "stroke": None, "width": 0.0, "dash": None, "cap": "butt",
                                              "opacity": 100}).transformed(M)
                out.append(_faded(strike, 1 - gone))
        return out

    def draw(self, s: float):
        emit(self.items(s))


# Cancelled parts (``cancel=``): the strike draws on until STRIKE of the way, the parts are gone by STRUCK, and the
# rest closes up from STRUCK_CLOSE (the engine's equation steps play cancels the same way)
STRIKE, STRUCK, STRUCK_CLOSE = 0.35, 0.65, 0.6

# A LaTeX morph whose glyphs carry over less than this (in order, by identity, as a share of the longer side) is
# between two different statements: it is shown as one replacing the other (see Morph(guard=True)).
CARRY_MIN = 0.5


def carried(a: "Drawing", b: "Drawing"):
    """Return how much of equation ``a`` carries over into ``b``, as a share of the longer one's glyphs.

    The measure is the longest run of the same glyphs in the same order. The result is None unless both are mostly
    LaTeX glyphs (at least 3 each)."""
    ga = [it for it in a.items if "glyph" in it.meta]
    gb = [it for it in b.items if "glyph" in it.meta]
    if len(ga) < 3 or len(gb) < 3 or len(ga) < 0.8 * len(a.items) or len(gb) < 0.8 * len(b.items):
        return None
    cls = _shape_classes(ga + gb)   # glyphs of the same outline are the same symbol
    return len(_lcs(cls[:len(ga)], cls[len(ga):])) / max(len(ga), len(gb))


def _moved(it: "Item", dy: float) -> "Item":
    """``it`` shifted down by ``dy`` points (up when negative)."""
    out = Item([(seg + np.array([0.0, dy]), closed) for seg, closed in it.subs], it.look, it.key, it.meta, it.src)
    return out


AUTO_ARC = 90.0  # degrees of arc="auto" for a shape travelling AUTO_REACH sizes of itself or more
AUTO_REACH = 3.0


def auto_arc(x: Item, y: Item) -> float:
    """Return the arc in degrees that ``arc="auto"`` gives a shape going from ``x`` to ``y``.

    The arc grows with the distance measured in sizes of the shape (for glyphs, their font size), so a nudge stays
    straight and a long way swings clear of the rest."""
    bx, by = x.bbox(), y.bbox()
    size = x.meta.get("size") or max(bx[2] - bx[0], bx[3] - bx[1], by[2] - by[0], by[3] - by[1], 1e-6)
    d = float(np.hypot(*(y.center() - x.center())))
    return AUTO_ARC * min(1.0, d / (AUTO_REACH * float(size)))


@contextmanager
def key(name):
    """Give the shapes drawn inside the block this key, so a morph pairs them with shapes of the same key.

    The partners are the shapes of the same key in the other drawing. Keys nest (``"a/b"``). Outside a capture it does nothing."""
    _KEYS.append(str(name))
    try:
        yield
    finally:
        _KEYS.pop()


_KEYS: list = []


_CACHE: dict = {}


def _same_graph(a, b) -> bool:
    """``a`` and ``b`` are one graph laid out two ways (they morph vertex by vertex)."""
    same = getattr(a, "same_graph", None)
    return callable(same) and bool(same(b))


def morph(a, b, t: float, arc=0.0, unmatched: str | None = None, match: dict | None = None, shapes: bool = False):
    """Draw the in-between of two drawings at the fraction ``t`` of the way from ``a`` to ``b``.

    ``a`` and ``b`` are drawing functions or :class:`Drawing` objects; $t = 0$ draws ``a`` and $t = 1$
    draws ``b`` (see :class:`Morph`). The correspondence is cached by the drawings' content, so calling this every frame is cheap.
    Two layouts of one graph (:class:`splinx.cs.Graph`) morph by their vertices: each edge stays on its two."""
    if _same_graph(a, b):
        g = a.between(b, t)
        g()
        return g
    A, B = capture(a), capture(b)
    if match:
        # the hints change how labels are typeset for matching: capture with them
        A, B = capture(a, [(p, f"match{k}") for k, p in enumerate(match)]), \
            capture(b, [(q, f"match{k}") for k, q in enumerate(match.values())])
    k = (A.digest(), B.digest(), json.dumps(arc, sort_keys=True), unmatched, shapes)
    m = _CACHE.get(k)
    if m is None:
        if len(_CACHE) > 256:
            _CACHE.clear()
        m = _CACHE[k] = Morph(A, B, arc, unmatched, match, shapes)
    m.draw(t)
    return m
