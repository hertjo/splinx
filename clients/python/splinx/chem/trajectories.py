r"""Molecular trajectories, many frames of one molecule played smoothly as an animation.

A trajectory is a molecular dynamics run, a scan, a set of conformers or a vibration: the same atoms in many
positions. It is read from a multi-frame XYZ, a multi-model PDB, a multi-conformer SDF or an MD file (DCD, XTC,
TRR, with a topology: see :mod:`~splinx.chem.mdfiles`), or given as molecules or an array, and played smoothly as
a function of $u \in [0, 1]$. Use it to show motion in a figure or a video, alone or inside a :class:`World`;
proteins and folding runs build on the same frames::

    tr = chem.trajectory("butane.xyz", align=True, smooth=1.5)   # Kabsch onto frame 0, Gaussian over 1.5 frames
    tr.frame(10)                 # frame 10 as a Molecule (the bonds of frame 0)
    tr.positions(0.37)           # (n, 3) Å between frames: a cubic through every frame (interp="linear": straight)
    tr.place(20, 20, 300, camera=sx.Camera(-60, 20))
    sx.play(tr, duration=8)      # linear in time unless tr.ease is set
    w.add(tr, period=8)          # in a chem.World: plays over and over (World.add_trajectory)

Bonds are perceived once, from frame 0 (atoms closer than the sum of their covalent radii plus 0.4 Å, as for
molecules), or come
from the file (an SDF's bonds and orders, a PDB's CONECT records): the bond graph is the same in every frame, so a
trajectory shows motion, not chemistry (no bonds break or form). The framing (centre and extent) is fixed over all
frames, so the picture neither jumps nor breathes. ``align`` turns every frame rigidly onto frame 0 (Kabsch, over
the heavy atoms; "all": every atom; a list of atom indices: those held still), removing the tumbling and drift of a
free molecule; ``smooth`` (a Gaussian's $\sigma$ in frames, after the alignment) removes the fastest jitter, for
example bond vibrations that a coarsely saved MD trajectory aliases. ``loop=True``: the last frame runs back into the first (a vibration, a periodic scan).
"""
from __future__ import annotations

import os

import numpy as np

from ..anim.timeline import Animation, _Entry, _find
from .render import HIGHLIGHT, _Geom, _label_set, _line_width, _render, _rgb, _scene
from .structures import Molecule, _symbol, _text, infer_bonds

__all__ = ["Trajectory", "trajectory"]


# ---------------------------------------------------------------- readers: (elements, frames (F, n, 3), extras)
def _xyz_frames(text: str):
    lines = text.splitlines()
    els0, frames, comments, k = None, [], [], 0
    while k < len(lines):
        if not lines[k].strip():
            k += 1
            continue
        try:
            n = int(lines[k].split()[0])
        except ValueError:
            raise ValueError(f"XYZ line {k + 1}: expected an atom count, got {lines[k]!r}") from None
        rows = lines[k + 2:k + 2 + n]
        if len(rows) < n:
            raise ValueError(f"XYZ frame {len(frames)} at line {k + 1}: {n} atoms announced, the file ends early")
        toks = [r.split() for r in rows]
        if any(len(t) < 4 for t in toks):
            bad = next(i for i, t in enumerate(toks) if len(t) < 4)
            raise ValueError(f"XYZ line {k + 3 + bad}: expected 'element x y z', got {rows[bad]!r}")
        els = [_symbol(t[0]) for t in toks]
        if els0 is None:
            els0 = els
        elif els != els0:
            raise ValueError(f"XYZ frame {len(frames)} (line {k + 1}) has other atoms than frame 0: a trajectory "
                             "keeps the same atoms in the same order")
        frames.append(np.array([t[1:4] for t in toks], float))
        comments.append(lines[k + 1].strip())
        k += 2 + n
    if not frames:
        raise ValueError("no XYZ frames found")
    return els0, np.stack(frames), dict(comments=comments)


def _pdb_frames(text: str):
    models, cur, els0, serial, pairs = [], [], None, {}, set()
    for ln in text.splitlines():
        rec = ln[:6].strip()
        if rec == "MODEL":
            cur = []
        elif rec in ("ATOM", "HETATM"):
            if not models:  # the first model names the atoms
                sym = ln[76:78].strip() or "".join(c for c in ln[12:16] if c.isalpha())[:1]
                serial[int(ln[6:11])] = len(cur)
                els0 = (els0 or []) + [_symbol(sym)]
            cur.append([float(ln[30:38]), float(ln[38:46]), float(ln[46:54])])
        elif rec == "ENDMDL" or (rec == "END" and cur):
            if cur:
                models.append(cur)
            cur = []
        elif rec == "CONECT":
            nums = [int(ln[i:i + 5]) for i in range(6, len(ln.rstrip()), 5) if ln[i:i + 5].strip()]
            for o in nums[1:]:
                pairs.add(tuple(sorted((nums[0], o))))
    if cur:
        models.append(cur)
    if not models:
        raise ValueError("no ATOM / HETATM records found")
    n = len(models[0])
    for m, c in enumerate(models):
        if len(c) != n:
            raise ValueError(f"PDB model {m + 1} has {len(c)} atoms, model 1 has {n}")
    bonds = [(serial[a], serial[b]) for a, b in sorted(pairs) if a in serial and b in serial] if pairs else None
    return els0, np.array(models, float), dict(bonds=bonds)


def _from_molecules(mols):
    mols = list(mols)
    if not mols or not all(isinstance(m, Molecule) for m in mols):
        raise TypeError("trajectory takes a path, XYZ / PDB / SDF text, a list of Molecules or (elements, frames)")
    els = mols[0].elements
    for i, m in enumerate(mols):
        if m.elements != els:
            raise ValueError(f"molecule {i} has other atoms than molecule 0: a trajectory keeps the same atoms in "
                             "the same order")
    m0 = mols[0]
    extra = dict(name=m0.name, comments=[m.comment for m in mols])
    if m0._bonds is not None:
        extra.update(bonds=m0.bonds, orders=m0.orders)
    return els, np.stack([m.coords for m in mols]), extra


def _read(source):
    if isinstance(source, (list, tuple)) and source and isinstance(source[0], Molecule):
        return _from_molecules(source)
    if isinstance(source, Molecule):
        return _from_molecules([source])
    if not isinstance(source, str):
        raise TypeError("trajectory takes a path, XYZ / PDB / SDF text, a list of Molecules or (elements, frames)")
    kind = None
    if "\n" not in source and os.path.exists(source):
        ext = os.path.splitext(source)[1].lower()
        kind = {".pdb": "pdb", ".ent": "pdb", ".sdf": "sdf", ".sd": "sdf", ".mol": "sdf", ".xyz": "xyz"}.get(ext)
        name = os.path.splitext(os.path.basename(source))[0]
    else:
        name = ""
    text = _text(source)
    if kind is None:
        head = text.lstrip()[:6]
        kind = "pdb" if head.startswith(("ATOM", "HETATM", "MODEL", "HEADER", "TITLE", "CRYST1", "REMARK")) else \
            "sdf" if "V2000" in text[:4000] else "xyz"
    if kind == "pdb":
        els, X, extra = _pdb_frames(text)
    elif kind == "sdf":
        from .structures import read_sdf
        recs = read_sdf(text)
        els, X, extra = _from_molecules(recs if isinstance(recs, list) else [recs])
    else:
        els, X, extra = _xyz_frames(text)
    extra.setdefault("name", name)
    if not extra["name"]:
        extra["name"] = name
    return els, X, extra


# ---------------------------------------------------------------- processing
def _align(X: np.ndarray, use: np.ndarray) -> np.ndarray:
    """Every frame turned and moved rigidly (never mirrored) onto frame 0 over the atoms ``use`` (a batch Kabsch)."""
    A = X[:, use]
    ca = A.mean(1, keepdims=True)
    B = A[0] - A[0].mean(0)
    H = np.einsum("fni,nj->fij", A - ca, B)
    U, _, Vt = np.linalg.svd(H)
    d = np.sign(np.linalg.det(np.einsum("fji,fkj->fik", Vt, U)))
    d[d == 0] = 1.0
    D = np.zeros((len(X), 3, 3))
    D[:, 0, 0] = D[:, 1, 1] = 1.0
    D[:, 2, 2] = d
    R = np.einsum("fji,fjk,flk->fil", Vt, D, U)  # Vt.T @ D @ U.T
    return np.einsum("fni,fji->fnj", X - ca, R) + A[0].mean(0)


def _gauss(X: np.ndarray, sigma: float, loop: bool) -> np.ndarray:
    r"""X (F, …) smoothed along the frames by a Gaussian of $\sigma$ = ``sigma`` frames (wrapped when it loops)."""
    F = len(X)
    if sigma <= 0 or F < 3:
        return X
    r = int(np.ceil(3 * sigma))
    k = np.arange(-r, r + 1)
    w = np.exp(-0.5 * (k / sigma) ** 2)
    w /= w.sum()
    idx = np.arange(F)[:, None] + k[None]
    if loop:
        return np.einsum("k,fk...->f...", w, X[idx % F])
    # beyond the ends the motion continues point-reflected through the first and last frames (2 X0 - X[k]), so a
    # steady motion stays exactly as it is and the ends are not pulled inwards
    lo, hi = idx < 0, idx > F - 1
    m = np.clip(np.where(lo, -idx, np.where(hi, 2 * (F - 1) - idx, idx)), 0, F - 1)
    Y = X[m]
    Y[lo] = 2 * X[0] - Y[lo]
    Y[hi] = 2 * X[F - 1] - Y[hi]
    return np.einsum("k,fk...->f...", w, Y)


class Trajectory(Animation):
    """Frames of one molecule with fixed bonds, played smoothly and drawn where it was placed.

    See the module. ``elements``; ``frames`` (F, n, 3) Å after ``align`` / ``smooth`` (``raw``: as read);
    ``bonds`` / ``orders`` (frame 0's); ``molecule`` (frame 0 as a Molecule); ``comments`` (one per frame, for
    example an XYZ file's); ``len(tr)`` frames. ``interp``: "cubic" (Catmull–Rom: through every frame with
    a continuous velocity) or "linear"; ``loop``: the last frame runs back into the first.

    Played (``sx.play(tr, duration=…)``) it draws itself where :meth:`place` put it (default: the square (20, 20,
    300)), from the first frame to the last, linearly in time (``tr.ease``: its own easing, default "linear");
    ``tr.first`` / ``tr.last`` draw the end frames (add ``tr.first`` to hold the start; the last stays after)."""

    def __init__(self, elements, frames, bonds=None, orders=None, name: str = "", comments=None, align=False,
                 smooth: float = 0.0, loop: bool = False, interp: str = "cubic", ease="linear"):
        X = np.asarray(frames, float)
        if X.ndim == 2:
            X = X[None]
        self.elements = [str(e) for e in elements]
        if X.ndim != 3 or X.shape[2] != 3 or X.shape[1] != len(self.elements) or not len(X):
            raise ValueError(f"frames must be (F, {len(self.elements)}, 3), got {X.shape}")
        if interp not in ("cubic", "linear"):
            raise ValueError(f'interp is "cubic" or "linear", not {interp!r}')
        heavy = np.array([e != "H" for e in self.elements], bool)
        if isinstance(align, str) or align is None or isinstance(align, (bool, np.bool_)):
            if align not in (False, True, "heavy", "all", None):
                raise ValueError(f'align is False, True ("heavy"), "all" or atom indices, not {align!r}')
            use = None if not align else \
                heavy if (align != "all" and heavy.sum() >= 3) else np.ones(len(heavy), bool)
        else:  # the atoms to superimpose: a part held still while the rest moves (a torsion about a fixed bond)
            idx = np.asarray(align, int).reshape(-1)
            if len(idx) < 3 or idx.min() < 0 or idx.max() >= len(heavy):
                raise ValueError(f"align on atom indices needs at least 3 atoms of the {len(heavy)}, got {align!r}")
            use = np.zeros(len(heavy), bool)
            use[idx] = True
        self.raw = X.copy()
        self.name, self.loop, self.interp, self.ease = name, bool(loop), interp, ease
        self.align, self.smooth = (align if align is not None else False), float(smooth)
        self.comments = list(comments) if comments is not None else [""] * len(X)
        if use is not None and len(X) > 1 and len(self.elements) >= 3:
            X = _align(X, use)
        X = _gauss(X, self.smooth, self.loop)
        self.frames = np.ascontiguousarray(X)
        if bonds is None:
            b = infer_bonds(self.elements, self.frames[0])
            o = np.ones(len(b), int)
        else:
            b = np.asarray(bonds, int).reshape(-1, 2)
            o = np.ones(len(b), int) if orders is None else np.asarray(orders, int).reshape(-1)
        self.molecule = Molecule(self.elements, self.frames[0], b, o, name=name)
        self.bonds, self.orders = self.molecule.bonds, self.molecule.orders
        lo, hi = self.frames.min((0, 1)), self.frames.max((0, 1))
        self.center = (lo + hi) / 2  # of every frame: the framing stays put
        self._spot = None
        self.first = lambda: self.show(0.0)
        self.last = lambda: self.show(1.0)

    def __len__(self):
        return len(self.frames)

    def __repr__(self):
        return f"Trajectory({self.name or self.molecule.formula()!r}, {len(self)} frames, {len(self.elements)} atoms)"

    @property
    def label(self) -> str:
        return "Trajectory"

    # -------------------------------------------------------- frames and in between
    def u(self, i: float) -> float:
        """The value of u at which frame i is shown exactly."""
        F = len(self)
        return float(i) / F if self.loop else (float(i) / (F - 1) if F > 1 else 0.0)

    def frame(self, i: int) -> Molecule:
        """Frame i as a Molecule (frame 0's bonds)."""
        return Molecule(self.elements, self.frames[int(i)].copy(), self.bonds, self.orders,
                        name=f"{self.name or 'trajectory'} frame {int(i)}", comment=self.comments[int(i)])

    def positions(self, u: float) -> np.ndarray:
        """(n, 3) Å at u: frame i at u = :meth:`u` (i), smoothly in between."""
        X, F = self.frames, len(self.frames)
        if F == 1:
            return X[0].copy()
        u = float(u)
        s = (u % 1.0) * F if self.loop else min(max(u, 0.0), 1.0) * (F - 1)
        i = int(np.floor(s))
        f = s - i
        if not self.loop and i >= F - 1:
            return X[F - 1].copy()
        if self.loop:
            i0, i1, i2, i3 = (i - 1) % F, i % F, (i + 1) % F, (i + 2) % F
        else:
            i0, i1, i2, i3 = max(i - 1, 0), i, min(i + 1, F - 1), min(i + 2, F - 1)
        if f < 1e-12:
            return X[i1].copy()
        if self.interp == "linear":
            return X[i1] + (X[i2] - X[i1]) * f
        P0, P1, P2, P3 = X[i0], X[i1], X[i2], X[i3]
        return 0.5 * (2 * P1 + (P2 - P0) * f + (2 * P0 - 5 * P1 + 4 * P2 - P3) * f * f
                      + (3 * (P1 - P2) + P3 - P0) * f * f * f)

    def at(self, u: float) -> Molecule:
        """The molecule at u (frame 0's bonds)."""
        return Molecule(self.elements, self.positions(u), self.bonds, self.orders, name=self.name)

    def extent(self, pad: float = 0.0) -> float:
        """The radius (Å) about :attr:`center` that holds every atom of every frame (plus ``pad``)."""
        return float(np.linalg.norm(self.frames - self.center, axis=2).max() + pad)

    # -------------------------------------------------------- drawing
    def place(self, x: float, y: float, size: float, style: str = "ball-and-stick", camera=None, color="element",
              scale: float = 1.0, highlight=None, highlight_color: str = HIGHLIGHT, labels=None,
              label_size: float | None = None, extent: float | None = None, center=None, res: float = 3.0):
        """Where it is drawn: the square (x, y, size), ``style`` as :func:`chem.draw <splinx.chem.draw>` (3D
        styles), ``camera`` an ``sx.Camera`` or a function of u giving one (a slow orbit while it plays); the
        framing is every frame's (``extent`` Å about ``center``: fix them yourself to match other pictures).
        Returns the trajectory."""
        from ..three.scene import Camera

        if style not in ("ball-and-stick", "spacefill", "sticks", "wireframe"):
            raise ValueError(f'a trajectory is drawn "ball-and-stick", "spacefill", "sticks" or "wireframe", '
                             f'not {style!r}')
        from .. import draw as _d
        G = _Geom(self.molecule, None, style, scale, color, None)
        pad = max(float(G.ra1.max()), 0.3) if len(self.elements) else 0.3
        c = self.center if center is None else np.asarray(center, float)
        R = extent or float(np.linalg.norm(self.frames - c, axis=2).max() + pad)
        hl = np.zeros(len(self.elements), bool)
        if highlight is not None:
            hl[np.asarray(highlight, int).reshape(-1)] = True
        opts = dict(ink=_rgb([_d.INK])[0], lsize=label_size or float(np.clip(size / 30, 5.5, 11)),
                    w0=_line_width(size), hl=hl, hcol=highlight_color, labs=_label_set(self.molecule, labels))
        self._spot = dict(x=x, y=y, size=size, G=G, c=c, R=R, res=res, opts=opts,
                          camera=camera if camera is not None else Camera(-60, 20))
        return self

    def show(self, u: float, camera=None):
        """Draw it at u where :meth:`place` put it; ``camera`` overrides the placement's. Returns the Scene3D."""
        if self._spot is None:
            self.place(20, 20, 300)
        p = self._spot
        cam = camera if camera is not None else p["camera"]
        if callable(cam):
            cam = cam(float(u))
        G = p["G"]
        G.P3 = G.P2 = self.positions(u)
        S, k = _scene(p["x"], p["y"], p["size"], cam, p["c"], p["R"], p["res"])
        _render(S, G, 1.0, k, **p["opts"])
        return S

    def bind(self, screen):
        on = [e for e in (_find(screen, self.first), _find(screen, self.last)) if e is not None]
        return on, on, [_Entry(self.last)]

    def draw(self, u):
        self.show(u)


def _md_source(source, topology, stride, select, start, stop):
    """(elements, frames, extra) of an MD trajectory file (DCD / XTC / TRR) with its topology."""
    from .mdfiles import TrajectoryFile, load_topology, open_trajectory
    tf = source if isinstance(source, TrajectoryFile) else open_trajectory(source)
    if topology is None:
        raise ValueError(f"{os.path.basename(tf.path)} holds coordinates only: give topology= (a PDB, mmCIF or "
                         "GRO file of the same atoms)")
    p, keep = load_topology(topology, tf.natoms)
    use = np.arange(len(p.coords)) if select is None else p.select(select)
    X = tf.frames(start, stop, stride, atoms=keep[use])
    name = os.path.splitext(os.path.basename(tf.path))[0]
    els = [p.elements[i] for i in use.tolist()]
    # bonds from the topology's coordinates (a sensible structure), not from a frame that may be far from one
    return els, X, dict(name=name, bonds=infer_bonds(els, p.coords[use]))


def trajectory(source, elements=None, bonds=None, orders=None, align=False, smooth: float = 0.0,
               loop: bool = False, interp: str = "cubic", name: str | None = None, topology=None,
               stride: int = 1, select: str | None = None, start: int = 0, stop: int | None = None) -> Trajectory:
    r"""Reads or builds a :class:`Trajectory` from a file, its text, a list of molecules or an array of frames.

    ``source`` is a path or the text of a multi-frame XYZ, a multi-model PDB (MODEL / ENDMDL; CONECT bonds) or a
    multi-record SDF (its bonds and orders), a list of Molecules with the same atoms, or an array (F, n, 3) of
    frames with ``elements``. It may also be an MD trajectory file (DCD, XTC, TRR: :mod:`~splinx.chem.mdfiles`)
    with its ``topology`` (a PDB / mmCIF / GRO path, a PDB ID or a :class:`~splinx.chem.Protein` of the same
    atoms), read from frame ``start`` to ``stop`` every ``stride`` frames, only the atoms ``select`` (a
    :meth:`Protein.select <splinx.chem.Protein.select>` query, for example ``"protein and not element H"``).

    ``bonds`` / ``orders`` replace the perceived ones; ``align`` (True / "heavy", "all" or atom indices, at least
    3): every frame turned onto frame 0 (Kabsch) over those atoms; ``smooth``: Gaussian $\sigma$ in frames;
    ``loop``: the last frame runs back into the first; ``interp``: "cubic" or "linear". See the module."""
    from .mdfiles import FORMATS, TrajectoryFile
    if isinstance(source, TrajectoryFile) or (isinstance(source, (str, os.PathLike)) and "\n" not in str(source)
                                              and os.path.splitext(str(source))[1].lower() in FORMATS):
        els, X, extra = _md_source(source, topology, stride, select, start, stop)
        return Trajectory(els, X, extra["bonds"] if bonds is None else bonds, orders, name=name if name is not None else extra["name"], align=align,
                          smooth=smooth, loop=loop, interp=interp)
    if isinstance(source, Trajectory):
        els, X = source.elements, source.raw
        extra = dict(name=source.name, comments=source.comments, bonds=source.bonds, orders=source.orders)
    elif elements is not None:
        els, X, extra = list(elements), np.asarray(source, float), {}
    elif isinstance(source, tuple) and len(source) == 2 and not isinstance(source[0], Molecule):
        els, X, extra = list(source[0]), np.asarray(source[1], float), {}
    else:
        els, X, extra = _read(source)
    if bonds is None:
        bonds = extra.get("bonds")
        orders = extra.get("orders") if orders is None else orders
    return Trajectory(els, X, bonds, orders, name=name if name is not None else extra.get("name", ""),
                      comments=extra.get("comments"), align=align, smooth=smooth, loop=loop, interp=interp)
