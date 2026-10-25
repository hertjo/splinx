"""Molecular surfaces and volumetric data: the van der Waals and solvent-accessible surfaces, the promolecular
electron density and its isosurfaces, and Gaussian .cube files (densities, orbitals)::

    s = chem.surface(m, "vdw")                      # smooth union of van der Waals spheres → Surface
    s = chem.surface(m, "sas", probe=1.4)           # where a probe sphere's centre can go
    s = chem.surface(m, "density", level=0.002)     # promolecular density, e/bohr³
    v = chem.cube("orbital.cube")                   # → Volume: v.grid (Å), v.molecule
    s = v.isosurface(0.05)                          # an orbital: + and − lobes, two parts

A :class:`Surface` is one or more closed meshes (``s.parts``: each a mesh and a sign: +1 / −1 for an orbital's
lobes, 0 for a molecular surface) with the molecule it belongs to; ``s.area()``, ``s.volume()``.

The van der Waals surface is not a union of hard spheres (which is faceted where spheres meet) but the level 1 of a
sum of Gaussian blobs, one per atom, each exactly 1 at its van der Waals radius: Σ exp(−κ (d² / R² − 1)) (Grant and
Pickup's Gaussian molecular surface; ``blob=κ``, larger is closer to hard spheres). Alone, an atom's surface is its
sphere; where atoms overlap the crevice is filled smoothly. The solvent-accessible surface is the same with every
radius grown by the probe's. The promolecular density is the sum of free atoms' spherical densities: each occupied
shell a Slater-type orbital with its exponent from Slater's rules (no bonding, no polarisation: a picture of where
the electrons are, good to ~10–20 % in the bonding regions, not a quantum-chemical density). Its 0.002 e/bohr³
isosurface lies close to the van der Waals surface.
"""
from __future__ import annotations

import math
import os

import numpy as np

from ..three.iso import Grid, Mesh, isosurface
from .structures import Molecule, _element

__all__ = ["Surface", "Volume", "cube", "density", "surface", "write_cube"]

BOHR = 0.529177210903  # Å
POSITIVE, NEGATIVE, SURFACE = "#1EAAF3", "#9C9AE8", "#1EAAF3"  # the palette's blue and lavender
_SYMBOLS = ["X", "H", "He", "Li", "Be", "B", "C", "N", "O", "F", "Ne", "Na", "Mg", "Al", "Si", "P", "S", "Cl", "Ar",
            "K", "Ca", "Sc", "Ti", "V", "Cr", "Mn", "Fe", "Co", "Ni", "Cu", "Zn", "Ga", "Ge", "As", "Se", "Br", "Kr",
            "Rb", "Sr", "Y", "Zr", "Nb", "Mo", "Tc", "Ru", "Rh", "Pd", "Ag", "Cd", "In", "Sn", "Sb", "Te", "I", "Xe"]
_Z = {s: z for z, s in enumerate(_SYMBOLS)}


class Part:
    """One closed piece of a :class:`Surface`: ``mesh`` and ``sign`` (+1 / −1 an orbital's lobe, 0 a molecular
    surface)."""

    def __init__(self, mesh: Mesh, sign: int = 0):
        self.mesh, self.sign = mesh, int(sign)
        self._lods: dict = {}
        self.area = mesh.area()

    def __repr__(self):
        return f"Part({len(self.mesh)} triangles, sign {self.sign:+d})"

    def lod(self, target: float) -> Mesh:
        """The mesh with about ``target`` triangles or more: the full mesh, or a coarser one made once and kept —
        cut again from every k-th sample of its field (closed like the full mesh), else decimated."""
        return self.level(self.level_for(target))

    def level_for(self, target: float) -> int:
        """Which level :meth:`lod` gives for ``target`` triangles: 1 the full mesh, k every k-th sample."""
        full = len(self.mesh)
        return int(np.clip(np.floor(np.sqrt(full / max(target, 1.0))), 1, 4)) if full >= 400 else 1

    def level(self, k: int) -> Mesh:
        """The mesh at level ``k`` (1: the full mesh), made once and kept."""
        if k <= 1:
            return self.mesh
        m = self._lods.get(k)
        if m is None:
            m = self._lods[k] = self._coarse(k)
        return m

    def _coarse(self, k: int) -> Mesh:
        m = self.mesh
        g = m.grid
        if g is None or m.level is None or min(g.shape) < 2 * k + 2:
            return m.decimate(max(len(m) // (k * k), 160))
        sub = Grid(g.values[::k, ::k, ::k], g.origin, g.spacing * k)
        c = isosurface(sub, m.level, inside="above" if m.sign > 0 else "below", smooth=2)
        if not len(c):
            return m
        lab = c.components()
        centre = m.V.mean(0)
        best = min(range(int(lab.max()) + 1),
                   key=lambda j: np.linalg.norm(c.V[c.F[lab == j]].reshape(-1, 3).mean(0) - centre))
        return c.subset(lab == best)


class Surface:
    """Closed meshes around (or of) a molecule: ``parts`` [:class:`Part`], ``molecule`` (or None), ``kind``
    ("vdw", "sas", "density", "orbital", "cube"), ``level``. ``s.mesh`` is the first part's mesh."""

    def __init__(self, parts, molecule: Molecule | None = None, kind: str = "", level: float | None = None):
        self.parts = [p if isinstance(p, Part) else Part(*p) for p in parts]
        self.molecule, self.kind, self.level = molecule, kind, level

    def __repr__(self):
        n = sum(len(p.mesh) for p in self.parts)
        return f"Surface({self.kind or 'mesh'}, {len(self.parts)} part(s), {n} triangles)"

    @property
    def mesh(self) -> Mesh:
        return self.parts[0].mesh

    def area(self, sign: int | None = None) -> float:
        """Total area (Å²) of the parts (of one ``sign``)."""
        return sum(p.mesh.area() for p in self.parts if sign is None or p.sign == sign)

    def volume(self, sign: int | None = None) -> float:
        """Total enclosed volume (Å³) of the parts (of one ``sign``)."""
        return sum(p.mesh.volume() for p in self.parts if sign is None or p.sign == sign)

    def draw(self, x: float, y: float, size: float, camera=None, molecule: bool = True, extent: float | None = None,
             background: str = "#08072A", **kw):
        """Draw the surface (with its molecule, ball and stick, ``molecule=True``) in the square (x, y, size, size)
        seen from ``camera`` (an ``sx.Camera``; default az -60°, el 20°), fitted at every angle (``extent``: the
        radius in Å the square shows). ``**kw``: as :meth:`World.add_surface <splinx.chem.World.add_surface>`
        (``colors``, ``opacity``, ``bands``, ``alpha``). Returns the world (``w.items``, ``w.surfaces``)."""
        from ..three.scene import Camera
        from .world import Eye, World

        cam = camera if camera is not None else Camera(-60, 20)
        P = np.vstack([p.mesh.V for p in self.parts] + ([self.molecule.coords] if self.molecule is not None else []))
        c = (P.min(0) + P.max(0)) / 2
        R = extent or float(np.linalg.norm(P - c, axis=1).max()) * 1.04
        w = World(background=background, fog=(1e6, 2e6))
        it = w.add(self.molecule, detail="full") if (molecule and self.molecule is not None) else None
        w.add_surface(self, follow=it, **kw)
        eye = Eye(tuple(c), cam.az, cam.el, size / (2 * R) * cam.zoom, None, tuple(cam.shift))
        w.draw(x, y, size, size, eye)
        return w


# ---------------------------------------------------------------- fields around a molecule
def _box(mol: Molecule, pad: float, spacing: float, max_points: int = 3_000_000) -> Grid:
    return Grid.around(mol.coords, None, pad=pad, spacing=spacing, max_points=max_points)


def _splat(g: Grid, centres, reach, fn):
    """Add fn(d², atom) for every atom into g.values within ``reach[atom]`` Å of its centre (a sub-box each)."""
    axes = g.axes()
    for a, (c, r) in enumerate(zip(np.asarray(centres, float), reach)):
        sl, d2 = [], 0.0
        for k in range(3):
            i0 = max(int(np.floor((c[k] - r - g.origin[k]) / g.spacing[k])), 0)
            i1 = min(int(np.ceil((c[k] + r - g.origin[k]) / g.spacing[k])) + 1, g.shape[k])
            if i1 <= i0:
                break
            sl.append(slice(i0, i1))
            x = axes[k][i0:i1] - c[k]
            d2 = d2 + (x**2).reshape([-1 if j == k else 1 for j in range(3)])
        else:
            g.values[tuple(sl)] += fn(d2, a)
    g._grad = None
    return g


def _blobs(mol: Molecule, radii, kappa: float, spacing: float, pad: float) -> Grid:
    """Σ exp(−κ (d² / R² − 1)): 1 at each lone atom's radius R."""
    R = np.asarray(radii, float)
    g = _box(mol, pad=pad, spacing=spacing)
    reach = R * np.sqrt(1 + 14.0 / kappa)  # beyond it a blob is below e⁻¹⁴
    return _splat(g, mol.coords, reach, lambda d2, a: np.exp(-kappa * (d2 / R[a] ** 2 - 1.0)))


def _slater_shells(z: int):
    """[(n*, ζ (1/bohr), electrons)] of the neutral atom Z by Slater's rules (to Z = 54)."""
    order = [(1, "s"), (2, "s"), (2, "p"), (3, "s"), (3, "p"), (4, "s"), (3, "d"), (4, "p"), (5, "s"), (4, "d"),
             (5, "p")]
    cap = {"s": 2, "p": 6, "d": 10}
    occ, left = {}, z
    for n, l in order:
        if left <= 0:
            break
        k = min(cap[l], left)
        occ[(n, l)] = k
        left -= k
    # Slater's groups: (1s) (2s,2p) (3s,3p) (3d) (4s,4p) (4d) (5s,5p)
    groups = [((1, "s"),), ((2, "s"), (2, "p")), ((3, "s"), (3, "p")), ((3, "d"),), ((4, "s"), (4, "p")),
              ((4, "d"),), ((5, "s"), (5, "p"))]
    count = [sum(occ.get(o, 0) for o in grp) for grp in groups]
    nstar = {1: 1.0, 2: 2.0, 3: 3.0, 4: 3.7, 5: 4.0}
    out = []
    for gi, grp in enumerate(groups):
        e = count[gi]
        if not e:
            continue
        n, l = grp[0]
        s = (e - 1) * (0.30 if n == 1 else 0.35)
        if l in ("s", "p"):
            for gj in range(gi):
                nj = groups[gj][0][0]
                s += count[gj] * (0.85 if nj == n - 1 else 1.0)
        else:
            s += sum(count[:gi])
        zeff = max(z - s, 0.5)
        ns = nstar[n]
        out.append((ns, zeff / ns, e))
    return out


def _atom_density(z: int):
    """ρ(r) (e/bohr³, r in bohr) of a free atom: Slater-type shells, spherically averaged."""
    shells = _slater_shells(z)

    def rho(r):
        out = 0.0
        for ns, zeta, e in shells:
            norm2 = (2 * zeta) ** (2 * ns + 1) / math.gamma(2 * ns + 1)
            out = out + e * norm2 * r ** (2 * ns - 2) * np.exp(-2 * zeta * r) / (4 * np.pi)
        return out

    return rho


def density(mol: Molecule, spacing: float = 0.3, pad: float = 4.0) -> Grid:
    """The promolecular electron density (e/bohr³) on a grid (Å) around ``mol``: free atoms' Slater-type shells
    summed (see the module)."""
    g = _box(mol, pad=pad, spacing=spacing)
    zs = [_Z.get(e, 6) for e in mol.elements]
    fns = {z: _atom_density(z) for z in set(zs)}
    reach = np.full(len(zs), pad + 2.0)
    return _splat(g, mol.coords, reach, lambda d2, a: fns[zs[a]](np.sqrt(d2) / BOHR))


def surface(mol: Molecule, kind: str = "vdw", probe: float = 1.4, level: float | None = None,
            resolution: float = 0.3, blob: float = 5.0, smooth: int = 4) -> Surface:
    """The molecular surface of ``mol``: ``kind`` "vdw" (van der Waals: smooth Gaussian blobs at matched level 1),
    "sas" (solvent accessible: radii + ``probe`` Å) or "density" (promolecular density at ``level`` e/bohr³, default
    0.002). ``resolution``: grid spacing (Å); ``blob``: κ of the Gaussian blobs (larger: closer to hard spheres);
    ``smooth``: mesh smoothing iterations. → :class:`Surface` (one part per closed piece)."""
    if kind not in ("vdw", "sas", "density"):
        raise ValueError(f'kind must be "vdw", "sas" or "density", not {kind!r}')
    if not len(mol):
        raise ValueError("an empty molecule has no surface")
    if kind == "density":
        lev = 0.002 if level is None else float(level)
        g = density(mol, spacing=resolution, pad=3.5)
        # marched as log ρ: nearly linear in the distance, so the grid's interpolation puts the level right
        g = Grid(np.log(np.maximum(g.values, 1e-30)), g.origin, g.spacing)
        m = isosurface(g, np.log(lev), inside="above", smooth=smooth)
    else:
        R = np.array([_element(e)[1] for e in mol.elements]) + (probe if kind == "sas" else 0.0)
        lev = 1.0 if level is None else float(level)
        # κ in units of each radius: the probe's larger spheres get a larger κ, so crevices fill as much in Å
        k = float(blob) * (float(R.mean()) / float(np.mean([_element(e)[1] for e in mol.elements])))
        g = _blobs(mol, R, k, resolution, pad=float(R.max()) + 2 * resolution)
        # marched as sqrt(1 − ln(Σ) / κ): exactly d / R for a lone atom (linear in the distance), level 1 ⇔ Σ = 1
        d = np.sqrt(np.maximum(1.0 - np.log(np.maximum(g.values, 1e-300)) / k, 0.0))
        m = isosurface(Grid(d, g.origin, g.spacing), np.sqrt(max(1.0 - np.log(lev) / k, 0.0)),
                       inside="below", smooth=smooth)
    return Surface(_pieces(m, 0), mol, kind, lev)


def _pieces(m: Mesh, sign: int) -> list:
    if not len(m):
        return []
    c = m.components()
    return [Part(m.subset(c == k), sign) for k in range(int(c.max()) + 1)]


# ---------------------------------------------------------------- volumetric data: Gaussian cube files
class Volume:
    """A scalar field on a grid with its molecule: ``grid`` (a :class:`~splinx.Grid`, coordinates in Å; values as
    the file gives them, e.g. e/bohr³ or an orbital's amplitude in bohr^-3/2), ``molecule``, ``comment``."""

    def __init__(self, grid: Grid, molecule: Molecule | None = None, comment: str = ""):
        self.grid, self.molecule, self.comment = grid, molecule, comment

    def __repr__(self):
        return f"Volume({self.grid!r}, {len(self.molecule) if self.molecule else 0} atoms)"

    @property
    def values(self) -> np.ndarray:
        return self.grid.values

    def isosurface(self, level: float, signs: str = "auto", smooth: int = 4) -> Surface:
        """The surface at ``level``: for a field with both signs (an orbital; ``signs="both"``) the + lobes at
        +level and the − lobes at −level (parts with sign ±1), else (``"positive"``) one surface at level."""
        v = self.grid.values
        both = signs == "both" or (signs == "auto" and v.min() < -abs(level) < 0 < abs(level) < v.max())
        lev = abs(float(level)) if both else float(level)
        parts = _pieces(isosurface(self.grid, lev, inside="above", smooth=smooth), 1 if both else 0)
        if both:
            parts += _pieces(isosurface(self.grid, -lev, inside="below", smooth=smooth), -1)
        return Surface(parts, self.molecule, "orbital" if both else "cube", lev)

    def enclosing(self, fraction: float = 0.9, kind: str = "orbital") -> float:
        """The level whose isosurface encloses ``fraction`` of the field: of ∫ψ² for an orbital (the level of
        |ψ|), of ∫ρ for a ``kind="density"``."""
        v = self.grid.values
        return _enclosing(np.abs(v), v**2, fraction) if kind == "orbital" else _enclosing(v, v, fraction)


def _enclosing(key, weight, fraction):
    k = key.ravel()
    w = np.clip(weight.ravel(), 0, None)
    o = np.argsort(-k)
    c = np.cumsum(w[o])
    if c[-1] <= 0:
        return 0.0
    i = int(np.searchsorted(c, fraction * c[-1]))
    return float(k[o[min(i, len(o) - 1)]])


def cube(path: str) -> Volume:
    """Read a Gaussian .cube file: the grid (in Å; the file's bohr, or Å when its voxel counts are negative), its
    atoms as a molecule and its first data set (the first orbital of a multi-orbital file). Axes must be along
    x, y and z."""
    with open(os.path.expanduser(path)) as fh:
        lines = fh.read().splitlines()
    comment = (lines[0].strip() + " " + lines[1].strip()).strip()
    t = lines[2].split()
    natoms = int(t[0])
    origin = np.array([float(x) for x in t[1:4]])
    nval = int(t[4]) if len(t) > 4 else 1
    n, axes = [], []
    for k in range(3):
        a = lines[3 + k].split()
        n.append(int(a[0]))
        axes.append([float(x) for x in a[1:4]])
    A = np.array(axes)
    if np.abs(A - np.diag(np.diag(A))).max() > 1e-6 * max(np.abs(A).max(), 1e-12):
        raise ValueError("chem.cube reads grids along x, y and z only (this file's axes are skewed)")
    unit = BOHR if n[0] > 0 else 1.0
    n = [abs(x) for x in n]
    els, P = [], []
    for i in range(abs(natoms)):
        a = lines[6 + i].split()
        els.append(_SYMBOLS[int(a[0])] if 0 < int(a[0]) < len(_SYMBOLS) else "X")
        P.append([float(x) for x in a[2:5]])
    at = 6 + abs(natoms)
    nsets = 1
    if natoms < 0:  # a line of data-set ids (orbital numbers) follows the atoms
        ids = lines[at].split()
        nsets = int(ids[0])
        at += 1
    nsets = max(nsets, nval)
    vals = np.array(" ".join(lines[at:]).split(), float)
    need = n[0] * n[1] * n[2] * nsets
    if len(vals) < need:
        raise ValueError(f"{path}: {len(vals)} values, the header promises {need}")
    vals = vals[:need].reshape(n[0], n[1], n[2], nsets)[..., 0]
    g = Grid(vals, origin * unit, np.diag(A) * unit)
    mol = Molecule(els, np.array(P).reshape(-1, 3) * unit, name=os.path.basename(path)) if els else None
    return Volume(g, mol, comment)


def write_cube(path: str, grid: Grid, molecule: Molecule | None = None, comment: str = "splinx") -> str:
    """Write ``grid`` (Å) and ``molecule`` as a Gaussian .cube file (bohr); returns the path."""
    els = molecule.elements if molecule is not None else []
    P = molecule.coords / BOHR if molecule is not None else np.zeros((0, 3))
    o = grid.origin / BOHR
    h = grid.spacing / BOHR
    nx, ny, nz = grid.shape
    out = [comment[:80], "written by splinx", f"{len(els):5d} {o[0]:12.6f} {o[1]:12.6f} {o[2]:12.6f}"]
    for k, nk in enumerate((nx, ny, nz)):
        v = [0.0, 0.0, 0.0]
        v[k] = h[k]
        out.append(f"{nk:5d} {v[0]:12.6f} {v[1]:12.6f} {v[2]:12.6f}")
    for e, p in zip(els, P):
        z = _Z.get(e, 0)
        out.append(f"{z:5d} {float(z):12.6f} {p[0]:12.6f} {p[1]:12.6f} {p[2]:12.6f}")
    v = grid.values.reshape(nx * ny, nz)
    for row in v:
        for i in range(0, nz, 6):
            out.append(" ".join(f"{x:12.5E}" for x in row[i:i + 6]))
    with open(os.path.expanduser(path), "w") as fh:
        fh.write("\n".join(out) + "\n")
    return path
