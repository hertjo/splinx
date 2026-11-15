"""Many molecules in one 3D space, seen through a moving eye.

A :class:`World` is the stage for scenes with more than one molecule: a crowd of molecules at different depths,
faded into the background with distance (fog), a star field of tiny atoms and a floor grid, all drawn back to front
together, the eye orthographic or in perspective (a fly-through). Reactions in 3D, trajectories, surfaces, protein
cartoons, folding runs, marks and labels from the rest of the pack can all be placed in it and depth-sorted with
each other::

    w = chem.World()
    hero = w.add(chem.molecule("caffeine"))                       # at the origin
    for p in points:
        w.add(chem.molecule("water"), at=p, turn=chem.turn((0, 0, 1), 40))
    w.stars(400, radius=120)
    w.floor(z=-12, extent=80)
    eye = chem.Eye(target=(0, 0, 0), az=-60, el=25, scale=30, distance=40)
    w.draw(0, 0, 960, 540, eye)

``chem.eye_path([(0, eye0), (0.5, eye1), (1, eye2)], u)`` passes smoothly through key eyes (a fly-through), from
an orthographic eye (``distance=None``) into perspective and back. Molecules far away or small on screen are drawn
with fewer, grouped shapes (level of detail), so a crowd of a hundred molecules stays cheap to draw.
``World.from_unfold(U)`` continues exactly the last picture of an unfolding (``rxn.unfold()``, ``U.figure()``):
its molecules become the world's first items and the eye it returns sees them exactly as the unfolding left them.
"""
from __future__ import annotations

from dataclasses import dataclass

import numpy as np

from .. import check as _check
from .. import draw as _d
from .render import _BANDS, _LAYERS, _LIGHT2D, _Geom, _hex, _rgb, _shade
from .proteins import MAIN_CHAIN
from .structures import Molecule

__all__ = ["Eye", "World", "eye_path", "turn"]  # add_reaction → ReactionItem, add_trajectory / add_surface → …Item

_RB = 0.11  # ball-and-stick's stick radius (Å)
_ALL6, _EVEN3, _ONE = range(6), (0, 2, 4), (0,)  # the atom layers drawn: big, middling, small on screen
_LIGAND = {"C": "#ECE9FF", "P": "#9A93F5"}  # a protein's ligands: light carbons, standing out from the cartoon
_SIDE = {"C": "#9C9AE8", "P": "#9A93F5"}  # its side chains as sticks


# ---------------------------------------------------------------- the eye
@dataclass(frozen=True)
class Eye:
    """The viewpoint a :class:`World` is seen from, orthographic or in perspective.

    It looks at ``target`` (Å) from azimuth ``az`` and elevation ``el``
    (degrees, as :class:`~splinx.Camera`), ``scale`` pt per Å at the target, from ``distance`` Å away (None:
    orthographic, everything at the target's scale), the picture moved by ``shift`` (pt)."""

    target: tuple = (0.0, 0.0, 0.0)
    az: float = -90.0
    el: float = 30.0
    scale: float = 20.0
    distance: float | None = None
    shift: tuple = (0.0, 0.0)

    def _vec(self):
        p = 0.0 if self.distance is None else 1.0 / float(self.distance)
        return np.array([*map(float, self.target), self.az, self.el, np.log(self.scale), p, *map(float, self.shift)])

    @staticmethod
    def _from(v) -> "Eye":
        p = float(v[6])
        return Eye(tuple(float(x) for x in v[:3]), float(v[3]), float(v[4]), float(np.exp(v[5])),
                   None if p <= 1e-9 else 1.0 / p, (float(v[7]), float(v[8])))

    @property
    def axes(self) -> "_Axes":
        """(R, U, D): unit vectors right, up and towards the eye, as a property: ``R, U, D = eye.axes``
        (``eye.axes()`` gives the same)."""
        a, e = np.radians(self.az), np.radians(self.el)
        D = np.array([np.cos(e) * np.cos(a), np.cos(e) * np.sin(a), np.sin(e)])
        R = np.cross([0.0, 0.0, 1.0], D)
        if np.linalg.norm(R) < 1e-9:
            R = np.array([-np.sin(a), np.cos(a), 0.0])
        R /= np.linalg.norm(R)
        return _Axes((R, np.cross(D, R), D))

    def position(self) -> np.ndarray | None:
        """Where the eye is (Å), None when orthographic."""
        if self.distance is None:
            return None
        return np.asarray(self.target, float) + self.axes[2] * self.distance

    def _projector(self, x, y, W, H):
        """proj(P) returning (x, y, w, k, e) pt for the panel (x, y, W, H): w Å towards the eye from the target's plane,
        k pt per Å there, e Å in front of the eye (inf when orthographic)."""
        R, U, D = self.axes
        T = np.asarray(self.target, float)
        p = 0.0 if self.distance is None else 1.0 / float(self.distance)
        cx, cy = x + W / 2 + self.shift[0], y + H / 2 + self.shift[1]
        k = float(self.scale)

        def proj(P):
            Q = np.asarray(P, float) - T
            u, v, w = Q @ R, Q @ U, Q @ D
            if p > 0:
                e = 1.0 / p - w  # distance in front of the eye
                f = 1.0 / np.maximum(1.0 - w * p, 1e-6)
            else:
                e = np.full_like(w, np.inf)
                f = np.ones_like(w)
            return cx + k * f * u, cy - k * f * v, w, k * f, e

        return proj

    def project(self, xyz, x: float = 0.0, y: float = 0.0, W: float = 0.0, H: float = 0.0):
        r"""Where points (Å) land in the panel (x, y, W, H) that :meth:`World.draw` draws into: (x, y, depth) pt,
        depth the Å behind the target's plane (negative: in front of it; a perspective eye sees only $\mathit{depth} >
        -\mathit{distance}$). One point (3,) gives three floats, many (n, 3) three arrays. A moved item's atoms
        where they are: ``item.positions()``."""
        P = np.asarray(xyz, float)
        px, py, w, _, _ = self._projector(x, y, W, H)(P.reshape(-1, 3))
        if P.ndim == 1:
            return float(px[0]), float(py[0]), float(-w[0])
        return px, py, -w


class _Axes(tuple):
    """(R, U, D) that can also be called, as ``eye.axes()`` was."""

    def __call__(self):
        return self


def eye_path(keys, u: float, monotone: bool = False) -> Eye:
    r"""Return the eye at $u$ on a smooth path through key eyes, for camera fly-throughs.

    The keys are ``[(u0, Eye), (u1, Eye), …]``; the path passes through every key with continuous velocity, easing in at the first and out at the last. Two equal keys in a row hold the eye exactly
    (and any value equal on both sides of a key holds on its own); ``monotone``: no value overshoots a key either.
    The perspective blends through $1/d$, with $d$ the eye's distance, so an orthographic eye (``distance=None``) turns smoothly into a
    perspective one."""
    keys = sorted(keys, key=lambda k: k[0])
    if len(keys) == 1 or u <= keys[0][0]:
        return keys[0][1]  # exactly the key: an eye continuing a picture starts on it
    if u >= keys[-1][0]:
        return keys[-1][1]
    from ..three.scene import key_spline
    ts = np.array([k[0] for k in keys], float)
    P = np.array([k[1]._vec() for k in keys])
    i = int(np.searchsorted(ts, u, side="right") - 1)
    if u == ts[i] or np.array_equal(P[i], P[i + 1]):
        return keys[i][1]  # on a key, or in a hold: exactly the key
    return Eye._from(key_spline(ts, P, u, monotone))


def turn(axis=(0.0, 0.0, 1.0), degrees: float = 0.0) -> np.ndarray:
    r"""Return the $3 \times 3$ rotation by ``degrees`` about ``axis`` (right-handed)."""
    a = np.asarray(axis, float)
    a = a / max(float(np.linalg.norm(a)), 1e-12)
    t = np.radians(degrees)
    K = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + np.sin(t) * K + (1 - np.cos(t)) * K @ K


# ---------------------------------------------------------------- what the world holds
class Item:
    r"""A molecule placed in a :class:`World`. Change its attributes between frames to move it: ``at`` (Å),
    ``turn`` ($3 \times 3$ rotation about ``pivot``, its own coordinates), ``scale``, ``opacity`` (0–1) and ``detail``
    ("auto": fewer shapes when small on screen, "full": always every shade)."""

    def __init__(self, mol: Molecule, geom, at=(0.0, 0.0, 0.0), turn=None, scale=1.0, opacity=1.0, detail="auto"):
        self.molecule, self.G = mol, geom
        self.coords = np.asarray(self.G.P3, float)
        self.pivot = self.coords.mean(0) if len(self.coords) else np.zeros(3)
        self.at = np.asarray(at, float)
        self.turn = np.eye(3) if turn is None else np.asarray(turn, float)
        self.scale, self.opacity, self.detail = float(scale), float(opacity), detail
        self.vis = 1.0  # how much of it is there (a reaction between its cycles: 0); drawn at opacity × vis

    def positions(self) -> np.ndarray:
        """The atoms where they are in the world now (Å)."""
        return (self.coords - self.pivot) @ self.turn.T * self.scale + self.pivot * self.scale + self.at

    def center(self) -> np.ndarray:
        return self.pivot * self.scale + self.at


class _Sticks:
    """What World draws of a reaction at one moment: atoms (positions, radii, colours) and half-bond sticks."""

    def __init__(self, r):
        self.P3 = r.positions(0.0)
        self.base = r.colors
        self.ra1 = r.atom_radii(0.0)
        self.a, self.b, self.r1, self.off = r.sticks(0.0)


class ReactionItem(Item):
    r"""A :func:`~splinx.chem.reaction3d` happening in a :class:`World`, over and over: cycle k starts at
    $\mathit{phase} + k \cdot \mathit{every}$ s and runs its $u$ from 0 to 1 in ``period`` s (``repeat`` cycles, None: forever), fading in
    and out over the first and last ``fade`` of it; between cycles and before ``phase`` it is not there
    (``hold=True``: after the last cycle the product stays). ``at``: where (Å), or several places, one per cycle in
    turn; ``turn`` / ``scale`` / ``opacity`` as :class:`Item`; ``spin`` (axis, °/s) tumbles it, ``drift`` (Å/s)
    moves it during each cycle. ``world.time(t)`` (or ``world.draw(…, t=t)``) sets every reaction to time $t$;
    ``item.u`` and ``item.cycle`` say where it is."""

    def __init__(self, r, at=(0.0, 0.0, 0.0), turn=None, scale=1.0, opacity=1.0, detail="auto", phase=0.0,
                 period=6.0, every=None, repeat=None, fade=0.08, hold=False, spin=None, drift=(0.0, 0.0, 0.0)):
        G = _Sticks(r)
        places = np.asarray(at, float).reshape(-1, 3)
        super().__init__(r.molecule, G, places[0], turn, scale, opacity, detail)
        self.reaction, self.places = r, places
        self.pivot = np.asarray(r.P1, float).mean(0)
        self.base_turn = self.turn.copy()
        self.phase, self.period = float(phase), float(period)
        self.every = self.period if every is None else max(float(every), self.period)
        self.repeat, self.fade, self.hold = repeat, float(fade), bool(hold)
        self.spin, self.drift = spin, np.asarray(drift, float)
        self.u, self.cycle, self.vis = 0.0, -1, 0.0

    def time(self, t: float):
        """Set the reaction to time $t$ (s)."""
        t = float(t)
        k = int(np.floor((t - self.phase) / self.every)) if t >= self.phase else -1
        last = None if self.repeat is None else int(self.repeat) - 1
        local = t - self.phase - k * self.every
        if k < 0:
            self.vis, self.u = 0.0, 0.0
        elif last is not None and (k > last or (k == last and local > self.period)):
            k = last
            self.vis, self.u = (1.0, 1.0) if self.hold else (0.0, 1.0)
            local = self.period
        elif local > self.period:
            self.vis, self.u = 0.0, 1.0
        else:
            self.u = local / self.period
            f = max(self.fade, 1e-6)
            fin = 1.0 if (k == last and self.hold) else _smooth01((1.0 - self.u) / f)
            self.vis = _smooth01(self.u / f) * fin
        self.cycle = k
        if self.vis <= 0.0:
            return
        r, G = self.reaction, self.G
        self.coords = G.P3 = r.positions(self.u)
        G.ra1 = r.atom_radii(self.u)
        G.a, G.b, G.r1, G.off = r.sticks(self.u)
        self.at = self.places[max(k, 0) % len(self.places)] + self.drift * local
        self.turn = self.base_turn
        if self.spin is not None:
            axis, rate = self.spin
            self.turn = turn(axis, rate * t) @ self.base_turn


class TrajectoryItem(Item):
    """A :func:`~splinx.chem.trajectory` playing in a :class:`World`: ``item.show(u)`` sets it to $u$, or with a
    ``period`` (s) ``world.time(t)`` plays it from ``phase`` s on, once per period (``bounce=True``: forwards then
    backwards, for a trajectory that doesn't loop; ``repeat`` periods, then it holds its last picture; before
    ``phase`` it holds its first). The framing centre stays put: the item doesn't jitter as its atoms move.
    ``at`` / ``turn`` / ``scale`` / ``opacity`` as :class:`Item`; ``spin`` (axis, °/s) turns it with time."""

    def __init__(self, traj, geom, at=(0.0, 0.0, 0.0), turn=None, scale=1.0, opacity=1.0, detail="auto",
                 period=None, phase=0.0, repeat=None, bounce=False, spin=None):
        super().__init__(traj.molecule, geom, at, turn, scale, opacity, detail)
        self.trajectory = traj
        self.pivot = np.asarray(traj.center, float)
        self.base_turn = self.turn.copy()
        self.period = None if period is None else float(period)
        self.phase, self.repeat, self.bounce, self.spin = float(phase), repeat, bool(bounce), spin
        self.u = 0.0
        self.show(0.0)

    def show(self, u: float):
        """Its atoms at $u$ (0: the first frame, 1: the last)."""
        self.u = float(u)
        self.coords = self.G.P3 = self.G.P2 = self.trajectory.positions(self.u)

    def time(self, t: float):
        """Set it to time $t$ (s) (only with a ``period``; a ``spin`` turns it either way)."""
        t = float(t)
        if self.spin is not None:
            axis, rate = self.spin
            self.turn = turn(axis, rate * t) @ self.base_turn
        if self.period is None:
            return
        c = (t - self.phase) / self.period
        if c <= 0:
            u = 0.0
        elif self.repeat is not None and c >= float(self.repeat):
            u = (0.0 if self.bounce else 1.0) if float(self.repeat).is_integer() else c % 1.0
        elif self.bounce:
            v = c % 2.0
            u = v if v <= 1.0 else 2.0 - v
        else:
            u = c % 1.0
        self.show(u)


class SurfaceItem:
    """A :class:`~splinx.chem.Surface` in a :class:`World` (``world.add_surface``): drawn translucent and shaded,
    each closed part a few compound shapes (its silhouette, nested highlight bands and a rim), depth-sorted with the
    atoms and bonds. ``follow``: an :class:`Item` whose place, turn and scale it takes (the surface in that
    molecule's own coordinates), else its own ``at`` / ``turn`` (about ``pivot``) / ``scale``. ``opacity`` (a factor on the
    followed item's), ``colors`` {sign: "#…"} ($+1$ / $-1$ lobes, 0 a molecular surface), ``bands``: highlight bands,
    ``alpha``: the body's opacity, ``rim``: a lighter band along the outline, ``detail`` "auto" (fewer triangles
    when small on screen) or "full"."""

    def __init__(self, surface, follow: Item | None = None, at=(0.0, 0.0, 0.0), turn=None, scale=1.0,
                 opacity=1.0, colors=None, bands: int = 3, alpha: float = 0.34, rim: bool = True,
                 detail: str = "auto"):
        from .surfaces import NEGATIVE, POSITIVE, SURFACE
        self.surface, self.follow = surface, follow
        self.at = np.asarray(at, float)
        self.turn = np.eye(3) if turn is None else np.asarray(turn, float)
        self.scale, self.opacity, self.detail = float(scale), float(opacity), detail
        mol = surface.molecule
        V = np.vstack([p.mesh.V for p in surface.parts]) if surface.parts else np.zeros((1, 3))
        self.pivot = mol.coords.mean(0) if mol is not None and len(mol) else V.mean(0)
        self.colors = {1: POSITIVE, -1: NEGATIVE, 0: SURFACE}
        if isinstance(colors, str):
            self.colors = {k: colors for k in self.colors}
        elif colors:
            self.colors.update(colors)
        self.bands, self.alpha, self.rim = int(bands), float(alpha), bool(rim)
        self.vis = 1.0
        self._geo: dict = {}  # per part: (what it depends on, its outlines) from the last frame

    def transform(self):
        r"""(R, t, s), mapping local points $x$ to world points $s\,x R^\top + t$."""
        src = self.follow if self.follow is not None else self
        R, s = src.turn, src.scale
        return R, src.pivot * s + src.at - (src.pivot @ R.T) * s, s

    def strength(self) -> float:
        f = self.follow
        return self.opacity * self.vis * (1.0 if f is None else f.opacity * f.vis)


class Label:
    """A label on a point of a :class:`World` (``world.label``), drawn over the molecules each frame: a leader line
    from a small mark on the point to the text, faded with the point by the fog (and with its item), hidden while
    the point is behind the eye, off the panel, or (a residue) not yet grown, and moved to stay on the panel.
    Change ``text``, ``opacity`` (0–1), ``offset``, ``color`` between frames."""

    def __init__(self, world, target, text, residue=None, atom=None, offset=28.0, size: float = 11.0,
                 color: str = "#ECE9FF", leader: bool = True, mark: str | None = "dot", opacity: float = 1.0,
                 font: str | None = None, weight="regular", plate: bool = True):
        self.world, self.target, self.atom, self.plate = world, target, atom, bool(plate)
        self.residue = None
        self.offset, self.size, self.color, self.leader, self.mark = offset, float(size), color, leader, mark
        self.opacity, self.font, self.weight = float(opacity), font, weight
        from .cartoon import ProteinItem
        if isinstance(target, ProteinItem):
            p = target.protein
            if residue is None:
                raise TypeError("label a protein's residue: world.label(item, residue=k | \"chain A and resi 25\")")
            if isinstance(residue, str):
                r = p.residues_of(residue)
                if not len(r):
                    raise ValueError(f"no residue matches {residue!r}")
                residue = int(r[0])
            self.residue = int(residue)
            names = p.names[p.res_atoms[self.residue]]
            start = p.res_atoms[self.residue].start
            want = atom or "CA"
            if want == "tip":  # the side chain's atom farthest from the Cα
                ca = np.flatnonzero(names == "CA")
                side = np.flatnonzero(~np.isin(names, ["N", "CA", "C", "O", "OXT"]) &
                                      (np.array(p.elements)[start + np.arange(len(names))] != "H"))
                if len(ca) and len(side):
                    P = p.coords[start + side]
                    k = side[int(np.argmax(np.linalg.norm(P - p.coords[start + ca[0]], axis=1)))]
                else:
                    k = ca[0] if len(ca) else 0
            else:
                hit = np.flatnonzero(names == want)
                if not len(hit):
                    raise ValueError(f"residue {p.label(self.residue)} has no atom {want!r}")
                k = hit[0]
            self.local = p.coords[start + k]
            self.text = p.label(self.residue) if text is None else str(text)
        elif isinstance(target, Item):
            if atom is None:
                raise TypeError("label an item's atom: world.label(item, \"N1\", atom=i)")
            self.local = None
            self.text = f"{target.molecule.elements[int(atom)]}{int(atom) + 1}" if text is None else str(text)
        else:
            self.local = np.asarray(target, float).reshape(3)
            self.text = "" if text is None else str(text)

    def point(self):
        """(where the point is now (Å), how visible its item is (0–1))."""
        from .cartoon import ProteinItem
        t = self.target
        if isinstance(t, ProteinItem):
            R, tr, sc = t.transform()
            vis = t.opacity * t.vis
            if t.upto is not None:
                vis *= float(np.clip(t.upto - self.residue + 1.0, 0.0, 1.0))
            return self.local @ R.T * sc + tr, vis
        if isinstance(t, Item):
            return t.positions()[int(self.atom)], t.opacity * t.vis
        return self.local, 1.0


_SURF_LIGHT = (-0.45, 0.6, 0.65)  # towards the light in the eye's (right, up, towards) frame: upper left, in front
_SURF_STEPS = (0.2, 0.5, 0.78, 0.92)  # highlight bands: where N·L passes these


def _smooth01(x) -> float:
    x = min(max(float(x), 0.0), 1.0)
    return x * x * (3 - 2 * x)


class _Backdrop:
    def __init__(self, opacity=1.0):
        self.opacity = float(opacity)


class Stars(_Backdrop):
    """Tiny atoms far around: ``points`` (Å), ``sizes`` (Å), ``colors`` (indices into ``palette``)."""

    def __init__(self, points, sizes, colors, opacity=1.0):
        super().__init__(opacity)
        self.points, self.sizes, self.colors = points, sizes, colors


class Floor(_Backdrop):
    """A grid of lines in the horizontal plane at height ``z``, ``extent`` Å each way from (cx, cy), every ``step`` Å."""

    def __init__(self, z, extent, step, color, center, opacity=1.0):
        super().__init__(opacity)
        self.z, self.extent, self.step, self.color, self.center = z, extent, step, color, center


# ---------------------------------------------------------------- drawing helpers
_DISC = ("M%.2f,%.2fC%.2f,%.2f %.2f,%.2f %.2f,%.2fC%.2f,%.2f %.2f,%.2f %.2f,%.2f"
         "C%.2f,%.2f %.2f,%.2f %.2f,%.2fC%.2f,%.2f %.2f,%.2f %.2f,%.2fZ")


def _disc_d(x, y, r) -> list:
    a, b, c = np.asarray(x, float), np.asarray(y, float), np.asarray(r, float)
    q = 0.5523 * c
    # the 26 numbers of each disc formatted together (the text of one format per number, a few times faster)
    cols = np.stack([a + c, b, a + c, b + q, a + q, b + c, a, b + c, a - q, b + c, a - c, b + q, a - c, b,
                     a - c, b - q, a - q, b - c, a, b - c, a + q, b - c, a + c, b - q, a + c, b], 1)
    return [_DISC % tuple(row) for row in cols.tolist()]


def _quad_d(Q) -> list:
    return ["M{:.2f},{:.2f}L{:.2f},{:.2f}L{:.2f},{:.2f}L{:.2f},{:.2f}Z".format(*q) for q in Q.reshape(-1, 8).tolist()]


def _path(parts: list, fill: str, opacity: float, box):
    """One compound shape of ``parts`` (subpaths) in ``fill``; ``box`` (x0, y0, x1, y1) for the layout check."""
    if not parts:
        return
    ap = {"fill": fill, "stroke": None}
    if opacity < 0.999:
        ap["opacity"] = round(100 * opacity, 1)
    _check.add(_check.Item("shape", tuple(float(v) for v in box), _d._origin()))
    s = _d.session()
    for i in range(0, len(parts), 600):
        s.queue("path.create", d="".join(parts[i:i + 600]), closed=True, appearance=ap)


def _soft_normals(mesh, rounds: int = 3):
    """The mesh's normals averaged over their neighbours a few times (kept on the mesh)."""
    Ns = getattr(mesh, "_soft", None)
    if Ns is None or len(Ns) != len(mesh.V):
        E = mesh.edges()
        a, b = np.r_[E[:, 0], E[:, 1]], np.r_[E[:, 1], E[:, 0]]
        deg = np.bincount(a, minlength=len(mesh.V))[:, None] + 1.0
        Ns = mesh.N.copy()
        for _ in range(rounds):
            Ns = (Ns + np.stack([np.bincount(a, Ns[b, i], minlength=len(Ns)) for i in range(3)], 1)) / deg
        Ns /= np.maximum(np.linalg.norm(Ns, axis=1, keepdims=True), 1e-12)
        mesh._soft = Ns
    return Ns


def _depth_at(tri, Q):
    """Depth of the triangles ``tri`` (m, 3, 3: x, y, depth) at points Q (k, 2): the nearest triangle covering each
    point, NaN where none does."""
    a, b, c = tri[:, 0], tri[:, 1], tri[:, 2]
    v0, v1 = b[:, :2] - a[:, :2], c[:, :2] - a[:, :2]
    den = v0[:, 0] * v1[:, 1] - v0[:, 1] * v1[:, 0]
    ok = np.abs(den) > 1e-9
    a, v0, v1, den, zb, zc = a[ok], v0[ok], v1[ok], den[ok], b[ok, 2], c[ok, 2]
    out = np.full(len(Q), np.nan)
    if len(Q) * len(a) > 20000:  # only the triangles in each point's cell of a screen grid (the same result)
        xy = tri[ok][:, :, :2]
        lo, hi = xy.min(1), xy.max(1)
        q0 = np.minimum(Q.min(0), lo.min(0)) if len(lo) else Q.min(0)
        q1 = np.maximum(Q.max(0), hi.max(0)) if len(hi) else Q.max(0)
        g = max(float(np.sqrt(np.prod(np.maximum(q1 - q0, 1e-6)) / max(len(a), 1))) * 2.0, 1e-3)  # ~4 per cell
        nx = int(np.ceil((q1[0] - q0[0]) / g)) + 1
        c0 = np.floor((lo - q0) / g).astype(np.int64)
        c1 = np.floor((hi - q0) / g).astype(np.int64)
        span = c1 - c0 + 1
        cnt = span[:, 0] * span[:, 1]
        t = np.repeat(np.arange(len(a)), cnt)  # (triangle, cell) pairs over each triangle's box
        k = np.arange(len(t)) - np.repeat(np.cumsum(cnt) - cnt, cnt)
        sw = span[t, 0]
        cell = (c0[t, 1] + k // sw) * nx + c0[t, 0] + k % sw
        o = np.argsort(cell, kind="stable")
        cell, t = cell[o], t[o]
        qc = np.floor((Q - q0) / g).astype(np.int64)
        qcell = qc[:, 1] * nx + qc[:, 0]
        s0, s1 = np.searchsorted(cell, qcell), np.searchsorted(cell, qcell, side="right")
        m = s1 - s0
        pi = np.repeat(np.arange(len(Q)), m)  # (point, triangle) candidates
        ti = t[np.arange(len(pi)) - np.repeat(np.cumsum(m) - m, m) + np.repeat(s0, m)]
        q = Q[pi] - a[ti, :2]
        u = (q[:, 0] * v1[ti, 1] - q[:, 1] * v1[ti, 0]) / den[ti]
        v = (v0[ti, 0] * q[:, 1] - v0[ti, 1] * q[:, 0]) / den[ti]
        inside = (u >= 0) & (v >= 0) & (u + v <= 1)
        z = a[ti, 2] + u * (zb[ti] - a[ti, 2]) + v * (zc[ti] - a[ti, 2])
        best = np.full(len(Q), -np.inf)
        np.maximum.at(best, pi[inside], z[inside])
        return np.where(np.isfinite(best), best, np.nan)
    for i0 in range(0, len(Q), 64):
        q = Q[i0:i0 + 64, None, :] - a[None, :, :2]
        u = (q[..., 0] * v1[None, :, 1] - q[..., 1] * v1[None, :, 0]) / den
        v = (v0[None, :, 0] * q[..., 1] - v0[None, :, 1] * q[..., 0]) / den
        inside = (u >= 0) & (v >= 0) & (u + v <= 1)
        z = a[None, :, 2] + u * (zb - a[:, 2])[None] + v * (zc - a[:, 2])[None]
        z = np.where(inside, z, -np.inf)
        best = z.max(1)
        out[i0:i0 + 64] = np.where(np.isfinite(best), best, np.nan)
    return out


def _fogged(rgb, t, bg):
    """RGB colours faded towards the background by the amounts ``t`` (0: as it is)."""
    t = np.clip(np.asarray(t, float), 0.0, 1.0)[..., None]
    return rgb + (bg - rgb) * t


# ---------------------------------------------------------------- the world
class World:
    """Many molecules, reactions, surfaces and cartoons in one 3D space, drawn through an :class:`Eye`.

    See the module for an overview. ``background``: what the fog fades to (the page's colour);
    ``fog``: (start, end) Å behind the eye's target where molecules begin to fade and are faded by ``haze``
    (0–1); ``near``: Å in front of the eye within which atoms fade out (perspective eyes)."""

    def __init__(self, background: str = "#08072A", fog=(8.0, 70.0), haze: float = 0.85, near: float = 3.0):
        self.items: list[Item] = []
        self.surfaces: list[SurfaceItem] = []
        self.proteins: list = []
        self.backdrops: list[_Backdrop] = []
        self.labels: list[Label] = []
        self.marks: list = []
        self.bg = _rgb([background])[0]
        self.fog, self.haze, self.near = fog, float(haze), float(near)

    def add(self, mol: Molecule, at=(0.0, 0.0, 0.0), turn=None, scale: float = 1.0, opacity: float = 1.0,
            detail: str = "auto", style: str = "ball-and-stick", color="element", **kw) -> Item:
        """Place ``mol`` (its own coordinates moved by ``at``, turned by ``turn`` about its centre); returns the
        :class:`Item` (change ``at``, ``turn``, ``scale``, ``opacity`` between frames to animate it). A
        :func:`~splinx.chem.trajectory` is :meth:`add_trajectory` (``**kw``: its ``period``, ``phase``, …)."""
        from .folding import Folding
        from .proteins import Protein
        from .trajectories import Trajectory
        if isinstance(mol, Folding):
            return self.add_folding(mol, at, turn, scale, opacity, detail, color="ss" if color == "element" else color,
                                    **kw)
        if isinstance(mol, Trajectory):
            return self.add_trajectory(mol, at, turn, scale, opacity, detail, style, color, **kw)
        if isinstance(mol, Protein):
            return self.add_protein(mol, at, turn, scale, opacity, detail, color="ss" if color == "element" else color,
                                    **kw)
        if kw:
            raise TypeError(f"World.add got unexpected arguments {sorted(kw)}")
        if style not in ("ball-and-stick", "sticks", "spacefill"):
            raise ValueError(f'a World draws "ball-and-stick", "sticks" or "spacefill", not {style!r}')
        it = Item(mol, _Geom(mol, None, style, 1.0, color, None), at, turn, scale, opacity, detail)
        self.items.append(it)
        return it

    def add_reaction(self, r, at=(0.0, 0.0, 0.0), turn=None, scale: float = 1.0, opacity: float = 1.0,
                     detail: str = "auto", phase: float = 0.0, period: float = 6.0, every: float | None = None,
                     repeat: int | None = None, fade: float = 0.08, hold: bool = False, spin=None,
                     drift=(0.0, 0.0, 0.0)) -> ReactionItem:
        """Place a reaction happening over and over (``r``: a :func:`~splinx.chem.reaction3d`, or a reaction it
        takes); returns the :class:`ReactionItem` (see it for ``phase``, ``period``, ``every``, ``repeat``,
        ``fade``, ``hold``, ``spin``, ``drift``; ``at`` may list one place per cycle). Many reactions can share one
        ``r``: it is only read."""
        if not hasattr(r, "positions"):
            from .react3d import reaction3d
            r = reaction3d(r)
        it = ReactionItem(r, at, turn, scale, opacity, detail, phase, period, every, repeat, fade, hold, spin, drift)
        it.time(0.0)
        self.items.append(it)
        return it

    def add_trajectory(self, traj, at=(0.0, 0.0, 0.0), turn=None, scale: float = 1.0, opacity: float = 1.0,
                       detail: str = "auto", style: str = "ball-and-stick", color="element",
                       period: float | None = None, phase: float = 0.0, repeat: int | None = None,
                       bounce: bool = False, spin=None) -> TrajectoryItem:
        """Place a :func:`~splinx.chem.trajectory` (its coordinates moved by ``at``, as :meth:`add`); returns the
        :class:`TrajectoryItem` (``item.show(u)`` per frame, or ``period`` s: ``world.time(t)`` / ``draw(…, t=)``
        plays it, see the item for ``phase``, ``repeat``, ``bounce``, ``spin``). Many items can share one
        trajectory: it is only read."""
        if style not in ("ball-and-stick", "sticks", "spacefill"):
            raise ValueError(f'a World draws "ball-and-stick", "sticks" or "spacefill", not {style!r}')
        G = _Geom(traj.molecule, None, style, 1.0, color, None)
        it = TrajectoryItem(traj, G, at, turn, scale, opacity, detail, period, phase, repeat, bounce, spin)
        it.time(0.0)
        self.items.append(it)
        return it

    def add_surface(self, surface, follow: Item | None = None, at=(0.0, 0.0, 0.0), turn=None, scale: float = 1.0,
                    opacity: float = 1.0, colors=None, bands: int = 3, alpha: float = 0.34, rim: bool = True,
                    detail: str = "auto") -> SurfaceItem:
        """Place a :class:`~splinx.chem.Surface` (``chem.surface``, a cube's or an orbital's lobes): translucent,
        shaded in bands, depth-sorted with the molecules. ``follow=item`` moves it with that molecule; see
        :class:`SurfaceItem` for the rest. Returns the item (change ``opacity``, ``at``, ``turn`` per frame)."""
        it = SurfaceItem(surface, follow, at, turn, scale, opacity, colors, bands, alpha, rim, detail)
        self.surfaces.append(it)
        return it

    def add_protein(self, p, at=(0.0, 0.0, 0.0), turn=None, scale: float = 1.0, opacity: float = 1.0,
                    detail: str = "auto", color="ss", helix: str = "ribbon", ligands: bool = True, sticks=None,
                    highlight=None, highlight_color: str = "#ECE9FF", highlight_sticks=False, labels=None,
                    label_size: float = 10.0, label_color: str = "#ECE9FF", label_atom: str = "CA",
                    atom_color="element"):
        """Place a :func:`~splinx.chem.protein` as a cartoon (``color`` "ss", "chain", "rainbow", a colour or
        f(residue); ``helix`` "ribbon" or "tube"; ``highlight``: residues (indices or a query) in
        ``highlight_color``, with ``highlight_sticks`` True / "sticks" / "ball-and-stick" their side chains too, in
        that colour, depth-sorted with the cartoon (``item.highlight_items``)) with its ligands in ball and stick (``ligands``: True, all but crystallisation
        additives (``chem.proteins.ADDITIVES``); False; or a list of :class:`~splinx.chem.Ligand`) and the side
        chains of ``sticks`` (a query or residue indices, e.g. ``p.pocket()``) as sticks. ``labels``: residues
        (indices or a query) named ("A:Asp25") at their ``label_atom`` ("CA", "tip": the side chain's end, or an
        atom name), or {residue: text}, as :meth:`label` (``item.labels``). ``atom_color`` of the ligands and side
        chains: "element" (light carbons on the ligands), "palette" (:data:`~splinx.chem.PALETTE_ELEMENTS`: no warm
        tints; ligand carbons in ink, side-chain carbons soft) or a dict {element: colour} over them. Returns the
        :class:`~splinx.chem.ProteinItem` (``at``, ``turn``, ``scale``, ``opacity``, ``upto`` per frame;
        ``item.ligand_items`` / ``item.stick_items`` follow it)."""
        from .cartoon import ProteinItem
        from .structures import PALETTE_ELEMENTS
        if atom_color == "element":
            lig_look, side_look = _LIGAND, _SIDE
        elif atom_color == "palette":
            lig_look, side_look = PALETTE_ELEMENTS, {**PALETTE_ELEMENTS, "C": _SIDE["C"]}
        elif isinstance(atom_color, dict):
            lig_look, side_look = {**_LIGAND, **atom_color}, {**_SIDE, **atom_color}
        else:
            raise ValueError(f'atom_color: "element", "palette" or {{element: colour}}, not {atom_color!r}')
        it = ProteinItem(p, at, turn, scale, opacity, color, helix, detail, highlight, highlight_color)
        if ligands:
            from .proteins import ADDITIVES
            for lg in ([lg for lg in p.ligands if lg.name not in ADDITIVES] if ligands is True else ligands):
                li = Item(lg.molecule, _Geom(lg.molecule, None, "ball-and-stick", 1.3, lig_look, None))
                it.ligand_items.append(li)
                self.items.append(li)
        hl = set()
        if highlight is not None and highlight_sticks:
            style = "ball-and-stick" if highlight_sticks == "ball-and-stick" else "sticks"
            if highlight_sticks not in (True, "sticks", "ball-and-stick"):
                raise ValueError(f'highlight_sticks: True, "sticks" or "ball-and-stick", not {highlight_sticks!r}')
            res = p.residues_of(highlight) if isinstance(highlight, str) else np.asarray(highlight, int).reshape(-1)
            for r in res.tolist():
                m = self._side_chain(p, r)
                if m is None:
                    continue
                look = {e: highlight_color for e in set(m.elements)}
                hi = Item(m, _Geom(m, None, style, 1.7 if style == "sticks" else 1.0, look, None))
                it.highlight_items.append(hi)
                self.items.append(hi)
                hl.add(r)
        if sticks is not None:  # each residue's side chain an item of its own: depth-sorted residue by residue
            res = p.residues_of(sticks) if isinstance(sticks, str) else np.asarray(sticks, int).reshape(-1)
            for r in res.tolist():
                m = None if r in hl else self._side_chain(p, r)
                if m is None:
                    continue
                si = Item(m, _Geom(m, None, "sticks", 1.3, side_look, None))
                it.stick_items.append(si)
                self.items.append(si)
        it.sync()
        self.proteins.append(it)
        if labels is not None:
            if isinstance(labels, dict):
                named = {int(k): str(v) for k, v in labels.items()}
            else:
                r = p.residues_of(labels) if isinstance(labels, str) else np.asarray(labels, int).reshape(-1)
                named = {int(k): None for k in r}
            it.labels = [self.label(it, t, residue=k, atom=label_atom, size=label_size, color=label_color)
                         for k, t in named.items()]
        return it

    def add_folding(self, f, at=(0.0, 0.0, 0.0), turn=None, scale: float = 1.0, opacity: float = 1.0,
                    detail: str = "auto", color="ss", helix: str = "ribbon", smooth: float = 1.0, blend: float = 3.0,
                    ghost: float = 0.0, ghost_color: str = "#9C9AE8", hbonds=False, glow=False,
                    water=False, contacts=False, lockin=False, sticks=None, ligands=False, atom_color="palette"):
        r"""Place a :func:`~splinx.chem.fold` trajectory as a cartoon that forms while it plays (built from the $\mathrm{C}_\alpha$
        trace; ``color`` "ss" blends with the elements as they form, or "rainbow", "chain", a colour, f(residue));
        returns the :class:`~splinx.chem.FoldItem` (``item.show(u)`` per frame; ``smooth`` / ``blend``: frames of
        smoothing for the positions / the elements forming). ``ghost``: the native structure drawn over it as a
        faint cartoon of this opacity in ``ghost_color`` (``item.ghost``, a :class:`~splinx.chem.NativeGhost`: change
        its ``opacity`` per frame); 0: none (``item.ghost`` is None). ``hbonds``: True (or a dict of its options) adds
        the backbone hydrogen bonds as dashes that snap in as they form (``item.hbonds``, a
        :class:`~splinx.chem.HBondMarks`; else None). ``glow``: True (or a dict) hydrophobic residues glow as they
        are buried (``item.glow``, a :class:`~splinx.chem.BurialGlow`); ``water``: True (or a dict) a faint cloud of
        water particles pushed out of the core as the chain collapses (``item.water``, a
        :class:`~splinx.chem.WaterCloud`); ``color="hydropathy"`` tints residues polar sky, hydrophobic violet;
        ``contacts``: True (or a dict) the native contacts as lines that light up and flash as they form, with the
        contact map's cells (``item.contacts``, a :class:`~splinx.chem.ContactLines`); ``lockin``: True (or a dict)
        a brief glow as it locks into the native fold (``item.lockin``, a :class:`~splinx.chem.LockInGlow`). An
        all-atom :func:`~splinx.chem.md` trajectory also takes ``sticks`` (True: every side chain; a query or
        residue indices) and ``ligands`` (True: all but additives; or a list of Ligands) moving per frame
        (``item.md_atoms``, a :class:`~splinx.chem.MDAtoms`), coloured by ``atom_color`` ("palette", a colour or
        {element: colour}); its cartoon's ribbons follow the real carbonyls."""
        from .foldview import BurialGlow, ContactLines, FoldItem, HBondMarks, LockInGlow, NativeGhost, WaterCloud
        it = FoldItem(f, at, turn, scale, opacity, color, helix, detail, smooth, blend)
        it.ghost = None
        if ghost > 0:
            it.ghost = NativeGhost(f, ghost_color, ghost, helix, detail)
            self.proteins.append(it.ghost)
        self.proteins.append(it)
        it.sync()
        opts = lambda v: v if isinstance(v, dict) else {}  # noqa: E731
        it.water = WaterCloud(self, it, **opts(water)) if water else None
        it.contacts = ContactLines(self, it, **opts(contacts)) if contacts else None
        it.hbonds = HBondMarks(self, it, **opts(hbonds)) if hbonds else None
        it.glow = BurialGlow(self, it, **opts(glow)) if glow else None
        it.lockin = LockInGlow(self, it, **opts(lockin)) if lockin else None
        if (sticks is not None and sticks is not False) or ligands:
            if not hasattr(f, "atoms"):
                raise ValueError("sticks / ligands need an all-atom trajectory (chem.md), not a Cα folding")
            from .foldview import MDAtoms
            MDAtoms(self, it, sticks, ligands, atom_color, smooth)
            it.md_atoms.show(*it._spline_at())
            it.sync()
        return it

    def add_marks(self, follow=None, opacity: float = 1.0):
        """A layer of lines and dots (a :class:`~splinx.chem.Marks`: ``m.lines(A, B, …)``, ``m.dots(P, …)``, refilled
        per frame) drawn depth-sorted with the molecules and cartoons; ``follow``: an item whose own coordinates
        the marks are given in (they move and fade with it)."""
        from .marks import Marks
        m = Marks(follow, opacity)
        self.marks.append(m)
        return m

    def label(self, target, text=None, residue=None, atom=None, offset=28.0, size: float = 11.0,
              color: str = "#ECE9FF", leader: bool = True, mark: str | None = "dot", opacity: float = 1.0,
              font: str | None = None, weight="regular", plate: bool = True) -> Label:
        """Label a point: ``target`` a position (Å, in the world), an item and its ``atom`` (index), or a protein's
        item and its ``residue`` (index or a query, e.g. "chain A and resi 25"; at its ``atom``: "CA" (default),
        another atom name, or "tip": the side chain's end). ``text``: default the residue's name ("A:Asp25") or
        the atom's. ``offset``: pt from the point to the text, away from the panel's centre (or (dx, dy));
        ``leader``: a line to the text; ``mark``: "dot", "ring" or None on the point; ``size`` / ``font`` /
        ``weight`` / ``color`` of the text (plain fonts; "$…$" is LaTeX); ``plate``: a translucent backing in the
        background's colour, so it reads over the molecules. Returns the :class:`Label`; it fades with the fog
        and its item, hides behind the eye, stays on the panel and moves off the labels drawn before it."""
        lb = Label(self, target, text, residue, atom, offset, size, color, leader, mark, opacity, font, weight,
                   plate)
        self.labels.append(lb)
        return lb

    def _labels(self, proj, box):
        from .. import plaintext as _pt
        x0, y0, x1, y1 = box
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        placed: list = []
        for lb in self.labels:
            if lb.opacity <= 0.004 or not lb.text:
                continue
            P, vis = lb.point()
            ax, ay, w, kf, e = proj(P[None])
            px, py = float(ax[0]), float(ay[0])
            a = lb.opacity * vis * float(self._near(e)[0]) * (1.0 - float(self._fog(w)[0]))
            if a <= 0.004 or e[0] <= self.near or not (x0 <= px <= x1 and y0 <= py <= y1):
                continue
            col = _hex(_rgb([lb.color]))[0]
            o = round(100 * min(a, 1.0), 1)
            if isinstance(lb.offset, (int, float)):
                d = np.array([px - cx, py - cy])
                n = float(np.linalg.norm(d))
                d = d / n if n > 1e-6 * max(x1 - x0, 1.0) else np.array([0.7071, -0.7071])
                d = np.array([d[0], min(d[1], -0.35) if abs(d[0]) < 0.35 else d[1]])  # not straight down
                d = d / np.linalg.norm(d) * float(lb.offset)
            else:
                d = np.asarray(lb.offset, float)
            tex = lb.text.startswith("$") or "\\" in lb.text
            if tex:
                b = _d.texbox(lb.text, lb.size)
                tw, asc, desc = b["w"], b["ascent"], b["descent"]
            else:
                b = _pt.textbox(lb.text, lb.size, font=lb.font, weight=lb.weight)
                tw, asc, desc = b["w"], b["ascent"], b["descent"]
            m, gap = 3.0, 2.5
            ex, ey = px + d[0], py + d[1]
            right = d[0] >= 0
            if right and ex + gap + tw > x1 - m:  # no room on that side: the other
                right, ex = False, px - abs(d[0])
            elif not right and ex - gap - tw < x0 + m:
                right, ex = True, px + abs(d[0])
            h2 = (asc + desc) / 2
            ey = min(max(ey, y0 + m + h2), y1 - m - h2)
            tx = ex + gap if right else ex - gap - tw
            tx = min(max(tx, x0 + m), x1 - m - tw)
            for _ in range(4):  # off the labels placed before it
                hit = [q for q in placed if tx < q[2] + 2 and tx + tw > q[0] - 2 and ey - h2 < q[3] + 2 and
                       ey + h2 > q[1] - 2]
                if not hit:
                    break
                q = hit[0]
                ey = q[3] + 2 + h2 + 0.5 if ey >= (q[1] + q[3]) / 2 else q[1] - 2 - h2 - 0.5
                ey = min(max(ey, y0 + m + h2), y1 - m - h2)
            placed.append((tx, ey - h2, tx + tw, ey + h2))
            r0 = 0.0
            if lb.mark == "dot":
                r0 = max(1.6, lb.size * 0.16)
                _d.circle(px, py, r0, fill=col, stroke=None, opacity=o)
            elif lb.mark == "ring":
                r0 = max(4.0, lb.size * 0.5)
                _d.circle(px, py, r0, fill=None, stroke=col, width=max(0.8, lb.size * 0.1), opacity=o)
            if lb.leader:
                ux, uy = ex - px, ey - py
                L = float(np.hypot(ux, uy))
                if L > r0 + 2.0:
                    sx_, sy_ = px + ux / L * (r0 + 1.0), py + uy / L * (r0 + 1.0)
                    _d.line(sx_, sy_, ex, ey, stroke=col, width=max(0.6, lb.size * 0.075), opacity=o)
            if lb.plate:
                _d.rect(tx - 3.0, ey - h2 - 1.5, tw + 6.0, 2 * h2 + 3.0, radius=2.5, fill=_hex(self.bg[None])[0],
                        stroke=None, opacity=round(72 * min(a, 1.0), 1))
            if tex:  # (LaTeX has no opacity: its colour faded into the background instead)
                mix = _hex(self.bg + (_rgb([lb.color])[0] - self.bg) * min(a, 1.0))[0]
                _d.tex(lb.text, tx, ey, lb.size, mix, valign="middle")
            else:
                _pt.text(lb.text, tx, ey, lb.size, col, valign="middle", font=lb.font, weight=lb.weight, opacity=o)

    @staticmethod
    def _side_chain(p, r):
        r"""Residue r's side chain from its $\mathrm{C}_\alpha$ (heavy atoms) as a Molecule; None for glycine."""
        at_ = np.arange(p.res_atoms[r].start, p.res_atoms[r].stop)
        els = np.array([p.elements[i] for i in at_.tolist()])
        at_ = at_[~np.isin(p.names[at_], MAIN_CHAIN) & (els != "H")]
        return p.atoms_molecule(at_) if len(at_) >= 2 else None

    def time(self, t: float):
        """Set every reaction and timed trajectory in the world to time $t$ (s)."""
        for it in self.items:
            if isinstance(it, (ReactionItem, TrajectoryItem)):
                it.time(t)

    def stars(self, n: int = 300, radius: float = 150.0, depth: float = 0.5, size=(0.15, 0.5),
              colors=("#ECE9FF", "#9C9AE8", "#5C5AD6"), seed: int = 1, center=(0.0, 0.0, 0.0),
              opacity: float = 1.0) -> Stars:
        r"""``n`` tiny atoms in a shell from $\mathit{radius}\,(1 - \mathit{depth})$ to ``radius`` Å around ``center``."""
        rng = np.random.default_rng(seed)
        v = rng.normal(size=(n, 3))
        v /= np.linalg.norm(v, axis=1, keepdims=True)
        r = radius * (1 - depth * rng.random(n))
        s = Stars(np.asarray(center, float) + v * r[:, None], rng.uniform(*size, n),
                  rng.integers(0, len(colors), n), opacity)
        s.palette = _rgb(list(colors))
        self.backdrops.append(s)
        return s

    def floor(self, z: float = -10.0, extent: float = 80.0, step: float = 8.0, color: str = "#5C5AD6",
              center=(0.0, 0.0), opacity: float = 1.0) -> Floor:
        """A faint grid in the horizontal plane at height ``z``, fading with distance."""
        f = Floor(float(z), float(extent), float(step), _rgb([color])[0], np.asarray(center, float), opacity)
        self.backdrops.append(f)
        return f

    # -------------------------------------------------------- projection
    def _projector(self, x, y, W, H, eye: Eye):
        return eye._projector(x, y, W, H)

    def _fog(self, w):
        a, b = self.fog
        return self.haze * np.clip((-np.asarray(w, float) - a) / max(b - a, 1e-6), 0.0, 1.0)

    def _near(self, e):
        return np.clip((np.asarray(e, float) - self.near) / max(self.near, 1e-6), 0.0, 1.0)

    # -------------------------------------------------------- drawing
    def draw(self, x: float, y: float, W: float, H: float, eye: Eye, t: float | None = None):
        """Draw the world in the panel (x, y, W, H) as ``eye`` sees it (its reactions at time ``t`` s first, when
        given)."""
        if t is not None:
            self.time(t)
        proj = self._projector(x, y, W, H, eye)
        box = (x, y, x + W, y + H)
        for pr in self.proteins:
            pr.sync()
        for b in self.backdrops:
            if b.opacity > 0.004:
                (self._stars if isinstance(b, Stars) else self._floor)(b, proj, box)
        entries = []  # (depth, kind, payload): kind 0 an atom, 1 a half bond, 2 a whole small molecule
        for it in self.items:
            if it.opacity * it.vis <= 0.004 or not len(it.coords):
                continue
            P = it.positions()
            ax, ay, w, kf, e = proj(P)
            vis = e > 0.2 * self.near
            if not vis.any():
                continue
            if not ((ax > x - 50) & (ax < x + W + 50) & (ay > y - 50) & (ay < y + H + 50) & vis).any():
                continue
            ra = it.G.ra1 * it.scale
            rpt = ra * kf
            heavy = np.median(rpt) if len(rpt) else 0.0
            full = it.detail == "full" or heavy > 5.0
            if full:
                self._full(it, P, ax, ay, w, kf, e, ra, rpt, proj, entries)
            else:
                cz = float(np.average(w))
                entries.append((cz, 2, (it, ax, ay, w, e, rpt, heavy)))
        for pr in self.proteins:
            entries += pr.pieces(self, proj, eye, box)
        for mk in self.marks:
            entries += mk.pieces(self, proj, eye, box)
        entries.sort(key=lambda t: (t[0], t[1]))
        pieces = []
        for s in self.surfaces:
            if s.strength() > 0.004:
                pieces += self._surface(s, proj, eye, box)
            else:
                self._warm(s, proj)
        def other(_, kind, pay):
            if kind == 0:
                self._atom(*pay)
            elif kind == 1:
                self._bond(*pay)
            elif kind == 2:
                self._small(*pay, box)
            else:  # a surface's piece (3) or marks (5)
                for d, col, op, bb in pay["shapes"]:
                    _path(d, col, op, bb)

        ordered = self._weave(entries, pieces)
        if self.marks:
            from .marks import merge_runs
            ordered = merge_runs(ordered)
        if self.proteins:
            from .cartoon import draw_groups
            draw_groups(self, ordered, other, box)
        else:
            for k in ordered:
                other(*k)
        if self.labels:
            self._labels(proj, box)

    # -------------------------------------------------------- surfaces
    def _warm(self, s: SurfaceItem, proj):
        """While a surface isn't shown yet (faded out), make one more of the meshes its frames can need (its level of
        detail for this eye first, then the coarser ones down to the one the depth order uses) with their soft
        normals and patches, one step a frame: the frame it fades in doesn't make them all at once."""
        if getattr(s, "_warmed", False):
            return
        from .cartoon import _Patches
        R, t, sc = s.transform()
        for part in s.surface.parts:
            if s.detail == "full":
                ks = [1]
            else:
                ck = proj((part.mesh.V.mean(0) @ R.T * sc + t)[None])[3]
                top = part.level_for(600)
                ks = [part.level_for(max(part.area * (sc * ck[0]) ** 2 / 8.0, 300.0)), top, *range(1, top + 1)]
            for k in dict.fromkeys(ks):
                if k > 1 and k not in part._lods:
                    part.level(k)
                    return
                m = part.level(k)
                if getattr(m, "_soft", None) is None or len(m._soft) != len(m.V):
                    _soft_normals(m)
                    return
                if getattr(m, "_patches", None) is None:
                    m._patches = _Patches(m.V, m.F)
                    return
        s._warmed = True

    def _surface(self, s: SurfaceItem, proj, eye: Eye, box) -> list:
        """One piece per visible part of s: its shapes (silhouette, highlight bands, rim) and what the depth order
        needs (its front triangles on screen with their depths)."""
        from ..three.iso import clip
        from .cartoon import _Patches, _drop
        from .render import _shade

        R, t, sc = s.transform()
        Re, Ue, De = eye.axes
        L = _SURF_LIGHT[0] * Re + _SURF_LIGHT[1] * Ue + _SURF_LIGHT[2] * De
        L /= np.linalg.norm(L)
        E = eye.position()
        strength = s.strength()
        out = []
        for pi, part in enumerate(s.surface.parts):
            c3 = part.mesh.V.mean(0) @ R.T * sc + t
            cx_, cy_, cw, ck, ce = proj(c3[None])
            if ce[0] <= 0.2 * self.near:
                continue
            # level of detail: triangles about 4 pt across on screen
            target = np.inf if s.detail == "full" else max(part.area * (sc * ck[0]) ** 2 / 8.0, 300.0)

            def front(mesh, cull=True):
                V = mesh.V @ R.T * sc + t
                N = mesh.N @ R.T
                Ns = _soft_normals(mesh) @ R.T  # for the bands: no specks where the normals turn fast (creases)
                ax, ay, w, kf, e = proj(V)
                if E is None:
                    f = N @ De
                else:
                    f = np.einsum("ij,ij->i", N, (E - V) / np.maximum(np.linalg.norm(E - V, axis=1, keepdims=True),
                                                                      1e-9))
                pt = getattr(mesh, "_patches", None)
                if pt is None:
                    pt = mesh._patches = _Patches(mesh.V, mesh.F)
                vis = pt.visible(ax, ay, box) if cull else None  # the patches wholly off the panel left out
                F0, B0 = (mesh.F, mesh.boundary()) if vis is None else vis
                front.culled = vis is not None
                A_, F_, B_ = clip(F0, np.c_[ax, ay, w, f, Ns @ L, -f], 3, 0.0, B0)  # facing us
                if len(F_):  # where a fold turns away the smooth normals still face the eye a little: those
                    # triangles, turned over on screen, would cancel their neighbours' cover (non-zero rule)
                    a, b, c = A_[F_[:, 0], :2], A_[F_[:, 1], :2], A_[F_[:, 2], :2]
                    ar = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
                    ok = ar * np.sign(ar.sum()) >= 0
                    if not ok.all():  # (a few: their edges moved into the boundary, not a search)
                        F_, B_ = _drop(F_, B_, ok, len(A_))
                return A_, F_, B_

            # the shapes' outlines are kept while nothing they depend on moves (a still eye: only colours and
            # opacity are worked out again)
            key = (eye._vec().tobytes(), R.tobytes(), t.tobytes(), sc, tuple(box), self.near, s.detail, s.bands,
                   s.rim, target)
            geo = s._geo.get(pi)
            if geo is None or geo[0] != key:
                geo = s._geo[pi] = (key, self._surface_geometry(s, part, front, target, box))
            geo = geo[1]
            if geo is None:
                continue
            op = strength * float(self._near(ce)[0])
            if op <= 0.004:
                continue
            fog = float(self._fog(cw)[0])
            base = _rgb([s.colors.get(part.sign, s.colors[0])])[0]
            bb = geo["box"]
            shapes = []
            for d, level, f in geo["ds"]:
                colour = _hex(_fogged(_shade(base, level)[None], fog, self.bg))[0]
                shapes.append(([d], colour, (s.alpha if f is None else f) * op, bb))
            out.append(dict(depth=float(cw[0]), shapes=shapes, tri=geo["tri"], box=bb))
        return out

    @staticmethod
    def _surface_geometry(s, part, front, target, box):
        """What a surface part's shapes are made of, from the eye alone: {"ds": [(path data, shade, opacity
        factor (None: the body's alpha))], "tri": front triangles for the depth order, "box"}; None: nothing on
        the panel."""
        from ..three.iso import clip, outline, outline_d
        A1, F1, B1 = front(part.lod(target))
        if not len(F1):
            return None
        if A1[:, 0].max() < box[0] or A1[:, 0].min() > box[2] or A1[:, 1].max() < box[1] or \
                A1[:, 1].min() > box[3]:
            return None
        P2 = A1[:, :2]
        bb = (float(P2[:, 0].min()), float(P2[:, 1].min()), float(P2[:, 0].max()), float(P2[:, 1].max()))
        ds = []

        def emit(Ak, Bk, level, f):
            order, starts = outline(None, len(Ak), Bk)
            d = outline_d(Ak[:, :2], order, starts)
            if d:
                ds.append((d, level, f))

        emit(A1, B1, 0.95, None)
        Ak, Fk, Bk = A1, F1, B1
        for k, thr in enumerate(_SURF_STEPS[:max(s.bands, 0)]):
            Ak, Fk, Bk = clip(Fk, Ak, 4, thr, Bk)
            if not len(Fk):
                break
            emit(Ak, Bk, 1.15 + 0.22 * k, 0.2 if k < 2 else 0.28)
        if s.rim:
            Ar, Fr, Br = clip(F1, A1, 5, -0.28, B1)
            if len(Fr):
                emit(Ar, Br, 1.45, 0.45)
        # the depth order: the coarse front, all of it (what is off the panel counts as it did)
        if len(F1) > 1200:
            Ao, Fo = front(part.lod(600), False)[:2]
        elif not front.culled:
            Ao, Fo = A1, F1
        else:
            Ao, Fo = front(part.lod(target), False)[:2]
            if len(Fo) > 1200:
                Ao, Fo = front(part.lod(600), False)[:2]
        return dict(ds=ds, tri=Ao[Fo][:, :, :3], box=bb)

    @staticmethod
    def _weave(entries, pieces):
        """The draw order: the entries (sorted back to front) with each surface piece put where the fewest of the
        atoms and bonds it overlaps on screen end up on the wrong side of it (behind its front: before it; in
        front: after it); a piece overlapping none goes by its centre's depth."""
        if not pieces:
            return entries
        n = len(entries)
        if n:
            dep = np.array([e[0] for e in entries], float)
            pts = np.empty((n, 2))
            for k, (_, kind, pay) in enumerate(entries):
                if kind == 0:
                    pts[k] = pay[0], pay[1]
                elif kind == 1:
                    pts[k] = (pay[0] + pay[1]) / 2
                elif kind in (4, 5):
                    b = pay["box"]
                    pts[k] = (b[0] + b[2]) / 2, (b[1] + b[3]) / 2
                else:
                    pts[k] = np.mean(pay[1]), np.mean(pay[2])
        slots = []
        for pc in pieces:
            at = int(np.searchsorted(dep, pc["depth"])) if n else 0
            if n:
                x0, y0, x1, y1 = pc["box"]
                near = np.flatnonzero((pts[:, 0] >= x0) & (pts[:, 0] <= x1) & (pts[:, 1] >= y0) & (pts[:, 1] <= y1))
                if len(near):
                    z = _depth_at(pc["tri"], pts[near])
                    hit = ~np.isnan(z)
                    if hit.any():
                        k, zk = near[hit], z[hit]
                        behind = k[dep[k] < zk]
                        front = k[dep[k] >= zk]
                        # placed at p: the entries behind it with index ≥ p and those in front with index < p are
                        # on the wrong side
                        cb = np.bincount(behind, minlength=n)
                        cf = np.bincount(front, minlength=n)
                        cost = np.r_[np.cumsum(cb[::-1])[::-1], 0] + np.r_[0, np.cumsum(cf)]
                        best = np.flatnonzero(cost == cost.min())
                        at = int(best[np.argmin(np.abs(best - at))])
            slots.append((at, pc["depth"], pc))
        slots.sort(key=lambda s: (s[0], s[1]))
        out, j = [], 0
        for k in range(n + 1):
            while j < len(slots) and slots[j][0] == k:
                out.append((slots[j][1], 3, slots[j][2]))
                j += 1
            if k < n:
                out.append(entries[k])
        return out

    def _full(self, it, P, ax, ay, w, kf, e, ra, rpt, proj, entries):
        G = it.G
        fog = self._fog(w)
        op = it.opacity * it.vis * self._near(e)
        show = np.flatnonzero((op > 0.004) & (rpt > 0.05))
        if len(show):  # every layer's colour of every atom shown, at once
            cols = self._shades(G.base[show], _LAYERS[:, 2], fog[show])
            for j, i in enumerate(show.tolist()):
                entries.append((w[i], 0, (ax[i], ay[i], rpt[i], cols[j], op[i])))
        a, b = G.a, G.b
        if not len(a):
            return
        r = G.r1 * it.scale
        v = P[b] - P[a]
        dist = np.linalg.norm(v, axis=1, keepdims=True)
        start = P[a] + v / np.maximum(dist, 1e-9) * np.sqrt(np.maximum(ra[a] ** 2 - r**2, 0))[:, None]
        sx0, sy0, d0, k0, e0 = proj(start)
        sx1, sy1, d1, k1, e1 = proj((P[a] + P[b]) / 2)
        p0, p1 = np.stack([sx0, sy0], 1), np.stack([sx1, sy1], 1)
        t = p1 - np.stack([ax[a], ay[a]], 1)
        tl = np.linalg.norm(t, axis=1, keepdims=True)
        tc = np.where((a < b)[:, None], t, -t)
        nrm = np.stack([-tc[:, 1], tc[:, 0]], 1) / np.maximum(tl, 1e-9)
        lit = nrm * np.where(nrm @ _LIGHT2D < 0, -1.0, 1.0)[:, None]
        wA, wB = r * k0, r * k1
        lat = G.off * G.r1 * it.scale * (k0 + k1) / 2
        shift = nrm * lat[:, None]
        p0, p1 = p0 + shift, p1 + shift
        dep = (d0 + d1) / 2
        fog = self._fog(dep)
        opb = it.opacity * it.vis * np.minimum(self._near(e0), self._near(e1))
        show = np.flatnonzero((tl[:, 0] > 0.05) & (wA > 0.02) & (opb > 0.004))
        if len(show):
            cols = self._shades(G.base[a[show]], _BANDS[:, 2], fog[show])
            for j, q in enumerate(show.tolist()):
                entries.append((dep[q], 1, (p0[q], p1[q], wA[q], wB[q], lit[q], cols[j], opb[q])))

    def _shades(self, base, levels, fog) -> list:
        """[[hex per level] per row]: the colours ``base`` (n, 3) shaded to ``levels`` (as ``_shade``) and faded
        into the background by ``fog`` (n,)."""
        k = np.asarray(levels, float)[None, :, None]
        b = np.asarray(base, float)[:, None, :]
        sh = np.where(k <= 1, b * (0.5 + 0.5 * k), b + (255.0 - b) * (k - 1) * 0.75)
        rgb = _fogged(sh, np.broadcast_to(np.asarray(fog, float)[:, None], sh.shape[:2]), self.bg)
        v = np.clip(np.rint(rgb), 0, 255).astype(int).reshape(-1, 3).tolist()
        hx = ["#%02X%02X%02X" % (r_, g_, b_) for r_, g_, b_ in v]
        m = len(levels)
        return [hx[i:i + m] for i in range(0, len(hx), m)]

    def _atom(self, x, y, r, cols, op):
        idx = _ALL6 if r > 2.2 else _EVEN3 if r > 0.9 else _ONE
        ap = {"stroke": None} if op >= 0.999 else {"stroke": None, "opacity": 100 * op}
        s, origin = _d.session(), _d._origin()
        for m in idx:
            rad = r * _LAYERS[m, 0]
            sh = r * _LAYERS[m, 1]
            cx, cy = x + sh * _LIGHT2D[0], y + sh * _LIGHT2D[1]
            _check.add(_check.Item("shape", (cx - rad, cy - rad, cx + rad, cy + rad), origin))
            s.queue("shape.ellipse", x=cx - rad, y=cy - rad, width=2 * rad, height=2 * rad,
                    appearance={"fill": cols[m], **ap})

    def _bond(self, p0, p1, wA, wB, lit, cols, op):
        ms = (0, 1, 2) if max(wA, wB) > 1.2 else (0,)
        o = None if op >= 0.999 else 100 * op
        for m in ms:
            oa, ob = _BANDS[m, 0] * wA * lit, _BANDS[m, 0] * wB * lit
            ha, hb = _BANDS[m, 1] * wA * lit, _BANDS[m, 1] * wB * lit
            q0, q1 = p0 + oa, p1 + ob
            _d.poly(np.array([q0 - ha, q1 - hb, q1 + hb, q0 + ha]), closed=True, fill=cols[m], stroke=None, opacity=o)

    def _small(self, it, ax, ay, w, e, rpt, heavy, box):
        """A molecule small on screen: its sticks then its atoms, each colour one compound shape (two shades)."""
        G = it.G
        fog = float(self._fog(np.average(w)))
        fog = round(fog * 24) / 24  # neighbours share colours
        op = it.opacity * it.vis * float(np.min(self._near(e)))
        if op <= 0.004:
            return
        keys = [tuple(c) for c in G.base.astype(int).tolist()]
        groups: dict = {}
        if heavy > 1.0 and len(G.a):
            a, b = G.a, G.b
            hw = np.maximum(G.r1 * it.scale * (rpt[a] / np.maximum(G.ra1[a] * it.scale, 1e-9)),
                            0.25 * np.clip(G.r1 / (0.3 * _RB), 0.0, 1.0))  # a bond forming: from nothing
            p0 = np.stack([ax[a], ay[a]], 1)
            p1 = (p0 + np.stack([ax[b], ay[b]], 1)) / 2
            t = p1 - p0
            tl = np.linalg.norm(t, axis=1, keepdims=True)
            nrm = np.stack([-t[:, 1], t[:, 0]], 1) / np.maximum(tl, 1e-9)
            lat = (G.off * hw)[:, None] * nrm
            hwv = nrm * hw[:, None]
            Q = np.stack([p0 + lat - hwv, p1 + lat - hwv, p1 + lat + hwv, p0 + lat + hwv], 1)
            for q in np.flatnonzero((tl[:, 0] > 0.05) & (G.r1 > 0.02 * _RB)):
                groups.setdefault(("b", keys[a[q]]), []).append(Q[q])
            for (_, key), qs in groups.items():
                col = _hex(_fogged(_shade(np.array(key, float), 0.8)[None], fog, self.bg))[0]
                Qa = np.array(qs)
                _path(_quad_d(Qa), col, op, (*Qa.reshape(-1, 2).min(0), *Qa.reshape(-1, 2).max(0)))
        order = np.argsort(w)
        lay = [(1.0, 0.0, 0.55), (0.62, 0.18, 1.2)] if heavy > 1.0 else [(1.0, 0.0, 0.9)]
        for rad, sh, lv in lay:
            by: dict = {}
            for i in order:
                by.setdefault(keys[i], []).append(i)
            for key, idx in by.items():
                idx = np.array(idx)
                r = np.maximum(rpt[idx], 0.35) * rad
                cx = ax[idx] + rpt[idx] * sh * _LIGHT2D[0]
                cy = ay[idx] + rpt[idx] * sh * _LIGHT2D[1]
                col = _hex(_fogged(_shade(np.array(key, float), lv)[None], fog, self.bg))[0]
                _path(_disc_d(cx, cy, r), col, op, ((cx - r).min(), (cy - r).min(), (cx + r).max(), (cy + r).max()))

    def _stars(self, s: Stars, proj, box):
        ax, ay, w, kf, e = proj(s.points)
        ok = (e > self.near) & (ax > box[0] - 5) & (ax < box[2] + 5) & (ay > box[1] - 5) & (ay < box[3] + 5)
        if not ok.any():
            return
        r = np.clip(s.sizes * kf, 0.35, 2.4)
        fog = np.clip(self._fog(w), 0.0, 0.8)
        lv = np.round(fog * 4) / 4
        for c in range(len(s.palette)):
            for f in np.unique(lv):
                m = ok & (s.colors == c) & (lv == f)
                if m.any():
                    col = _hex(_fogged(s.palette[c][None], f, self.bg))[0]
                    x_, y_, r_ = ax[m], ay[m], r[m]
                    _path(_disc_d(x_, y_, r_), col, s.opacity, ((x_ - r_).min(), (y_ - r_).min(), (x_ + r_).max(),
                                                                (y_ + r_).max()))

    def _floor(self, f: Floor, proj, box):
        n = int(round(f.extent / f.step))
        ts = np.linspace(-f.extent, f.extent, 41)
        segs: dict = {}
        for j in range(-n, n + 1):
            c = j * f.step
            for P in (np.stack([f.center[0] + ts, np.full_like(ts, f.center[1] + c), np.full_like(ts, f.z)], 1),
                      np.stack([np.full_like(ts, f.center[0] + c), f.center[1] + ts, np.full_like(ts, f.z)], 1)):
                ax, ay, w, kf, e = proj(P)
                edge = 1 - np.clip((np.linalg.norm(P[:, :2] - f.center, axis=1) / f.extent - 0.55) / 0.45, 0, 1)
                a = (1 - self._fog(w) / max(self.haze, 1e-6)) * edge * self._near(e)
                for i in range(len(ts) - 1):
                    al = min(a[i], a[i + 1])
                    if al > 0.03 and e[i] > self.near and e[i + 1] > self.near:
                        segs.setdefault(round(al * 6) / 6, []).append(np.array([[ax[i], ay[i]], [ax[i + 1], ay[i + 1]]]))
        col = _hex(f.color[None])[0]
        for al, ps in segs.items():
            _d.multi(ps, stroke=col, width=0.5, fill=None, opacity=100 * al * f.opacity * 0.5)

    # -------------------------------------------------------- from an unfolding
    @classmethod
    def from_unfold(cls, U, W: float, H: float, x: float = 0.0, y: float = 0.0, **kw) -> tuple:
        """(world, eye): the molecules of ``U`` (a :meth:`Unfold.from_drawing <splinx.chem.Unfold.from_drawing>`,
        e.g. ``rxn.unfold()``) as items of a new world (``**kw`` as :class:`World`), and the orthographic eye that
        sees them in the panel (x, y, W, H) exactly as the unfolding's last frame draws them. ``world.items[i]``
        is ``U.parts[i]``'s molecule (``detail="full"``); each keeps the scale its drawing had (``item.scale``,
        relative to the first's)."""
        w = cls(**kw)
        cam = U.cam_end
        parts = getattr(U, "parts", None)
        if not parts:
            raise TypeError("from_unfold takes what Unfold.from_drawing / rxn.unfold() returns")
        ks = [p.scene(cam)[1] for p in parts]
        k = ks[0]
        eye = Eye((0.0, 0.0, 0.0), cam.az, cam.el, k, None, (0.0, 0.0))
        R, Up, _ = eye.axes
        cx, cy = x + W / 2, y + H / 2
        for p, kj in zip(parts, ks):
            P, _ = p.state(1.0, kj)
            G = p.G
            G3 = _Geom(p.molecule, None, "ball-and-stick", 1.0, "element", None)
            G3.base, G3.ra1 = G.base, G.ra1
            it = Item(p.molecule, G3, scale=kj / k, detail="full")
            it.coords = np.asarray(P, float)
            it.pivot = it.coords.mean(0)
            sx_, sy_ = p.C[0] + cam.shift[0], p.C[1] + cam.shift[1]
            it.at = ((sx_ - cx) / k) * R - ((sy_ - cy) / k) * Up
            w.items.append(it)
        return w, eye
