r"""Hydrogen-like atomic orbitals and Hückel $\pi$ molecular orbitals, computed as fields on a grid.

This module turns orbitals into volumes whose isosurfaces are the familiar lobes, so that a lecture or a paper
figure can show an atomic orbital or the frontier orbitals of a conjugated molecule next to its structure. The
fields are :class:`~splinx.chem.Volume` objects from the surfaces module, drawn with the same 3D renderer as
the molecules; positive lobes are drawn in #1EAAF3 and negative lobes in #9C9AE8::

    o = chem.orbital("3d_xy")                       # or chem.orbital(3, 2, -2), Z=1
    o.surface()                                     # both lobes at the level enclosing 90 % of the density
    h = chem.huckel(chem.molecule("butadiene"))     # the pi system: h.mos (lowest energy first), h.homo, h.lumo
    h.homo.x, h.homo.energy                         # the energy coefficient x and the energy as text
    h.lumo.surface()                                # its lobes: the 2p_z orbitals summed with its coefficients

Hydrogen-like orbitals are exact: real spherical harmonics times the radial functions with generalised Laguerre
polynomials, in bohr scaled by $Z$ and given in Å.

Hückel theory is the simplest model of a planar conjugated $\pi$ system. It takes one 2p orbital per $\pi$ atom,
perpendicular to the plane, with no overlap between them (the overlap matrix is the identity), the Coulomb
integral $\alpha$ on every carbon and the resonance integral $\beta$ between bonded neighbours only, and nothing
else. The orbital energies are

$$ E = \alpha + x\beta, $$

with $x$ the eigenvalues of the connectivity matrix (for benzene $x = \pm 2, \pm 1, \pm 1$). Since $\beta < 0$, a
larger $x$ means a lower energy.

Heteroatoms use the textbook parameters of Van-Catledge and Streitwieser, $\alpha_X = \alpha + h\beta$ and
$\beta_{CX} = k\beta$: carbonyl O $h = 1$, $k = 1$; ether or ring O (two $\pi$ electrons) $h = 2$, $k = 0.8$;
pyridine-like N $h = 0.5$, $k = 1$; pyrrole-like N (two $\pi$ electrons) $h = 1.5$, $k = 0.8$. For maleic anhydride
this gives the C=C and both C=O with the ring O between them: a reasonable picture of its LUMO (large on the C=C
carbons, the alkene's $\pi^*$ mixed with the carbonyls'), not a calculation.

The orbital pictures put a Slater 2p orbital (with the Slater's-rules exponent) on each $\pi$ atom, along the local
normal of the $\pi$ system, and add them with the Hückel coefficients $c_i$:

$$ \psi = \sum_i c_i \, \phi_{2p}(i). $$
"""
from __future__ import annotations

import math
import re

import numpy as np

from ..three.iso import Grid
from .structures import Molecule
from .surfaces import _SYMBOLS, BOHR, Surface, Volume, _Z, _slater_shells

__all__ = ["AtomicOrbital", "Huckel", "MolecularOrbital", "huckel", "orbital"]


# ---------------------------------------------------------------- hydrogen-like atomic orbitals
_L = {"s": 0, "p": 1, "d": 2, "f": 3}
_REAL = {  # name → (l, m) of the real harmonics (no Condon–Shortley phase: p_x is positive along +x)
    "s": (0, 0), "p_z": (1, 0), "p_x": (1, 1), "p_y": (1, -1),
    "d_z2": (2, 0), "d_xz": (2, 1), "d_yz": (2, -1), "d_x2-y2": (2, 2), "d_xy": (2, -2),
    "f_z3": (3, 0), "f_xz2": (3, 1), "f_yz2": (3, -1), "f_z(x2-y2)": (3, 2), "f_xyz": (3, -2),
    "f_x(x2-3y2)": (3, 3), "f_y(3x2-y2)": (3, -3),
}


def _parse(name: str):
    s = name.strip().lower().replace(" ", "").replace("²", "2").replace("³", "3")
    mt = re.fullmatch(r"(\d+)([spdf])_?(.*)", s)
    if not mt:
        raise ValueError(f"not an orbital name: {name!r} (e.g. '2p_z', '3d_xy', '3d_z2')")
    n, l, rest = int(mt.group(1)), mt.group(2), mt.group(3)
    key = l if not rest else f"{l}_{rest}"
    if key not in _REAL:
        raise ValueError(f"unknown orbital {name!r}; known: " + ", ".join(sorted(_REAL)))
    return (n,) + _REAL[key]


def _laguerre(k: int, a: float, x):
    """The generalised Laguerre polynomial $L_k^{a}(x)$."""
    if k == 0:
        return np.ones_like(x)
    l0, l1 = np.ones_like(x), 1 + a - x
    for i in range(1, k):
        l0, l1 = l1, ((2 * i + 1 + a - x) * l1 - (i + a) * l0) / (i + 1)
    return l1


def _legendre(l: int, m: int, x):
    r"""The associated Legendre function $P_l^m(x)$ for $m \ge 0$, without the Condon–Shortley phase."""
    p = np.ones_like(x)
    s = np.sqrt(np.maximum(1 - x * x, 0.0))
    for i in range(1, m + 1):
        p = p * (2 * i - 1) * s
    if l == m:
        return p
    p1 = x * (2 * m + 1) * p
    for ll in range(m + 2, l + 1):
        p, p1 = p1, ((2 * ll - 1) * x * p1 - (ll + m - 1) * p) / (ll - m)
    return p1


def _radial(n: int, l: int, Z: float, r):
    r"""The normalised radial function $R_{nl}(r)$ of a hydrogen-like atom, $r$ in bohr, with
    $\int_0^\infty R_{nl}^2 \, r^2 \, dr = 1$."""
    rho = 2 * Z * r / n
    norm = math.sqrt((2 * Z / n) ** 3 * math.factorial(n - l - 1) / (2 * n * math.factorial(n + l)))
    return norm * np.exp(-rho / 2) * rho**l * _laguerre(n - l - 1, 2 * l + 1, rho)


def _harmonic(l: int, m: int, x, y, z, r):
    """The real spherical harmonic $Y_{lm}$ at the directions $(x, y, z)/r$."""
    with np.errstate(invalid="ignore", divide="ignore"):
        ct = np.where(r > 0, z / np.where(r > 0, r, 1), 1.0)
        phi = np.arctan2(y, x)
    am = abs(m)
    N = math.sqrt((2 * l + 1) / (4 * math.pi) * math.factorial(l - am) / math.factorial(l + am))
    P = _legendre(l, am, ct)
    if m == 0:
        return N * P
    return math.sqrt(2) * N * P * (np.cos(am * phi) if m > 0 else np.sin(am * phi))


def _psi(n, l, m, Z, X, Y, Z_):
    r"""The orbital $\psi_{nlm}$ at points given in Å, in $\mathrm{bohr}^{-3/2}$."""
    x, y, z = X / BOHR, Y / BOHR, Z_ / BOHR
    r = np.sqrt(x * x + y * y + z * z)
    return _radial(n, l, Z, r) * _harmonic(l, m, x, y, z, r)


def _reach(n: int, l: int, Z: float, keep: float = 0.9995) -> float:
    """The radius (Å) holding ``keep`` of the orbital's probability."""
    r = np.linspace(0, 12 * n * n / Z + 20, 6000)
    p = (_radial(n, l, Z, r) * r) ** 2
    c = np.cumsum(p)
    return float(r[np.searchsorted(c, keep * c[-1])] * BOHR)


class AtomicOrbital:
    r"""A hydrogen-like atomic orbital sampled on a grid, ready to draw as its two-signed lobes.

    Attributes: ``n``, ``l``, ``m``, ``Z``, ``name``, ``volume`` (a :class:`~splinx.chem.Volume` with the grid in Å,
    $\psi$ in $\mathrm{bohr}^{-3/2}$ and the nucleus as its molecule) and ``level`` (the value of $\lvert\psi\rvert$
    whose isosurface encloses ``fraction`` of $\psi^2$). Calling ``o(P)`` evaluates $\psi$ exactly at points ``P``,
    an array of shape (n, 3) in Å."""

    def __init__(self, n, l, m, Z=1.0, name="", center=(0.0, 0.0, 0.0), points: int = 64, fraction: float = 0.9):
        if not (n >= 1 and 0 <= l < n and -l <= m <= l):
            raise ValueError(f"no orbital n={n}, l={l}, m={m} (need 0 ≤ l < n, |m| ≤ l)")
        self.n, self.l, self.m, self.Z = int(n), int(l), int(m), float(Z)
        self.name = name or f"{n}{'spdfghi'[l]}(m={m})"
        self.center = np.asarray(center, float)
        R = _reach(self.n, self.l, self.Z)
        lo, hi = self.center - R, self.center + R
        g = Grid.of(lambda X, Y, Z_: self(np.c_[X.ravel(), Y.ravel(), Z_.ravel()]).reshape(X.shape), lo, hi,
                    2 * R / (int(points) - 1))
        z = int(round(self.Z))
        el = _SYMBOLS[z] if 0 < z < len(_SYMBOLS) else "X"
        self.volume = Volume(g, Molecule([el], [self.center], name=self.name), self.name)
        self.fraction = float(fraction)
        self.level = self.volume.enclosing(self.fraction)

    def __repr__(self):
        return f"AtomicOrbital({self.name}, Z={self.Z:g})"

    def __call__(self, P) -> np.ndarray:
        P = np.asarray(P, float).reshape(-1, 3) - self.center
        return _psi(self.n, self.l, self.m, self.Z, P[:, 0], P[:, 1], P[:, 2])

    @property
    def grid(self) -> Grid:
        return self.volume.grid

    @property
    def molecule(self) -> Molecule:
        return self.volume.molecule

    def nodes(self):
        """The numbers of radial and angular nodes, $n - l - 1$ and $l$."""
        return self.n - self.l - 1, self.l

    def surface(self, level: float | None = None, smooth: int = 4) -> Surface:
        r"""The positive and negative lobes at ``level``, by default the level enclosing ``fraction``
        (90 %) of $\psi^2$."""
        s = self.volume.isosurface(self.level if level is None else level, signs="both", smooth=smooth)
        s.kind = "orbital"
        return s


def orbital(name, l: int | None = None, m: int | None = None, Z: float = 1.0, center=(0.0, 0.0, 0.0),
            points: int = 64, fraction: float = 0.9) -> AtomicOrbital:
    r"""A hydrogen-like real atomic orbital, given by name or by its quantum numbers.

    Name it as in ``orbital("2p_z")``, ``orbital("3d_x2-y2")`` or ``orbital("3d_z2")``, or give ``orbital(n, l, m)``.
    The real harmonics follow the usual convention: $m > 0$ are the $\cos(m\varphi)$ ones and $m < 0$ the
    $\sin(\lvert m\rvert\varphi)$ ones, so $p_x = (1, 1)$, $p_y = (1, -1)$ and $d_{xy} = (2, -2)$.

    ``Z`` is the nuclear charge and ``center`` the position in Å. The orbital is sampled with ``points`` samples along
    each axis, $\mathrm{points}^3$ in all, over the box holding 99.95 % of its probability. ``fraction`` is the part of
    $\psi^2$ its default surface encloses."""
    if isinstance(name, str):
        n, ll, mm = _parse(name)
        label = name
    else:
        n, ll, mm = int(name), int(l), int(m)
        label = ""
    return AtomicOrbital(n, ll, mm, Z, label, center, points, fraction)


# ---------------------------------------------------------------- Hückel π molecular orbitals
# (h, k, π electrons) by kind of π atom: α_X = α + h β, β_CX = k β
_PARAMS = {"C": (0.0, 1.0, 1), "N=": (0.5, 1.0, 1), "N:": (1.5, 0.8, 2), "O=": (1.0, 1.0, 1), "O:": (2.0, 0.8, 2),
           "S:": (1.5, 0.6, 2)}


def _pi_atoms(mol: Molecule):
    r"""The $\pi$ system as ``[(atom, kind)]``: atoms with a double or aromatic bond (C, N=, O=), and N, O or S
    with lone pairs single-bonded to them (N:, O:, S:, two electrons each)."""
    el = mol.elements
    multi = np.zeros(len(mol), bool)
    for (i, j), o in zip(mol.bonds.tolist(), mol.orders.tolist()):
        if o >= 2:
            multi[i] = multi[j] = True
    nb = [[] for _ in range(len(mol))]
    for i, j in mol.bonds.tolist():
        nb[i].append(j)
        nb[j].append(i)
    out = []
    for i, e in enumerate(el):
        if multi[i] and e in ("C", "N", "O"):
            out.append((i, "C" if e == "C" else e + "="))
        elif e in ("N", "O", "S") and any(multi[j] and el[j] in ("C", "N") for j in nb[i]):
            out.append((i, e + ":"))
    return out


class MolecularOrbital:
    r"""One Hückel $\pi$ molecular orbital of a :class:`Huckel` system, with its energy, coefficients and occupation.

    ``x`` gives the energy $E = \alpha + x\beta$; since $\beta < 0$, a larger $x$ is lower in energy.
    ``coefficients`` are on ``atoms`` (orthonormal), ``occupation`` is 0, 1 or 2, ``index`` is 0 for the lowest
    orbital, and ``nodes`` counts the sign changes along the $\pi$ bonds.

    ``mo.surface(level=None)`` gives its positive and negative lobes; ``mo.flipped()`` gives the same orbital with the
    opposite sign (the overall sign of an orbital is a convention)."""

    def __init__(self, owner: "Huckel", index: int, x: float, c, occupation: int):
        self.owner, self.index, self.x = owner, int(index), float(x)
        self.coefficients = np.asarray(c, float)
        self.occupation = int(occupation)
        self._volume = None

    def __repr__(self):
        return f"MolecularOrbital(#{self.index}, E = α {'+' if self.x >= 0 else '−'} {abs(self.x):.3f}β, " \
               f"{self.occupation} e)"

    @property
    def atoms(self):
        return self.owner.atoms

    @property
    def energy(self) -> str:
        r"""The energy as text, for example ``"α + 1.618β"``, the form $E = \alpha + x\beta$."""
        return f"α {'+' if self.x >= 0 else '−'} {abs(self.x):.3f}β"

    @property
    def nodes(self) -> int:
        r"""The number of nodes: $\pi$ bonds whose two coefficients have opposite signs (a coefficient
        near zero counts as a node too)."""
        c = self.coefficients
        k = 0
        for a, b in self.owner.pi_bonds:
            if c[a] * c[b] < -1e-9 or abs(c[a]) < 1e-6 or abs(c[b]) < 1e-6:
                k += 1
        return k

    def flipped(self) -> "MolecularOrbital":
        mo = MolecularOrbital(self.owner, self.index, self.x, -self.coefficients, self.occupation)
        return mo

    def coefficient(self, atom: int) -> float:
        r"""The coefficient on a molecule atom index (0 if the atom is not in the $\pi$ system)."""
        try:
            return float(self.coefficients[self.atoms.index(int(atom))])
        except ValueError:
            return 0.0

    @property
    def volume(self) -> Volume:
        r"""The orbital $\psi = \sum_i c_i \, \phi_{2p}(i)$ on a grid around the $\pi$ atoms, in Å
        (values in $\mathrm{bohr}^{-3/2}$ for orthonormal 2p orbitals)."""
        if self._volume is None:
            h = self.owner
            g = Grid.around(h.molecule.coords[h.atoms], None, pad=h.pad, spacing=h.spacing)
            for k, (a, nrm, zeta) in enumerate(zip(h.atoms, h.normals, h.zetas)):
                c = self.coefficients[k]
                if abs(c) < 1e-9:
                    continue
                g = _splat_p(g, h.molecule.coords[a], nrm, zeta, c, h.pad)
            self._volume = Volume(g, h.molecule, f"Hückel π #{self.index}")
        return self._volume

    def surface(self, level: float | None = None, fraction: float = 0.9, smooth: int = 4) -> Surface:
        r"""The positive and negative lobes at ``level`` (a value of $\lvert\psi\rvert$), by default
        the level enclosing ``fraction`` of $\psi^2$."""
        v = self.volume
        lev = v.enclosing(fraction) if level is None else level
        s = v.isosurface(lev, signs="both", smooth=smooth)
        s.kind = "orbital"
        return s


def _splat_p(g: Grid, center, normal, zeta: float, c: float, reach: float) -> Grid:
    r"""Add $c$ times a normalised Slater 2p orbital (exponent $\zeta$ in $\mathrm{bohr}^{-1}$) at ``center``
    along ``normal`` into the grid ``g``."""
    nrm = np.asarray(normal, float)
    norm = math.sqrt(zeta**5 / math.pi)
    idx = [np.arange(n) for n in g.shape]
    sl, comp = [], []
    for k in range(3):
        i0 = max(int(np.floor((center[k] - reach - g.origin[k]) / g.spacing[k])), 0)
        i1 = min(int(np.ceil((center[k] + reach - g.origin[k]) / g.spacing[k])) + 1, g.shape[k])
        sl.append(slice(i0, i1))
        comp.append((g.origin[k] + g.spacing[k] * idx[k][i0:i1] - center[k]) / BOHR)
    X, Y, Z = np.meshgrid(*comp, indexing="ij")
    r = np.sqrt(X * X + Y * Y + Z * Z)
    g.values[tuple(sl)] += c * norm * (X * nrm[0] + Y * nrm[1] + Z * nrm[2]) * np.exp(-zeta * r)
    g._grad = None
    return g


class Huckel:
    r"""The Hückel $\pi$ system of a molecule, with its Hamiltonian, orbitals and frontier orbitals.

    The model and its parameters are described in the module. Attributes: ``atoms`` (molecule indices), ``kinds``,
    ``H`` (in units of $\beta$, with $\alpha = 0$), ``mos`` (lowest energy first), ``electrons``, ``homo`` and
    ``lumo``, ``energies`` (the values $x$ in $E = \alpha + x\beta$), ``normals`` (each p orbital's axis) and
    ``pi_bonds`` (pairs of positions in ``atoms``)."""

    def __init__(self, mol: Molecule, atoms=None, params: dict | None = None, charge: int | None = None,
                 spacing: float = 0.2, pad: float = 3.5):
        self.molecule = mol
        P = dict(_PARAMS)
        if params:
            P.update(params)
        found = _pi_atoms(mol)
        if atoms is not None:
            want = [int(a) for a in atoms]
            kinds = dict(found)
            found = [(a, kinds.get(a, "C" if mol.elements[a] == "C" else mol.elements[a] + "=")) for a in want]
        if len(found) < 2:
            raise ValueError("no conjugated π system found (give atoms=[…])")
        self.atoms = [a for a, _ in found]
        self.kinds = [k for _, k in found]
        pos = {a: k for k, a in enumerate(self.atoms)}
        n = len(self.atoms)
        H = np.zeros((n, n))
        for k, kind in enumerate(self.kinds):
            H[k, k] = P[kind][0]
        bonds = []
        for i, j in mol.bonds.tolist():
            if i in pos and j in pos:
                a, b = pos[i], pos[j]
                kk = 1.0
                for kind in (self.kinds[a], self.kinds[b]):
                    if kind != "C":
                        kk = P[kind][1] if kk == 1.0 else min(kk, P[kind][1])
                H[a, b] = H[b, a] = kk
                bonds.append((a, b))
        self.H, self.pi_bonds = H, bonds
        q = mol.charge if charge is None else int(charge)
        self.electrons = int(sum(P[k][2] for k in self.kinds) - (q or 0))
        x, C = np.linalg.eigh(H)
        order = np.argsort(-x)  # β < 0: the largest x is the lowest energy
        x, C = x[order], C[:, order]
        for k in range(n):  # a convention for the overall sign: the largest coefficient (first of ties) positive
            j = int(np.argmax(np.abs(C[:, k]) - 1e-9 * np.arange(n)))
            if C[j, k] < 0:
                C[:, k] = -C[:, k]
        self.energies, self.C = x, C
        occ, left = [], self.electrons
        for _ in range(n):
            o = min(2, max(left, 0))
            occ.append(o)
            left -= o
        self.mos = [MolecularOrbital(self, k, x[k], C[:, k], occ[k]) for k in range(n)]
        self.normals = self._normals()
        self.zetas = [self._zeta(a) for a in self.atoms]
        self.spacing, self.pad = float(spacing), float(pad)

    def __repr__(self):
        return f"Huckel({self.molecule.name or self.molecule.formula()}: {len(self.atoms)} π atoms, " \
               f"{self.electrons} π electrons)"

    def __len__(self):
        return len(self.mos)

    def __getitem__(self, i) -> MolecularOrbital:
        return self.mos[i]

    @property
    def homo(self) -> MolecularOrbital:
        occ = [mo for mo in self.mos if mo.occupation > 0]
        if not occ:
            raise ValueError("no π electrons")
        return occ[-1]

    @property
    def lumo(self) -> MolecularOrbital:
        free = [mo for mo in self.mos if mo.occupation == 0]
        if not free:
            raise ValueError("every π orbital is occupied")
        return free[0]

    def _zeta(self, a: int) -> float:
        z = _Z.get(self.molecule.elements[a], 6)
        shells = _slater_shells(z)
        return float(shells[-1][1])  # the valence shell's ζ (2s2p group for C, N, O)

    def _normals(self):
        r"""Each $\pi$ atom's p axis: perpendicular to the plane of it and its neighbours, all turned one way."""
        mol = self.molecule
        P = mol.coords
        nb = [[] for _ in range(len(mol))]
        for i, j in mol.bonds.tolist():
            nb[i].append(j)
            nb[j].append(i)
        allp = P[self.atoms]
        _, _, vt = np.linalg.svd(allp - allp.mean(0))
        ref = vt[2]
        out = []
        for a in self.atoms:
            Q = P[[a] + nb[a]]
            if len(Q) >= 3:
                _, _, v = np.linalg.svd(Q - Q.mean(0))
                nrm = v[2]
            else:
                nrm = ref
            out.append(nrm if nrm @ ref >= 0 else -nrm)
        return np.array(out)


def huckel(mol: Molecule, atoms=None, params: dict | None = None, charge: int | None = None,
           spacing: float = 0.2, pad: float = 3.5) -> Huckel:
    r"""The Hückel $\pi$ orbitals of a molecule, returned as a :class:`Huckel` system.

    The module describes the model and its parameters. ``atoms`` are the $\pi$ atoms (by default found from the bond
    orders); ``params`` is a dictionary ``{kind: (h, k, electrons)}`` of overrides for the kinds "C", "N=", "N:",
    "O=", "O:" and "S:"; ``charge`` is the charge of the $\pi$ system (by default the molecule's); ``spacing`` and
    ``pad`` set the orbitals' grid, in Å. The result has ``h.mos``, ``h.homo`` and ``h.lumo``."""
    return Huckel(mol, atoms, params, charge, spacing, pad)
