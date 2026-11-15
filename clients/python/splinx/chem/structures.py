"""Molecules as atoms, coordinates and bonds, with readers for XYZ, SDF / MOL and PDB files.

The :class:`Molecule` defined here is the object the whole chemistry pack works with: the sources module fetches
molecules into it, the render, world and unfold modules draw it, and the surfaces and orbitals modules compute
fields around it. It holds element symbols, coordinates in Å, bonds with their orders, formal charges, an optional
2D depiction, and selections of atoms. The readers here cover XYZ, SDF / MOL (V2000) and small-molecule PDB files;
proteins have their own reader in the proteins module. A small table of elements gives radii and colours.
"""
from __future__ import annotations

import os
from typing import NamedTuple

import numpy as np

__all__ = ["ELEMENTS", "PALETTE_ELEMENTS", "CPK_ELEMENTS", "COLOR_SCHEMES", "Atom", "Molecule", "infer_bonds", "read_pdb", "read_sdf", "read_xyz"]

# symbol: (covalent radius Å, van der Waals radius Å, colour). Radii: Cordero et al. 2008 (covalent) and Bondi 1964 /
# Alvarez 2013 (van der Waals). Colours follow the package's palette (navy, violet, blue, lavender, ice and cyan)
# and keep the usual elements apart, with no warm or green tints: sulfur ice blue, phosphorus lavender, the halogens
# from pale cyan (F) to purple (I). color="cpk" gives the conventional CPK / Jmol colours instead.
ELEMENTS: dict[str, tuple[float, float, str]] = {
    "H": (0.31, 1.20, "#ECE9FF"),
    "He": (0.28, 1.40, "#D9D5F3"),
    "Li": (1.28, 1.82, "#9A93F5"),
    "B": (0.84, 1.92, "#C9C1F5"),
    "C": (0.76, 1.70, "#4F4A86"),
    "N": (0.71, 1.55, "#1EAAF3"),
    "O": (0.66, 1.52, "#6B67EE"),
    "F": (0.57, 1.47, "#8EE3F5"),
    "Ne": (0.58, 1.54, "#C9C6FF"),
    "Na": (1.66, 2.27, "#7A3EB1"),
    "Mg": (1.41, 1.73, "#5D9CEC"),
    "Al": (1.21, 1.84, "#BFDCEA"),
    "Si": (1.11, 2.10, "#C9C1F5"),
    "P": (1.07, 1.80, "#A98BF8"),
    "S": (1.05, 1.80, "#BFDCEA"),
    "Cl": (1.02, 1.75, "#2EC4D6"),
    "Ar": (1.06, 1.88, "#C9C6FF"),
    "K": (2.03, 2.75, "#7A3EB1"),
    "Ca": (1.76, 2.31, "#5D9CEC"),
    "Fe": (1.32, 2.04, "#5C5AD6"),
    "Cu": (1.32, 1.40, "#B3A6E8"),
    "Zn": (1.22, 1.39, "#9C9AE8"),
    "Se": (1.20, 1.90, "#9FC4E0"),
    "Br": (1.20, 1.85, "#4E7FD0"),
    "I": (1.39, 1.98, "#8E44AD"),
}
_UNKNOWN = (0.75, 1.80, "#9C9AE8")
# color="palette": every element in the house palette's blues, violets and lilacs (no warm tints), for a dark
# background: carbon in ink, hydrogen lilac, nitrogen sky blue, oxygen violet, sulfur ice blue, phosphorus lavender,
# the halogens from cornflower to purple. {**PALETTE_ELEMENTS, "C": "#9C9AE8"}: soft carbons (as color=dict).
PALETTE_ELEMENTS: dict[str, str] = {
    "H": "#C9C6FF", "C": "#ECE9FF", "N": "#1EAAF3", "O": "#6B67EE", "S": "#BFDCEA", "P": "#9A93F5",
    "F": "#5D9CEC", "Cl": "#5C5AD6", "Br": "#7A3EB1", "I": "#8E44AD", "B": "#C9C1F5", "Si": "#D9D5F3",
    "Se": "#BFDCEA", "Li": "#9A93F5", "Na": "#7A3EB1", "K": "#7A3EB1", "Mg": "#5D9CEC", "Ca": "#5D9CEC",
    "Al": "#BFDCEA", "Fe": "#5C5AD6", "Cu": "#9C9AE8", "Zn": "#9C9AE8", "He": "#D9D5F3", "Ne": "#D9D5F3",
    "Ar": "#D9D5F3", "*": "#9C9AE8",
}
# color="cpk": the conventional CPK colours (as in Jmol), for figures that should read like a textbook's: sulfur
# yellow, phosphorus orange, chlorine green, oxygen red.
CPK_ELEMENTS: dict[str, str] = {
    "H": "#FFFFFF", "He": "#D9FFFF", "Li": "#CC80FF", "B": "#FFB5B5", "C": "#909090", "N": "#3050F8", "O": "#FF0D0D",
    "F": "#90E050", "Ne": "#B3E3F5", "Na": "#AB5CF2", "Mg": "#8AFF00", "Al": "#BFA6A6", "Si": "#F0C8A0",
    "P": "#FF8000", "S": "#FFFF30", "Cl": "#1FF01F", "Ar": "#80D1E3", "K": "#8F40D4", "Ca": "#3DFF00",
    "Fe": "#E06633", "Cu": "#C88033", "Zn": "#7D80B0", "Se": "#FFA100", "Br": "#A62929", "I": "#940094",
    "*": "#FF1493",
}
COLOR_SCHEMES: dict[str, dict] = {"palette": PALETTE_ELEMENTS, "cpk": CPK_ELEMENTS}  # color="<name>" anywhere a molecule takes color=
_BY_Z = {1: "H", 2: "He", 3: "Li", 5: "B", 6: "C", 7: "N", 8: "O", 9: "F", 10: "Ne", 11: "Na", 12: "Mg", 13: "Al",
         14: "Si", 15: "P", 16: "S", 17: "Cl", 18: "Ar", 19: "K", 20: "Ca", 26: "Fe", 29: "Cu", 30: "Zn", 34: "Se",
         35: "Br", 53: "I"}


def _element(sym: str) -> tuple[float, float, str]:
    return ELEMENTS.get(sym, _UNKNOWN)


def _symbol(tok: str) -> str:
    tok = tok.strip()
    if tok.isdigit():  # some files give atomic numbers
        return _BY_Z.get(int(tok), "X")
    return tok[:1].upper() + tok[1:].lower()


def infer_bonds(elements, coords, tolerance: float = 0.4) -> np.ndarray:
    """Infer bonds from distances: atoms closer than their covalent radii plus ``tolerance`` Å are bonded.

    Returns an array of shape (B, 2) of atom indices $(i, j)$ with $i < j$."""
    P = np.asarray(coords, float).reshape(-1, 3)
    n = len(P)
    if n < 2:
        return np.zeros((0, 2), int)
    r = np.array([_element(e)[0] for e in elements])
    out = []
    step = max(1, 4_000_000 // n)  # rows of the distance matrix at a time
    for a in range(0, n, step):
        b = min(n, a + step)
        d2 = ((P[a:b, None, :] - P[None, :, :]) ** 2).sum(-1)
        lim = r[a:b, None] + r[None, :] + tolerance
        i, j = np.nonzero((d2 < lim**2) & (d2 > 0.01))
        i = i + a
        keep = i < j
        out.append(np.stack([i[keep], j[keep]], 1))
    return np.concatenate(out).astype(int)


def bridges(n: int, bonds) -> set:
    """Indices of the bonds on no ring: the bridges of the bond graph (Tarjan's algorithm, iteratively)."""
    adj = [[] for _ in range(n)]
    for k, (a, b) in enumerate(np.asarray(bonds, int).reshape(-1, 2).tolist()):
        adj[a].append((b, k))
        adj[b].append((a, k))
    disc, low = [-1] * n, [0] * n
    bridge = set()
    t = 0
    for root in range(n):
        if disc[root] >= 0:
            continue
        disc[root] = low[root] = t
        t += 1
        stack = [(root, -1, iter(adj[root]))]
        while stack:
            v, via, it = stack[-1]
            for w, k in it:
                if k == via:
                    continue
                if disc[w] < 0:
                    disc[w] = low[w] = t
                    t += 1
                    stack.append((w, k, iter(adj[w])))
                    break
                low[v] = min(low[v], disc[w])
            else:
                stack.pop()
                if stack:
                    p = stack[-1][0]
                    low[p] = min(low[p], low[v])
                    if low[v] > disc[p]:
                        bridge.add(via)
    return bridge


class Atom(NamedTuple):
    """One atom of a molecule: its ``index``, its ``element`` symbol and its position ``xyz`` in Å."""

    index: int
    element: str
    xyz: tuple


class Molecule:
    """A molecule: atoms with their elements and coordinates, and bonds with their orders.

    Atoms are ``elements`` and ``coords`` (shape (N, 3), in Å); bonds are ``bonds`` (shape (B, 2), atom indices) and
    ``orders`` (shape (B,): 1, 2, 3, or 4 for aromatic). Bonds not given are inferred from distances, all single,
    when first used.

    ``m.atoms`` lists the :class:`Atom` entries (index, element, xyz); ``m.select("N")`` and ``m.select(ring=True)``
    pick atoms; ``m.draw(x, y, size, …)`` is :func:`splinx.chem.draw`.

    ``coords2d`` (shape (N, 2)) is a 2D depiction (PubChem's, or a flat file's); without one, :meth:`layout2d`
    projects the 3D coordinates onto their best plane. ``stereo`` (shape (B,)) holds the depiction's wedge flags, as
    in an SDF bond stereo field: 1 a solid wedge, 6 a hashed one, with the narrow end at the bond's first atom (at its
    second when negative), 0 a plain bond. ``charges`` (shape (N,)) are the formal charges, from an SDF's ``M  CHG``
    lines or its atom block's charge field; ``m.charge`` is their sum."""

    def __init__(self, elements, coords, bonds=None, orders=None, name: str = "", comment: str = "",
                 coords2d=None, stereo=None, charges=None):
        self.elements = [str(e) for e in elements]
        self.coords = np.asarray(coords, float).reshape(-1, 3)
        if len(self.elements) != len(self.coords):
            raise ValueError(f"{len(self.elements)} elements but {len(self.coords)} coordinates")
        self.name, self.comment = name, comment
        self._bonds = None if bonds is None else np.asarray(bonds, int).reshape(-1, 2)
        self._orders = None if orders is None else np.asarray(orders, int).reshape(-1)
        self.coords2d = None if coords2d is None else np.asarray(coords2d, float).reshape(-1, 2)
        if self.coords2d is not None and len(self.coords2d) != len(self.coords):
            raise ValueError(f"{len(self.coords2d)} 2D coordinates for {len(self.coords)} atoms")
        self._stereo = None if stereo is None else np.asarray(stereo, int).reshape(-1)
        self.charges = charges
        self._final2d = False  # coords2d is a finished drawing (align2d's): never redrawn
        self._redrawn = False  # ... and it was redrawn from the conformer (a molecule that isn't flat)
        self._cache2d = None

    def __len__(self):
        return len(self.elements)

    def __repr__(self):
        return f"Molecule({self.name or self.formula()!r}, {len(self)} atoms, {len(self.bonds)} bonds)"

    @property
    def atoms(self) -> list:
        return [Atom(i, e, tuple(p)) for i, (e, p) in enumerate(zip(self.elements, self.coords.tolist()))]

    @property
    def bonds(self) -> np.ndarray:
        if self._bonds is None:
            self._bonds = infer_bonds(self.elements, self.coords)
        return self._bonds

    @bonds.setter
    def bonds(self, value):
        self._bonds = np.asarray(value, int).reshape(-1, 2)
        self._orders = None
        self._stereo = None

    @property
    def orders(self) -> np.ndarray:
        if self._orders is None or len(self._orders) != len(self.bonds):
            self._orders = np.ones(len(self.bonds), int)
        return self._orders

    @property
    def stereo(self) -> np.ndarray:
        if self._stereo is None or len(self._stereo) != len(self.bonds):
            return np.zeros(len(self.bonds), int)
        return self._stereo

    @stereo.setter
    def stereo(self, value):
        self._stereo = None if value is None else np.asarray(value, int).reshape(-1)

    @property
    def charges(self) -> np.ndarray:
        return self._charges

    @charges.setter
    def charges(self, value):
        c = np.zeros(len(self), int) if value is None else np.asarray(value, int).reshape(-1)
        if len(c) != len(self):
            raise ValueError(f"{len(c)} charges for {len(self)} atoms")
        self._charges = c

    @property
    def charge(self) -> int:
        """The molecule's net charge (the sum of its atoms' formal charges)."""
        return int(self._charges.sum())

    def is_3d(self) -> bool:
        """Whether ``coords`` is a 3D conformer rather than a flat drawing in the plane $z = 0$."""
        return len(self) > 1 and float(np.ptp(self.coords[:, 2])) > 1e-3

    def layout2d(self) -> np.ndarray:
        """A 2D drawing's coordinates (N, 2) in Å: ``coords2d`` scaled to the 3D bond lengths, else the 3D
        coordinates projected onto their best plane (principal axes of the heavy atoms). A drawing with atoms on
        top of each other, overlapping rings or many crossing bonds (a helicene, a cyclophane, a cage) is drawn
        again from the 3D conformer the way textbooks draw it (:func:`splinx.chem.layout.relaxed_layout`)."""
        return self._layout()[0]

    def with_drawing(self, xy: dict | None = None, wedges=()) -> "Molecule":
        """A copy drawn the way you place it, for schemes, :func:`~splinx.chem.drawing` and unfolding (never
        redrawn): ``xy`` {atom: (x, y)} in bond lengths, y up (atoms not given keep their place in
        :meth:`layout2d`, scaled to bond lengths); ``wedges`` the bonds drawn as wedges, ``[(narrow atom, wide
        atom), …]`` (solid or hashed as the conformer's chirality says; a hydrogen at a wide end is written out)
        or ``{(narrow, wide): "solid" | "hashed"}`` (kept as given where there is no conformer)::

            cpd = chem.molecule("cyclopentadiene").with_drawing({1: (0, 1), 3: (-0.87, 0.5), 4: (-0.87, -0.5),
                                                                 2: (0, -1), 0: (0.5, 0)})
        """
        L = self.layout2d()
        heavy = [(i, j) for i, j in self.bonds.tolist() if self.elements[i] != "H" and self.elements[j] != "H"]
        lens = [float(np.linalg.norm(L[i] - L[j])) for i, j in heavy or self.bonds.tolist()]
        b = float(np.median(lens)) if lens and np.median(lens) > 1e-9 else 1.0
        L = L / b
        for i, p in (xy or {}).items():
            if not 0 <= int(i) < len(self):
                raise IndexError(f"with_drawing: no atom {i} (the molecule has {len(self)})")
            L[int(i)] = np.asarray(p, float)[:2]
        kinds = {"solid": 1, "wedge": 1, "hashed": 6, "hash": 6, 1: 1, 6: 6}
        items = wedges.items() if isinstance(wedges, dict) else [(w, 1) for w in wedges]
        index = {(i, j): k for k, (i, j) in enumerate(self.bonds.tolist())}
        stereo = np.zeros(len(self.bonds), int)
        for (c, w), kind in items:
            if kind not in kinds:
                raise ValueError(f'with_drawing: a wedge is "solid" or "hashed", not {kind!r}')
            if (c, w) in index:
                stereo[index[(c, w)]] = kinds[kind]
            elif (w, c) in index:
                stereo[index[(w, c)]] = -kinds[kind]
            else:
                raise ValueError(f"with_drawing: atoms {c} and {w} aren't bonded")
        out = Molecule(self.elements, self.coords, self.bonds, self.orders, name=self.name, comment=self.comment,
                       coords2d=L, stereo=stereo if stereo.any() else None, charges=self.charges)
        out._final2d = True  # drawn as given
        return out

    def _layout(self) -> tuple:
        """(the 2D drawing, whether it was redrawn from the conformer), cached until the atoms change."""
        key = (self.coords.tobytes(), None if self.coords2d is None else self.coords2d.tobytes(),
               self.bonds.tobytes(), self._final2d)
        if self._cache2d is not None and self._cache2d[0] == key:
            return self._cache2d[1][0].copy(), self._cache2d[1][1]
        Q = self._depiction()
        redrawn = False
        if not self._final2d and self.is_3d() and len(self.bonds):
            from .layout import better, is_bad, layout_problems, relaxed_layout

            heavy = np.array([e != "H" for e in self.elements], bool)
            was = layout_problems(Q, self.bonds, heavy)
            if is_bad(was):
                R = relaxed_layout(self.coords, self.bonds, heavy)
                if better(layout_problems(R, self.bonds, heavy), was):
                    Q, redrawn = self._scaled(R), True
        self._cache2d = (key, (Q, redrawn))
        return Q.copy(), redrawn

    def _depiction(self) -> np.ndarray:
        heavy = np.array([e != "H" for e in self.elements]) if len(self) else np.zeros(0, bool)
        if self.coords2d is not None:
            return self._scaled(self.coords2d)
        P = self.coords - (self.coords[heavy].mean(0) if heavy.any() else self.coords.mean(0) if len(self) else 0)
        if len(self) < 2:
            return P[:, :2].copy()
        _, _, Vt = np.linalg.svd(P[heavy] if heavy.sum() >= 3 else P, full_matrices=True)
        return self._scaled(P @ Vt[:2].T)

    def _scaled(self, Q) -> np.ndarray:
        """A drawing ``Q`` scaled to the conformer's bond lengths (medians over heavy bonds), centred on the heavy atoms."""
        heavy = np.array([e != "H" for e in self.elements]) if len(self) else np.zeros(0, bool)
        b = self.bonds
        hb = b[heavy[b[:, 0]] & heavy[b[:, 1]]] if len(b) else b
        b = hb if len(hb) else b
        if len(b):
            l3 = np.linalg.norm(self.coords[b[:, 0]] - self.coords[b[:, 1]], axis=1)
            l2 = np.linalg.norm(Q[b[:, 0]] - Q[b[:, 1]], axis=1)
            if np.all(l3 > 1e-6) and np.median(l2) > 1e-9:
                Q = Q * (np.median(l3) / np.median(l2))
        return Q - (Q[heavy].mean(0) if heavy.any() else Q.mean(0))

    def formula(self) -> str:
        """The Hill formula: C first, then H, then the rest alphabetically (``C8H10N4O2``)."""
        counts: dict[str, int] = {}
        for e in self.elements:
            counts[e] = counts.get(e, 0) + 1
        first = ["C", "H"] if "C" in counts else []
        order = [k for k in first if k in counts] + sorted(k for k in counts if k not in first)
        return "".join(f"{k}{counts[k] if counts[k] > 1 else ''}" for k in order)

    def ring_atoms(self) -> np.ndarray:
        """Indices of the atoms on a ring (on a bond that isn't a bridge of the bond graph)."""
        n = len(self)
        on = np.zeros(n, bool)
        bridge = bridges(n, self.bonds)
        for k, (a, b) in enumerate(self.bonds.tolist()):
            if k not in bridge:
                on[a] = on[b] = True
        return np.flatnonzero(on)

    def select(self, *what, ring: bool | None = None) -> np.ndarray:
        """Atom indices: elements (``"N"``, ``"C", "O"``), ``"heavy"`` (all but H), indices or lists of them;
        ``ring=True`` / ``False``: only atoms on / off a ring. No arguments: every atom (filtered by ``ring``)."""
        keep = np.zeros(len(self), bool) if what else np.ones(len(self), bool)
        els = np.array(self.elements)
        for w in what:
            if isinstance(w, str):
                keep |= (els != "H") if w == "heavy" else (els == _symbol(w))
            else:
                keep[np.asarray(w, int).reshape(-1)] = True
        if ring is not None:
            on = np.zeros(len(self), bool)
            on[self.ring_atoms()] = True
            keep &= on if ring else ~on
        return np.flatnonzero(keep)

    def draw(self, x: float, y: float, size: float, **kw):
        """Draw it: :func:`splinx.chem.draw` (``style``, ``camera``, ``highlight``, ``labels``, ``color``)."""
        from .render import draw
        return draw(self, x, y, size, **kw)


def _text(source) -> str:
    text = str(source)
    if "\n" not in text and os.path.exists(text):
        with open(text, encoding="utf-8") as f:
            return f.read()
    return text


def read_xyz(source) -> Molecule | list:
    """Read a molecule from XYZ text or a file path, inferring its bonds from distances.

    The format is the atom count, a comment line, then ``element x y z`` per atom in Å. A file of several frames gives
    a list of molecules, one per frame (a trajectory)."""
    lines = _text(source).splitlines()
    frames, k = [], 0
    while k < len(lines):
        if not lines[k].strip():
            k += 1
            continue
        try:
            n = int(lines[k].split()[0])
        except ValueError:
            raise ValueError(f"XYZ line {k + 1}: expected an atom count, got {lines[k]!r}") from None
        if k + 2 + n > len(lines) + (1 if n == 0 else 0):
            raise ValueError(f"XYZ frame at line {k + 1}: {n} atoms announced, the file ends early")
        comment = lines[k + 1].strip() if k + 1 < len(lines) else ""
        els, xyz = [], np.empty((n, 3))
        for i in range(n):
            parts = lines[k + 2 + i].split()
            if len(parts) < 4:
                raise ValueError(f"XYZ line {k + 3 + i}: expected 'element x y z', got {lines[k + 2 + i]!r}")
            els.append(_symbol(parts[0]))
            xyz[i] = [float(v) for v in parts[1:4]]
        frames.append(Molecule(els, xyz, comment=comment))
        k += 2 + n
    if not frames:
        raise ValueError("no XYZ frames found")
    return frames[0] if len(frames) == 1 else frames


def _mol_block(lines: list, start: int) -> Molecule:
    name = lines[start].strip()
    counts = lines[start + 3]
    if "V3000" in counts:
        raise ValueError("SDF / MOL V3000 isn't read yet; save the file as V2000")
    n, b = int(counts[0:3]), int(counts[3:6])
    els, xyz, chg = [], np.empty((n, 3)), np.zeros(n, int)
    for i in range(n):
        ln = lines[start + 4 + i]
        xyz[i] = [float(ln[0:10]), float(ln[10:20]), float(ln[20:30])]
        els.append(_symbol(ln[31:34]))
        code = ln[36:39].strip()
        if code.isdigit() and 1 <= int(code) <= 7 and int(code) != 4:  # 1: +3 … 3: +1, 5: -1 … 7: -3
            chg[i] = 4 - int(code)
    bonds, orders, stereo = np.empty((b, 2), int), np.empty(b, int), np.zeros(b, int)
    for k in range(b):
        ln = lines[start + 4 + n + k]
        bonds[k] = [int(ln[0:3]) - 1, int(ln[3:6]) - 1]
        orders[k] = int(ln[6:9])
        st = ln[9:12].strip()
        stereo[k] = int(st) if st.isdigit() and int(st) in (1, 6) else 0  # wedge / hash, narrow end first
    props, k = [], start + 4 + n + b
    while k < len(lines) and not lines[k].startswith("M  END") and lines[k].strip() != "$$$$":
        props.append(lines[k])
        k += 1
    if any(p.startswith("M  CHG") for p in props):  # the properties block's charges replace the atom block's
        chg[:] = 0
        for p in props:
            if p.startswith("M  CHG"):
                f = p[6:].split()
                for j in range(int(f[0])):
                    chg[int(f[1 + 2 * j]) - 1] = int(f[2 + 2 * j])
    flat = xyz[:, :2] if n and np.all(xyz[:, 2] == 0) else None  # a 2D depiction
    return Molecule(els, xyz, bonds, orders, name=name, comment=lines[start + 2].strip(), coords2d=flat,
                    stereo=stereo if stereo.any() else None, charges=chg)


def read_sdf(source) -> Molecule | list:
    """Read a molecule from SDF / MOL (V2000) text or a file path, with the file's bonds and bond orders.

    A file of several records gives a list of molecules."""
    lines = _text(source).splitlines()
    out, start = [], 0
    while start < len(lines):
        if not any(s.strip() for s in lines[start:start + 4]):
            break
        out.append(_mol_block(lines, start))
        end = start
        while end < len(lines) and lines[end].strip() != "$$$$":
            end += 1
        start = end + 1
    if not out:
        raise ValueError("no SDF / MOL records found")
    return out[0] if len(out) == 1 else out


def read_pdb(source) -> Molecule:
    """Read a small molecule from PDB text or a file path.

    Atoms come from the ATOM and HETATM records and bonds from the CONECT records, or are inferred from distances when
    there are none."""
    els, xyz, serial, pairs = [], [], {}, set()
    for ln in _text(source).splitlines():
        rec = ln[:6].strip()
        if rec in ("ATOM", "HETATM"):
            sym = ln[76:78].strip() or "".join(c for c in ln[12:16] if c.isalpha())[:1]
            serial[int(ln[6:11])] = len(els)
            els.append(_symbol(sym))
            xyz.append([float(ln[30:38]), float(ln[38:46]), float(ln[46:54])])
        elif rec == "CONECT":
            nums = [int(ln[i:i + 5]) for i in range(6, len(ln.rstrip()), 5) if ln[i:i + 5].strip()]
            for o in nums[1:]:
                pairs.add(tuple(sorted((nums[0], o))))
        elif rec in ("END", "ENDMDL"):
            break
    if not els:
        raise ValueError("no ATOM / HETATM records found")
    bonds = [(serial[a], serial[b]) for a, b in sorted(pairs) if a in serial and b in serial] if pairs else None
    return Molecule(els, xyz, bonds)
