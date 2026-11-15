r"""A folding trajectory drawn as a protein cartoon that forms while it plays, with hydrogen bonds, contacts, burial and water as optional layers.

A :class:`~splinx.chem.World` places a folding from :func:`~splinx.chem.fold` as a :class:`FoldItem` with
``world.add(f)``. A reader uses this module to animate how a protein folds: secondary structure forming, the
hydrophobic collapse, contacts and hydrogen bonds snapping in, and the nucleus that settles first. It draws what
``folding`` computes with the cartoon of ``cartoon``; ``foldplots`` gives the matching 2D plots::

    f = chem.fold("1PGA")
    w = chem.World()
    it = w.add(f, color="ss")       # FoldItem: it.show(u) per frame, u from 0 to 1 over the trajectory
    it.show(0.4); w.draw(0, 0, 960, 540, eye)

Only $\mathrm{C}_\alpha$ positions are known per frame, so the cartoon is built from the $\mathrm{C}_\alpha$ trace
alone, as molecular viewers draw such traces. The ribbon's broad direction at a residue comes from the bonds to its
neighbours (their cross product: along the axis in a helix, in the sheet's plane across a strand), turned to agree
along the chain and from frame to frame and smoothed over time, so ribbons neither twist nor flip.

Secondary structure per frame comes from :attr:`Folding.ss` (the $\mathrm{C}_\alpha$ trace's, with hysteresis);
each residue's share of coil, helix and strand is smoothed over ``blend`` frames, and the cross-sections, colours
and arrowheads blend by those shares, so a helix or a strand forms gradually (ribbons widen, arrowheads grow)
instead of popping in. Positions are smoothed over ``smooth`` frames and played as a cubic through the frames.

``world.add(f, hbonds=True)`` adds the native backbone hydrogen bonds as dashes that snap in as they form
(:class:`HBondMarks`, ``item.hbonds``): along a helix as each turn closes ($i \to i + 4$), across a sheet as its
strands pair. Which bonds are made per frame comes from :meth:`Folding.hbonds` (the $\mathrm{C}_\alpha$ geometry: a
stand-in for the bond, which the model has no atoms for).

The hydrophobic collapse: ``color="hydropathy"`` tints residues by Kyte–Doolittle hydropathy (polar sky, hydrophobic
violet); ``glow=True`` makes the hydrophobic residues glow softly as they are buried (:class:`BurialGlow`, from
:meth:`Folding.burial`: neighbours within 10 Å); ``water=True`` adds a faint cloud of water particles that the chain
pushes out of its core as it collapses (:class:`WaterCloud`: an illustration, not explicit solvent: the model has
none).

``contacts=True`` draws the native contacts as thin lines between their $\mathrm{C}_\alpha$ that light up as each
forms and flash as it is made (:class:`ContactLines`), by the same pulse (:meth:`Folding.contact_flash`) as the
cells of :func:`~splinx.chem.contact_map` with ``flash=True``: a contact's line and its cell flash together."""
from __future__ import annotations

import numpy as np

from .cartoon import CARTOON_COLORS, ProteinItem, Ribbon, _clean, cartoon_colors
from .render import _rgb
from .proteins import MAIN_CHAIN
from .trajectories import _gauss

__all__ = ["BurialGlow", "ContactLines", "FoldItem", "LockInGlow", "MDAtoms", "nucleus_colors", "nucleus_reveal", "HBondMarks", "NativeGhost", "WaterCloud"]


def ca_guides(X) -> np.ndarray:
    r"""Unit guide vectors ($\ldots \times n \times 3$) for ribbons through $\mathrm{C}_\alpha$ traces ``X``
    ($\ldots \times n \times 3$): at each residue the cross product of the bonds to its neighbours (ends: their
    neighbour's), turned to agree along the chain and smoothed over neighbours."""
    X = np.asarray(X, float)
    a = X[..., 1:-1, :] - X[..., :-2, :]
    b = X[..., 2:, :] - X[..., 1:-1, :]
    g = np.cross(a, b)
    g = np.concatenate([g[..., :1, :], g, g[..., -1:, :]], axis=-2)
    g /= np.maximum(np.linalg.norm(g, axis=-1, keepdims=True), 1e-9)
    for k in range(1, g.shape[-2]):  # agree with the previous residue (a strand's zigzag flips it every residue)
        flip = (g[..., k, :] * g[..., k - 1, :]).sum(-1) < 0
        g[..., k, :] = np.where(flip[..., None], -g[..., k, :], g[..., k, :])
    s = g.copy()
    s[..., 1:-1, :] = 0.25 * g[..., :-2, :] + 0.5 * g[..., 1:-1, :] + 0.25 * g[..., 2:, :]
    return s / np.maximum(np.linalg.norm(s, axis=-1, keepdims=True), 1e-9)


def ss_weights(ss, blend: float = 3.0):
    r"""(weights ($F \times n \times 3$) of coil, helix, strand; arrowhead strengths ($F \times n$)) from per-frame
    secondary structure ``ss`` ($F \times n$) of H / G / E / C: elements too short to draw become coil, then everything
    is smoothed over ``blend`` frames (a Gaussian's $\sigma$)."""
    ss = np.asarray(ss)
    F, n = ss.shape
    W = np.zeros((F, n, 3))
    A = np.zeros((F, n))
    for k in range(F):
        s = _clean(np.array([("H" if c == "G" else c) for c in ss[k].tolist()]))
        h, e = s == "H", s == "E"
        W[k, :, 1], W[k, :, 2] = h, e
        W[k, :, 0] = ~(h | e)
        A[k] = e & np.r_[~e[1:], True]  # a strand's last residue
    if blend > 0 and F > 2:
        W = _gauss(W, blend, False)
        A = _gauss(A, blend, False)
    W = np.clip(W, 0, None)
    W /= np.maximum(W.sum(-1, keepdims=True), 1e-9)
    return W, np.clip(A, 0, 1)


class _Chain:
    r"""The folded segment of a protein as the cartoon needs it: $\mathrm{C}_\alpha$ positions (``ca``, changing per
    frame), one segment, and the residues' names and chains."""

    def __init__(self, f):
        p = f.protein
        a, b = f.params.get("seg", (0, len(f.native)))
        n = b - a
        self.ca = f.native.copy()
        self.coords = self.ca
        self.ss = np.asarray(f.native_ss)
        self.segments = [(0, n)]
        self.res_chain, self.res_num = p.res_chain[a:b], p.res_num[a:b]
        self.res_name, self.res_icode = p.res_name[a:b], p.res_icode[a:b]
        self._bb = {k: np.full(n, -1, int) for k in ("N", "C", "O")}
        self._bb["CA"] = np.arange(n)
        self.name = getattr(p, "name", "")

    def __len__(self):
        return len(self.ca)

    def hydropathy(self) -> np.ndarray:
        from .proteins import KYTE_DOOLITTLE
        return np.array([KYTE_DOOLITTLE.get(str(r).upper(), 0.0) for r in self.res_name.tolist()], float)


class FoldItem(ProteinItem):
    r"""A :class:`~splinx.chem.Folding` placed in a :class:`~splinx.chem.World`, drawn as a cartoon that forms as it plays.

    Made by ``world.add(f)`` (see the module). :meth:`show` sets it to $u \in [0, 1]$ (the first frame to the last;
    ``it.u``, ``it.frame`` the fractional frame).

    ``color`` "ss" (blended with the elements as they form), "rainbow", "chain", a colour or a function of the residue;
    ``smooth``: the Gaussian $\sigma$ over frames of the positions; ``blend``: frames over which elements form. ``at``,
    ``turn``, ``scale``, ``opacity`` as a :class:`~splinx.chem.ProteinItem`; ``upto`` grows it along the chain."""

    def __init__(self, f, at=(0.0, 0.0, 0.0), turn=None, scale=1.0, opacity=1.0, color="ss", helix="ribbon",
                 detail="auto", smooth: float = 1.0, blend: float = 3.0):
        self.folding = f
        self.chain = _Chain(f)
        super().__init__(self.chain, at, turn, scale, opacity, color, helix, detail)
        self.pivot = f.native.mean(0)
        self.color = color
        X = np.ascontiguousarray(_gauss(f.ca, float(smooth), False))
        self.frames = X
        own = getattr(f, "ribbon_guides", None)  # an all-atom trajectory: its carbonyls
        G = own(smooth) if own is not None else None
        if G is None:
            G = ca_guides(X)
            for k in range(1, len(G)):  # the same way round as the frame before
                if (G[k] * G[k - 1]).sum() < 0:
                    G[k] = -G[k]
            G = _gauss(G, max(float(smooth), 1.0), False)
        self.guides = G / np.maximum(np.linalg.norm(G, axis=-1, keepdims=True), 1e-9)
        self.md_atoms = None  # an all-atom trajectory's side chains and ligands (World.add(md, sticks=…))
        self.weights, self.arrows = ss_weights(f.ss, blend)
        self._ss_rgb = _rgb([CARTOON_COLORS[c] for c in ("C", "H", "E")])
        self._fixed = None if color == "ss" else cartoon_colors(self.chain, color)
        self.u = self.frame = -1.0
        self.show(0.0)

    def __len__(self):
        return len(self.frames)

    def sync(self):
        r"""Move the ghost (and any followers) with the cartoon; colour it by ``overlay`` (($n \times 3$) RGB, ($n$)
        amounts from 0 to 1: how far each residue has turned to its colour; None: off), then tint it by ``tint`` (a colour,
        ``tint_amount`` from 0 to 1: how far every residue's colour has turned to it, such as a flash)."""
        lk = getattr(self, "lockin", None)
        if lk is not None:
            self.tint_amount = lk.strength * lk.now()
        a = float(getattr(self, "tint_amount", 0.0))
        base = getattr(self, "_base_colors", None)
        ov = getattr(self, "overlay", None)
        if base is not None and ov is not None:  # per-residue colours over the cartoon's, by their amounts
            rgb, amt = ov
            base = base + (np.asarray(rgb, float) - base) * np.clip(np.asarray(amt, float), 0, 1).reshape(-1, 1)
        if base is not None:
            self.colors = base if a <= 1e-4 else base + (_rgb([getattr(self, "tint", "#ECE9FF")])[0] - base) * min(a, 1.0)
        super().sync()
        g = getattr(self, "ghost", None)
        if g is not None:
            g.at, g.turn, g.scale, g.pivot, g.vis = self.at, self.turn, self.scale, self.pivot, self.vis

    def show(self, u: float):
        """Set it to $u$ (0: the first frame, 1: the last; in between: a cubic through the frames)."""
        u = float(np.clip(u, 0.0, 1.0))
        F = len(self.frames)
        s = u * (F - 1)
        if s == self.frame:
            return
        self.u, self.frame = u, s
        i = min(int(np.floor(s)), max(F - 2, 0))
        t = s - i if F > 1 else 0.0
        X = self.frames
        i0, i1, i2, i3 = max(i - 1, 0), i, min(i + 1, F - 1), min(i + 2, F - 1)
        P0, P1, P2, P3 = X[i0], X[i1], X[i2], X[i3]
        self.chain.ca = self.chain.coords = 0.5 * (2 * P1 + (P2 - P0) * t + (2 * P0 - 5 * P1 + 4 * P2 - P3) * t * t
                                                   + (3 * (P1 - P2) + P3 - P0) * t ** 3)
        lerp = lambda A: A[i1] + (A[i2] - A[i1]) * t  # noqa: E731
        G = lerp(self.guides)
        self._state = (G / np.maximum(np.linalg.norm(G, axis=-1, keepdims=True), 1e-9), lerp(self.weights),
                       lerp(self.arrows))
        self._base_colors = self._state[1] @ self._ss_rgb if self._fixed is None else self._fixed
        self.colors = self._base_colors
        self._lod.clear()
        if self.md_atoms is not None:
            self.md_atoms.show(i0, i1, i2, i3, t)

    def _spline_at(self):
        """(i0, i1, i2, i3, t) of the cubic at the frame shown now."""
        F = len(self.frames)
        s = max(self.frame, 0.0)
        i = min(int(np.floor(s)), max(F - 2, 0))
        t = s - i if F > 1 else 0.0
        return max(i - 1, 0), i, min(i + 1, F - 1), min(i + 2, F - 1), t

    def ss_now(self) -> np.ndarray:
        """The secondary structure shown now, one letter per residue (the element with the largest share)."""
        return np.array(["C", "H", "E"])[np.argmax(self._state[1], axis=1)]

    def positions(self, atoms=None) -> np.ndarray:
        r"""The $\mathrm{C}_\alpha$ positions in the world now (Å), all or of the residues ``atoms``."""
        R, t, s = self.transform()
        P = self.chain.ca if atoms is None else self.chain.ca[np.asarray(atoms, int)]
        return P @ R.T * s + t

    def _build(self, S, K, n):
        G, W, A = self._state
        return Ribbon(self.chain, S, K, self.helix, n, self.colors, guides=G, weights=W, arrow=A)


class NativeGhost(ProteinItem):
    r"""The native structure of a folding drawn as a faint cartoon over it, moving with the folding's item.

    Made by ``world.add(f, ghost=0.18)`` (``item.ghost``). It is built from the native $\mathrm{C}_\alpha$ trace the
    same way, so it matches the folded cartoon exactly. Change ``opacity`` per frame, for instance to fade it out as the
    chain arrives."""

    def __init__(self, f, color="#9C9AE8", opacity=0.18, helix="ribbon", detail="auto"):
        super().__init__(_Chain(f), color=color, opacity=opacity, helix=helix, detail=detail)
        self.flat = True  # light only: no dark shade or rim over the cartoon behind it
        self.pivot = f.native.mean(0)
        W, A = ss_weights(np.asarray(f.native_ss)[None], 0.0)
        self._state = (ca_guides(f.native), W[0], A[0])

    def _build(self, S, K, n):  # faint: half the samples, eight around
        G, W, A = self._state
        return Ribbon(self.protein, max(S // 2, 2), min(K, 8), self.helix, n, self.colors, guides=G, weights=W,
                      arrow=A)


def _onset_pulse(on, tau: float, rise: float = 1.5) -> np.ndarray:
    r"""($F \times m$) a pulse after each frame where ``on`` ($F \times m$) turns True: up over ``rise`` frames, down over ``tau``."""
    on = np.asarray(on, bool)
    F = len(on)
    out = np.zeros(on.shape)
    start = np.zeros(on.shape, bool)
    start[1:] = on[1:] & ~on[:-1]
    k = np.arange(F, dtype=float)
    for f0, m in zip(*np.nonzero(start)):
        x = k - f0
        p = np.where(x < 0, np.exp(-0.5 * (x / max(rise, 1e-6)) ** 2), np.exp(-x / max(tau, 1e-6)))
        out[:, m] = np.maximum(out[:, m], p)
    return out


class HBondMarks:
    r"""The backbone hydrogen bonds of a :class:`FoldItem` as dashed lines that fade in as each forms and flash as they snap in.

    Made by ``world.add(f, hbonds=True)`` (``item.hbonds``) or ``HBondMarks(world, item)``. Helix bonds run between the
    $\mathrm{C}_\alpha$ of residues $i$ and $i + 3$ to $i + 5$, moved ``inset`` Å in towards the helix axis (where the
    bond lies, inside the coil); sheet and turn bonds run between the $\mathrm{C}_\alpha$ across, drawn between the
    ribbons' edges.

    Set ``opacity``, ``color``, ``flash_color``, ``width`` (Å), ``dash`` (on, off Å), ``kinds`` (a string of "HET":
    which bonds) between frames. ``bonds`` is the :class:`~splinx.chem.FoldHBonds`; ``strength`` ($F \times m$) how far
    each is faded in per frame (smoothed over ``blend`` frames), ``flash`` ($F \times m$) the snap's pulse (``tau``
    frames)."""

    def __init__(self, world, item, color: str = "#C9C6FF", flash_color: str = "#ECE9FF", width: float = 0.14,
                 dash=(0.42, 0.3), opacity: float = 0.9, inset: float = 0.9, blend: float = 2.0, tau: float = 7.0,
                 tol: float = 1.0, kinds: str = "HET"):
        self.item, self.bonds = item, item.folding.hbonds(tol)
        self.color, self.flash_color, self.width, self.dash = color, flash_color, float(width), dash
        self.opacity, self.inset, self.kinds = float(opacity), float(inset), kinds
        fm = self.bonds.formed.astype(float)
        self.strength = np.clip(_gauss(fm, float(blend), False), 0, 1) if blend > 0 and len(fm) > 2 else fm
        self.flash = _onset_pulse(self.bonds.formed, tau)
        from .marks import Marks
        self.marks = world.add_marks(follow=item)
        self.marks.update = self._update  # filled from the item's frame when the world draws

    def now(self):
        """(strength (m,), flash (m,)) at the item's frame now."""
        k = max(self.item.frame, 0.0)
        F = len(self.strength)
        i = min(int(np.floor(k)), max(F - 2, 0))
        t = k - i if F > 1 else 0.0
        j = min(i + 1, F - 1)
        lerp = lambda A: A[i] + (A[j] - A[i]) * t  # noqa: E731
        return lerp(self.strength), lerp(self.flash)

    def _update(self):
        m = self.marks
        m.clear()
        m.opacity = self.opacity
        if self.opacity <= 0.004 or not len(self.bonds):
            return
        s, fl = self.now()
        hb = self.bonds
        sel = (s > 0.01) & np.isin(hb.kind, list(self.kinds))
        if not sel.any():
            return
        CA = self.item.chain.ca
        n = len(CA)
        i, j, kind = hb.pairs[sel, 0], hb.pairs[sel, 1], hb.kind[sel]
        A, B = CA[i].copy(), CA[j].copy()
        W = self.item._state[1]  # coil, helix, strand shares now
        hel = kind == "H"
        if hel.any() and self.inset > 0:  # into the helix: towards the mean of each Cα's neighbours
            for P, r in ((A, i), (B, j)):
                lo, hi = np.maximum(r - 1, 0), np.minimum(r + 1, n - 1)
                d = 0.5 * (CA[lo] + CA[hi]) - CA[r]
                d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
                P[hel] += (self.inset * W[r[hel], 1])[:, None] * d[hel]
        oth = ~hel
        if oth.any():  # between the ribbons' edges: in from each end by its half width
            from .cartoon import _COIL, _STRAND
            V = B[oth] - A[oth]
            L = np.linalg.norm(V, axis=1, keepdims=True)
            u = V / np.maximum(L, 1e-9)
            ea = W[i[oth], 2] * _STRAND[0] + (1 - W[i[oth], 2]) * _COIL[0] + 0.15
            eb = W[j[oth], 2] * _STRAND[0] + (1 - W[j[oth], 2]) * _COIL[0] + 0.15
            room = L[:, 0] - ea - eb
            short = room < 0.6  # too close for that: a short dash at the middle
            ea = np.where(short, 0.5 * (L[:, 0] - 0.6), ea)
            eb = np.where(short, 0.5 * (L[:, 0] - 0.6), eb)
            A0 = A[oth]
            A[oth] = A0 + u * ea[:, None]
            B[oth] = B[oth] - u * eb[:, None]
        f = fl[sel]
        base, hot = _rgb([self.color, self.flash_color])
        cols = base + (hot - base) * np.clip(f, 0, 1)[:, None]
        m.lines(A, B, cols, self.width * (1 + 0.9 * f), np.clip(s[sel] * (0.8 + 0.2 * f), 0, 1), self.dash)


def _lerp_frame(A, k: float):
    r"""$A$ ($F \times \ldots$) at the fractional frame $k$ (linear between frames)."""
    F = len(A)
    k = float(np.clip(k, 0, F - 1))
    i = min(int(np.floor(k)), max(F - 2, 0))
    t = k - i if F > 1 else 0.0
    j = min(i + 1, F - 1)
    return A[i] + (A[j] - A[i]) * t


class BurialGlow:
    r"""Hydrophobic residues glowing softly as they are buried while a :class:`FoldItem` plays.

    Made by ``world.add(f, glow=True)`` (``item.glow``). Each residue's buriedness per frame (``buried``,
    $F \times n$, from 0 to 1) is its neighbour count (:meth:`Folding.burial`, ``radius`` Å) between the coil's typical
    count and a core residue's, smoothed over ``blend`` frames.

    Its glow is that times its hydrophobicity (``weight``, length $n$: Kyte–Doolittle from $+0.5$ up, full from
    $+2.5$; polar residues none). Set ``opacity``, ``color``, ``radius`` (Å) between frames."""

    def __init__(self, world, item, color: str = "#C9C6FF", radius: float = 0.85, opacity: float = 1.0,
                 burial: float = 10.0, blend: float = 3.0):
        f = item.folding
        self.item, self.color, self.radius, self.opacity = item, color, float(radius), float(opacity)
        c = f.burial(burial).astype(float)
        F = len(c)
        lo = float(np.percentile(c[:max(F // 20, 1)], 75))
        hi = float(np.percentile(c[-max(F // 20, 1):], 85))
        b = np.clip((c - lo) / max(hi - lo, 1.0), 0, 1)
        self.buried = np.clip(_gauss(b, float(blend), False), 0, 1) if blend > 0 and F > 2 else b
        self.weight = np.clip((item.chain.hydropathy() - 0.5) / 2.0, 0, 1)
        self.marks = world.add_marks(follow=item)
        self.marks.update = self._update

    def now(self) -> np.ndarray:
        """(n,) each residue's glow now (0–1)."""
        return _lerp_frame(self.buried, max(self.item.frame, 0.0)) * self.weight

    def _update(self):
        m = self.marks
        m.clear()
        m.opacity = self.opacity
        if self.opacity <= 0.004:
            return
        g = self.now()
        sel = g > 0.02
        if sel.any():
            m.dots(self.item.chain.ca[sel], self.radius * (0.7 + 0.3 * g[sel]), self.color, 0.55 * g[sel] ** 1.5,
                   halo=g[sel], bias=1.5)


class WaterCloud:
    r"""A faint cloud of water particles around a :class:`FoldItem` that its chain pushes out of the core as it collapses.

    Made by ``world.add(f, water=True)`` (``item.water``). It is an illustration, not solvent: ``n`` points start
    spread through a ball around the coil (none on the chain) and are pushed away from the $\mathrm{C}_\alpha$ within
    ``reach`` Å frame by frame (no pull back: the space the chain takes stays dry), kept within the ball, with a slow
    drift (``seed``). This is worked out once over the trajectory (``points``, $F \times n \times 3$, around each
    frame's centre).

    Points being pushed brighten a little. Drawn as small dots in a few depth slabs (``bins``): a few shapes a frame.
    Set ``opacity``, ``color``, ``size`` (Å) between frames."""

    def __init__(self, world, item, n: int = 260, color: str = "#1EAAF3", size: float = 0.32, opacity: float = 0.5,
                 reach: float = 6.5, seed: int = 7, bins: int = 6):
        X = item.frames
        F = len(X)
        C = X.mean(1)
        B = X - C[:, None]
        rng = np.random.default_rng(seed)
        R = 1.1 * float(np.percentile(np.linalg.norm(B[0], axis=1), 92)) + reach
        P = []
        while len(P) < n:  # spread through the ball, none on the chain
            q = rng.uniform(-R, R, (4 * n, 3))
            q = q[np.linalg.norm(q, axis=1) < R]
            d = np.linalg.norm(q[:, None] - B[0][None], axis=2).min(1)
            P.extend(q[d > 3.5].tolist())
        P = np.array(P[:n])
        out = np.empty((F, n, 3))
        speed = np.empty((F, n))
        drift = rng.normal(size=(n, 3))
        for k in range(F):
            d = P[:, None] - B[k][None]  # (n, beads, 3)
            r = np.sqrt((d * d).sum(-1))
            w = np.clip(1 - r / reach, 0, None) ** 2
            push = (d / np.maximum(r, 1e-6)[..., None] * w[..., None]).sum(1)
            pl = np.linalg.norm(push, axis=1, keepdims=True)
            step = push / np.maximum(pl, 1e-9) * np.minimum(pl * 1.2, 1.2)  # at most 1.2 Å a frame
            drift = 0.97 * drift + 0.25 * rng.normal(size=(n, 3))
            P = P + step + 0.02 * drift
            rr = np.linalg.norm(P, axis=1, keepdims=True)
            P = np.where(rr > R, P * (R / rr), P)  # kept within the ball
            out[k] = P
            speed[k] = np.linalg.norm(step, axis=1)
        self.points = _gauss(out, 1.5, False)
        self.speed = np.clip(_gauss(speed, 2.0, False) / 0.6, 0, 1)
        self.radius_ball = R
        self.centres = C
        self.item, self.color, self.size, self.opacity, self.bins = item, color, float(size), float(opacity), bins
        self.marks = world.add_marks(follow=item)
        self.marks.update = self._update

    def _update(self):
        m = self.marks
        m.clear()
        m.opacity = self.opacity
        if self.opacity <= 0.004:
            return
        k = max(self.item.frame, 0.0)
        P = _lerp_frame(self.points, k)
        v = _lerp_frame(self.speed, k)
        c = self.item.chain.ca.mean(0)
        edge = np.clip((self.radius_ball - np.linalg.norm(P, axis=1)) / 6.0, 0, 1)  # a soft edge to the cloud
        m.dots(P + c, self.size, self.color, edge * (0.35 + 0.65 * v), bins=self.bins)


class ContactLines:
    r"""The native contacts of a :class:`FoldItem` as thin lines that fade in as each forms and flash as it is made.

    Made by ``world.add(f, contacts=True)`` (``item.contacts``). The lines run between the contacts'
    $\mathrm{C}_\alpha$. Each fades in while the contact is formed (:meth:`Folding.contacts_held`, smoothed over
    ``blend`` frames) and flashes brighter and wider as it is made (:meth:`Folding.contact_flash` with ``tau``, the
    pulse by which :func:`~splinx.chem.contact_map` flashes its cells with ``flash=True``).

    Set ``opacity``, ``color``, ``flash_color``, ``width`` (Å) between frames; ``only``: indices of the contacts drawn
    (None: all)."""

    def __init__(self, world, item, color: str = "#1EAAF3", flash_color: str = "#ECE9FF", width: float = 0.09,
                 opacity: float = 0.7, blend: float = 2.0, tau: float = 8.0, only=None):
        f = item.folding
        self.item, self.color, self.flash_color, self.width = item, color, flash_color, float(width)
        self.opacity, self.only = float(opacity), only
        held = f.contacts_held().astype(float)
        self.strength = np.clip(_gauss(held, float(blend), False), 0, 1) if blend > 0 and len(held) > 2 else held
        self.flash = f.contact_flash(tau)
        self.pairs = f.contacts
        self.marks = world.add_marks(follow=item)
        self.marks.update = self._update

    def now(self):
        """(strength (k,), flash (k,)) at the item's frame now."""
        k = max(self.item.frame, 0.0)
        return _lerp_frame(self.strength, k), _lerp_frame(self.flash, k)

    def _update(self):
        m = self.marks
        m.clear()
        m.opacity = self.opacity
        if self.opacity <= 0.004 or not len(self.pairs):
            return
        s, fl = self.now()
        sel = (s > 0.01) | (fl > 0.02)
        if self.only is not None:
            keep = np.zeros(len(sel), bool)
            keep[np.asarray(self.only, int)] = True
            sel &= keep
        if not sel.any():
            return
        CA = self.item.chain.ca
        i, j = self.pairs[sel, 0], self.pairs[sel, 1]
        f = np.clip(fl[sel], 0, 1)
        base, hot = _rgb([self.color, self.flash_color])
        cols = base + (hot - base) * f[:, None]
        op = np.clip(np.maximum(s[sel], f) * (0.75 + 0.25 * f), 0, 1)
        m.lines(CA[i], CA[j], cols, self.width * (1 + 1.6 * f), op, split=5.0)


class LockInGlow:
    r"""A brief glow as a :class:`FoldItem` locks into its native fold.

    Made by ``world.add(f, lockin=True)`` (``item.lockin``). At frame ``frame`` (default the end of the transition,
    :func:`~splinx.chem.fold_transition`) the cartoon's colours flash towards ``color`` (``strength``) and a soft halo
    blooms over every $\mathrm{C}_\alpha$, up within ``rise`` frames and fading over ``tau``. ``pulse`` (length $F$) is
    the glow per frame; set ``opacity`` between frames."""

    def __init__(self, world, item, frame: float | None = None, color: str = "#ECE9FF", strength: float = 0.45,
                 tau: float = 14.0, rise: float = 2.5, opacity: float = 1.0, halo: str = "#C9C6FF"):
        f = item.folding
        if frame is None:
            from .foldtime import fold_transition
            frame = fold_transition(f).end
        self.item, self.frame, self.color, self.halo = item, float(frame), color, halo
        self.strength, self.opacity = float(strength), float(opacity)
        k = np.arange(len(f), dtype=float) - self.frame
        self.pulse = np.where(k < 0, np.exp(-0.5 * (k / max(rise, 1e-6)) ** 2), np.exp(-k / max(tau, 1e-6)))
        item.tint = color
        self.marks = world.add_marks(follow=item)
        self.marks.update = self._update

    def now(self) -> float:
        return float(_lerp_frame(self.pulse, max(self.item.frame, 0.0))) * self.opacity

    def _update(self):
        m = self.marks
        m.clear()
        p = self.now()
        if p > 0.01:
            m.dots(self.item.chain.ca, 0.7, self.halo, 0.0, halo=0.4 * p, bins=4, bias=2.0)


NUCLEUS = ("#8FD3FA", "#1EAAF3", "#6B67EE", "#2E2B86")  # early → late: bright sky, sky, violet, deep violet


def nucleus_colors(f, stops=NUCLEUS, **kw) -> np.ndarray:
    r"""Colour each residue by when it settled into its native place, the earliest bright and the latest deep.

    Returns ($n \times 3$) RGB from :meth:`Folding.settled` (``**kw`` its options): the earliest residue gets the first
    of ``stops`` (bright sky), the latest the last (deep violet), and those in between the others, by time
    (:func:`nucleus_range`: residues settling after the fold locked in, or never, count as the latest)."""
    from .render import _from_lab, _to_lab
    s = np.asarray(f.settled(**kw), float)
    lo, hi = nucleus_range(f, **kw)
    s = np.clip(s, lo, hi)
    u = (s - lo) / max(hi - lo, 1e-9) * (len(stops) - 1)
    i = np.minimum(u.astype(int), len(stops) - 2)
    t = (u - i)[:, None]
    lab = _to_lab(_rgb(list(stops)))
    return np.clip(_from_lab(lab[i] + (lab[i + 1] - lab[i]) * t), 0, 255)


def nucleus_range(f, **kw) -> tuple:
    """(first, last) frames of the settling times the nucleus colours span: the earliest residue's, and the fold's
    lock-in (:func:`~splinx.chem.fold_transition`) or the latest residue's if that comes first."""
    from .foldtime import fold_transition
    s = np.asarray(f.settled(**kw), float)
    lo = float(s.min())
    hi = min(float(s.max()), float(fold_transition(f).end))
    return lo, max(hi, lo + 1.0)


def nucleus_reveal(f, u: float, spread: float = 0.25, **kw) -> np.ndarray:
    """How far each residue has turned to its nucleus colour when residues reveal in the order they settled.

    Returns an array of length $n$ with values from 0 to 1 at $u$ (going from 0 to 1), each residue revealing over
    ``spread`` of the way (smoothly)."""
    s = np.asarray(f.settled(**kw), float)
    order = np.argsort(np.argsort(s, kind="stable"), kind="stable") / max(len(s) - 1, 1)  # 0 first … 1 last
    start = order * (1 - spread)
    x = np.clip((float(u) - start) / max(spread, 1e-9), 0, 1)
    return x * x * (3 - 2 * x)


class MDAtoms:
    r"""An all-atom trajectory's side chains and ligands, following its cartoon as World items.

    Made by ``world.add(md, sticks=…, ligands=…)`` (``item.md_atoms``). Every residue's side chain (from its
    $\mathrm{C}_\alpha$) and every ligand is a World item of its own (depth-sorted with the cartoon); their aligned
    coordinates are read once for the frames and played by the same smoothing and cubic as the cartoon, so each side
    chain stays on its $\mathrm{C}_\alpha$. ``items`` are the World items, ``atoms`` the topology's atom indices of
    each."""

    def __init__(self, world, item, sticks=None, ligands=False, atom_color="palette", smooth: float = 1.0,
                 width: float = 1.3):
        from .render import _Geom
        from .structures import PALETTE_ELEMENTS
        from .world import _SIDE, Item
        f = item.folding
        top = f.topology
        a, b = f.params["seg"]
        if atom_color == "palette":
            side_look, lig_look = {**PALETTE_ELEMENTS, "C": _SIDE["C"]}, PALETTE_ELEMENTS
        elif isinstance(atom_color, dict):
            side_look = lig_look = {**PALETTE_ELEMENTS, **atom_color}
        else:
            side_look = lig_look = {e: atom_color for e in ("C", "N", "O", "S", "P", "H", "Se", "F", "Cl", "Br")}
        groups = []  # (atom indices, look, style)
        if sticks is not None and sticks is not False:
            q = "sidechain" if sticks is True else sticks
            res = top.residues_of(q) if isinstance(q, str) else np.asarray(q, int).reshape(-1)
            for r in res.tolist():
                if not a <= r < b:
                    continue
                at_ = np.arange(top.res_atoms[r].start, top.res_atoms[r].stop)
                els = np.array([top.elements[i] for i in at_.tolist()])
                at_ = at_[~np.isin(top.names[at_], MAIN_CHAIN) & (els != "H")]
                if len(at_) >= 2:
                    groups.append((at_, side_look, "sticks", width))
        if ligands:
            from .proteins import ADDITIVES
            for lg in [lg for lg in top.ligands if lg.name not in ADDITIVES] if ligands is True else ligands:
                groups.append((np.asarray(lg.atoms, int), lig_look, "ball-and-stick", 1.0))
        self.atoms = [g[0] for g in groups]
        allidx = np.concatenate(self.atoms) if groups else np.zeros(0, int)
        X = f.atoms(None, allidx) if len(allidx) else np.zeros((len(f), 0, 3))
        self.frames = np.ascontiguousarray(_gauss(X, float(smooth), False)) if len(allidx) else X
        self._cut = np.r_[0, np.cumsum([len(g[0]) for g in groups])].astype(int)
        self.items = []
        for k, (idx, look, style, sc) in enumerate(groups):
            m = top.atoms_molecule(idx)
            m.coords = self.frames[0, self._cut[k]:self._cut[k + 1]].copy()
            it = Item(m, _Geom(m, None, style, sc, look, None))
            self.items.append(it)
            world.items.append(it)
        item.stick_items.extend(self.items)
        item.md_atoms = self

    def show(self, i0, i1, i2, i3, t):
        if not self.items:
            return
        X = self.frames
        P0, P1, P2, P3 = X[i0], X[i1], X[i2], X[i3]
        P = 0.5 * (2 * P1 + (P2 - P0) * t + (2 * P0 - 5 * P1 + 4 * P2 - P3) * t * t
                   + (3 * (P1 - P2) + P3 - P0) * t ** 3)
        for k, it in enumerate(self.items):
            it.coords = it.G.P3 = it.G.P2 = P[self._cut[k]:self._cut[k + 1]]
