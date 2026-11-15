"""Lines and dots placed in a 3D world and depth-sorted together with its molecules and cartoons.

A :class:`Marks` layer adds the small things a structure picture needs beside its atoms: dashed hydrogen bonds,
contact lines, glowing atoms and particles. It lives in a :class:`~splinx.chem.World` (``world.add_marks``), can
follow one of the world's items so that the marks move with it, and is filled anew each frame::

    m = world.add_marks(follow=item)          # coordinates in the item's own frame (it moves them), or None: world
    m.clear()
    m.lines(A, B, color="#C9C6FF", width=0.15, dash=(0.45, 0.35), opacity=0.8)   # (k, 3) ends, Å
    m.dots(P, radius=0.6, color="#1EAAF3", halo=1.0)                              # (k, 3) centres, Å
    world.draw(…)

Widths and radii are in Å, so they shrink with distance in a perspective eye; everything fades with the world's fog
and its ``follow`` item's opacity. A line is drawn as thin quads (its dashes, or pieces about ``split`` Å long), each
dot as a disc and its halo as two wider faint discs; they sort with the cartoon by depth, and marks next to each
other in that order share one compound shape per colour and opacity, so a frame adds a few shapes, not one per mark.
"""
from __future__ import annotations

import numpy as np

from .render import _hex, _rgb

__all__ = ["Marks"]

# a halo: (radius factor, opacity factor) of the faint discs around a dot
_HALO = ((1.6, 0.26), (2.4, 0.1))


def _colors(c, k) -> np.ndarray:
    """RGB (k, 3) of a colour or one colour per mark (hex strings or RGB rows)."""
    if isinstance(c, str):
        return np.repeat(_rgb([c]), k, 0)
    a = np.asarray(c)
    if a.dtype.kind in "US":
        return _rgb(list(a.reshape(-1)))
    a = np.asarray(c, float)
    return np.broadcast_to(a.reshape(-1, 3), (k, 3)).copy() if a.size == 3 else a.reshape(k, 3)


def _per(v, k) -> np.ndarray:
    a = np.asarray(v, float).reshape(-1)
    return np.full(k, a[0]) if a.size == 1 else a.reshape(k).copy()


class Marks:
    """A layer of lines and dots in a World, refilled each frame and drawn in depth order with the world's items.

    Fill it with :meth:`lines` and :meth:`dots` each frame (:meth:`clear` first). ``follow`` is an item (a
    molecule's, a protein's or a folding's) whose own coordinates the marks are given in (moved, turned and faded
    with it); ``opacity`` is the layer's."""

    def __init__(self, follow=None, opacity: float = 1.0):
        self.follow, self.opacity = follow, float(opacity)
        self.clear()

    def clear(self):
        """Remove every mark."""
        self._lines: list = []
        self._dots: list = []

    def lines(self, A, B, color="#C9C6FF", width=0.15, opacity=1.0, dash=None, split: float = 3.0):
        """Lines from A to B ($(k, 3)$ arrays in Å each): ``width`` (Å, one or one per line), ``color`` (one or per line),
        ``opacity`` (one or per line, 0–1), ``dash`` (on, off) Å (stretched a little so a line begins and ends on a
        dash) or None: solid, in pieces of ``split`` Å for the depth order."""
        A, B = np.asarray(A, float).reshape(-1, 3), np.asarray(B, float).reshape(-1, 3)
        k = len(A)
        if k:
            self._lines.append((A, B, _colors(color, k), _per(width, k), _per(opacity, k), dash, float(split)))

    def dots(self, P, radius=0.5, color="#ECE9FF", opacity=1.0, halo=0.0, bins: int | None = None,
             bias: float = 0.0):
        """Discs at P (a $(k, 3)$ array in Å) of ``radius`` Å, ``color``, ``opacity`` (one or per dot); ``halo`` (0–1, one or
        per dot): a soft glow around each, two wider faint discs of this strength (apart from ``opacity``: a glow
        with a faint core is ``opacity=0.2, halo=1``). ``bins``: sort the dots in that many slabs of depth (one
        entry each, for many small dots: particles) instead of each by its own; ``bias``: Å towards the eye they
        sort as (a glow drawn over the ribbon it sits on)."""
        P = np.asarray(P, float).reshape(-1, 3)
        k = len(P)
        if k:
            self._dots.append((P, _colors(color, k), _per(radius, k), _per(opacity, k), _per(halo, k), bins,
                               float(bias)))

    # -------------------------------------------------------- drawing
    def update(self):
        """Called before each draw: a layer that follows something fills itself here (subclasses)."""

    def _transform(self):
        f = self.follow
        if f is None:
            return None, 1.0
        R, t, s = f.transform()
        return (R, t, s), float(f.opacity) * float(getattr(f, "vis", 1.0))

    def pieces(self, world, proj, eye, box) -> list:
        """The entries (depth, 5, {"shapes", "box"}) of the marks this frame."""
        self.update()
        tr, fop = self._transform()
        op0 = self.opacity * fop
        if op0 <= 0.004 or not (self._lines or self._dots):
            return []
        move = (lambda P: P) if tr is None else (lambda P: P @ tr[0].T * tr[2] + tr[1])  # noqa: E731
        sc = 1.0 if tr is None else tr[2]
        out: list = []
        for A, B, rgb, wd, op, dash, split in self._lines:
            self._line_pieces(world, proj, box, move(A), move(B), rgb, wd * sc, op * op0, dash, split, sc, out)
        for P, rgb, rad, op, halo, bins, bias in self._dots:
            self._dot_pieces(world, proj, box, move(P), rgb, rad * sc, op * op0, halo * op0, bins, bias * sc, out)
        return out

    @staticmethod
    def _line_pieces(world, proj, box, A, B, rgb, wd, op, dash, split, sc, out):
        keep = op > 0.004
        if not keep.any():
            return
        A, B, rgb, wd, op = A[keep], B[keep], rgb[keep], wd[keep], op[keep]
        V = B - A
        L = np.linalg.norm(V, axis=1)
        if dash is not None:  # dashes: whole ones from end to end, the pattern stretched to fit
            on, off = float(dash[0]) * sc, float(dash[1]) * sc
            nd = np.maximum(np.rint((L + off) / (on + off)), 1).astype(int)
            on_ = L / (nd + (nd - 1) * off / on)
            step = on_ * (1 + off / on)
            line = np.repeat(np.arange(len(A)), nd)
            j = np.arange(int(nd.sum())) - np.repeat(np.r_[0, np.cumsum(nd)[:-1]], nd)
            t0 = j * step[line]
            t1 = t0 + on_[line]
            grp = np.floor(t0 / max(split * sc, 1e-6)).astype(int)
        else:
            npc = np.maximum(np.ceil(L / max(split * sc, 1e-6)), 1).astype(int)
            line = np.repeat(np.arange(len(A)), npc)
            j = np.arange(int(npc.sum())) - np.repeat(np.r_[0, np.cumsum(npc)[:-1]], npc)
            seg = (L / npc)[line]
            t0, t1 = j * seg, (j + 1) * seg
            grp = j
        u = V[line] / np.maximum(L[line], 1e-9)[:, None]
        P0 = A[line] + u * t0[:, None]
        P1 = A[line] + u * t1[:, None]
        x0, y0, w0, k0, e0 = proj(P0)
        x1, y1, w1, k1, e1 = proj(P1)
        dx, dy = x1 - x0, y1 - y0
        ln = np.maximum(np.hypot(dx, dy), 1e-9)
        nx, ny = -dy / ln, dx / ln
        h0 = np.maximum(0.5 * wd[line] * k0, 0.3)
        h1 = np.maximum(0.5 * wd[line] * k1, 0.3)
        Q = np.stack([x0 + nx * h0, y0 + ny * h0, x1 + nx * h1, y1 + ny * h1,
                      x1 - nx * h1, y1 - ny * h1, x0 - nx * h0, y0 - ny * h0], 1)
        dep = 0.5 * (w0 + w1)
        a = op[line] * np.minimum(world._near(e0), world._near(e1))
        vis = (a > 0.004) & (e0 > 0.2 * world.near) & (e1 > 0.2 * world.near)
        bx0, by0, bx1, by1 = box
        vis &= (np.maximum(x0, x1) > bx0) & (np.minimum(x0, x1) < bx1) & (np.maximum(y0, y1) > by0) & \
            (np.minimum(y0, y1) < by1)
        if not vis.any():
            return
        from .world import _fogged, _quad_d
        cols = _hex(_fogged(rgb[line[vis]], world._fog(dep[vis]), world.bg))
        ds = _quad_d(Q[vis])
        key = line[vis] * 100000 + grp[vis]
        order = np.argsort(key, kind="stable")
        kv, dv, av, Qv = key[order], dep[vis][order], a[vis][order], Q[vis][order]
        starts = np.r_[0, np.flatnonzero(np.diff(kv)) + 1, len(kv)]
        for s, e in zip(starts[:-1].tolist(), starts[1:].tolist()):
            idx = order[s:e]
            q = Qv[s:e]
            bb = (float(q[:, 0::2].min()), float(q[:, 1::2].min()), float(q[:, 0::2].max()), float(q[:, 1::2].max()))
            out.append((float(dv[s:e].mean()), 5, {"shapes": [([ds[i] for i in idx.tolist()], cols[idx[0]],
                                                                round(float(av[s:e].max()), 2), bb)], "box": bb}))

    @staticmethod
    def _dot_pieces(world, proj, box, P, rgb, rad, op, halo, bins, bias, out):
        keep = (op > 0.004) | (halo > 0.004)
        if not keep.any():
            return
        P, rgb, rad, op, halo = P[keep], rgb[keep], rad[keep], op[keep], halo[keep]
        x, y, w, k, e = proj(P)
        r = np.maximum(rad * k, 0.4)
        near = world._near(e)
        a, g = op * near, halo * near
        ext = r * np.where(g > 0.004, _HALO[-1][0], 1.0)
        bx0, by0, bx1, by1 = box
        vis = ((a > 0.004) | (g > 0.004)) & (e > 0.2 * world.near) & (x + ext > bx0) & (x - ext < bx1) & \
            (y + ext > by0) & (y - ext < by1)
        if not vis.any():
            return
        from .world import _disc_d, _fogged
        idx = np.flatnonzero(vis)
        x, y, w, r, a, g, ext = x[idx], y[idx], w[idx], r[idx], a[idx], g[idx], ext[idx]
        cols = _hex(_fogged(rgb[idx], world._fog(w), world.bg))
        core = _disc_d(x, y, r)
        glow = {f: _disc_d(x, y, r * f) for f, _ in _HALO} if (g > 0.004).any() else {}
        if bins:  # slabs of depth: one entry per slab, the dots in it grouped by colour and opacity
            lo, hi = float(w.min()), float(w.max())
            slab = np.minimum(((w - lo) / max(hi - lo, 1e-9) * int(bins)).astype(int), int(bins) - 1)
            groups = {}
            for m in range(len(idx)):
                groups.setdefault(int(slab[m]), []).append(m)
            mean = np.bincount(slab, w, int(bins)) / np.maximum(np.bincount(slab, None, int(bins)), 1)
            cols = _hex(_fogged(rgb[idx], world._fog(mean[slab]), world.bg))  # one fog per slab: fewer colours
        else:
            groups = {m: [m] for m in range(len(idx))}
        q = 20.0 if bins else 100.0  # opacities to 0.05 in slabs (fewer shapes), else to 0.01
        for ms in groups.values():
            by: dict = {}
            for m in ms:
                if g[m] > 0.004:
                    for f, gg in _HALO:
                        by.setdefault((cols[m], round(float(g[m] * gg) * q) / q), []).append(glow[f][m])
            for m in ms:
                if a[m] > 0.004:
                    by.setdefault((cols[m], round(float(a[m]) * q) / q), []).append(core[m])
            ms_ = np.array(ms)
            bb = (float((x[ms_] - ext[ms_]).min()), float((y[ms_] - ext[ms_]).min()), float((x[ms_] + ext[ms_]).max()),
                  float((y[ms_] + ext[ms_]).max()))
            out.append((float(w[ms_].mean()) + bias, 5, {"shapes": [(d, c, o, bb) for (c, o), d in by.items() if o > 0],
                                                         "box": bb}))


def merge_runs(ordered: list) -> list:
    """Neighbouring mark entries (kind 5) in the draw order joined into one: one compound shape per colour and
    opacity for the run."""
    out: list = []
    run: list = []

    def flush():
        if not run:
            return
        if len(run) == 1:
            out.append(run[0])
        else:
            by: dict = {}
            b = np.array([r[2]["box"] for r in run])
            bb = (float(b[:, 0].min()), float(b[:, 1].min()), float(b[:, 2].max()), float(b[:, 3].max()))
            for _, _, pay in run:
                for parts, col, o, _ in pay["shapes"]:
                    by.setdefault((col, o), []).extend(parts)
            out.append((run[-1][0], 5, {"shapes": [(parts, c, o, bb) for (c, o), parts in by.items()], "box": bb}))
        run.clear()

    for ent in ordered:
        if ent[1] == 5:
            run.append(ent)
        else:
            flush()
            out.append(ent)
    flush()
    return out
