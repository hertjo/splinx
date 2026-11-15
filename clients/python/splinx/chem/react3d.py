r"""A reaction in 3D, the reactants' atoms moving into the product's atom for atom.

Where a reaction scheme (:func:`~splinx.chem.reaction`) shows a reaction on paper, this module shows it in space:
the reactants approach in the orientation the product implies, the forming bonds grow in and the broken ones thin
away. A :class:`Reaction3D` is a function of the progress $u \in [0, 1]$; :class:`~splinx.chem.World` plays it
(``world.add_reaction``) among other molecules, seen through a moving eye::

    r = chem.reaction3d(rxn)                 # a chem.reaction, or reaction3d([diene, dienophile], [adduct])
    P = r.positions(0.6)                     # (n, 3) Å: every atom, numbered as the product's atoms
    a, b, radius, off = r.sticks(0.6)        # the half-bond sticks drawn at u (bonds forming grow in)

Each reactant's conformer is turned rigidly onto the atoms it becomes in the product (Kabsch, over the
symmetries of its bond graph so that the mirror-equivalent atoms pair with the nearest ones, hydrogens re-paired
per carbon): the reactants meet exactly in the orientation the product's geometry implies (a Diels–Alder's endo
adduct: the dienophile's C=O groups under the diene). From $u = 0$ to ``meet`` they drift together from ``apart`` Å
along the bonds that will form, each settling its turn (``twist``) about that axis, until the forming bonds are
``contact`` Å long (about a transition state's); from ``meet`` to ``done`` the atoms move into the product's
geometry while bonds formed grow in, bonds broken thin away and double bonds slide into single ones and back
(a fractional order: the second stick splits out of the first). From ``done`` on it is the product.
"""
from __future__ import annotations

import itertools

import numpy as np

from .render import _colors, _radii, _smooth
from .structures import Molecule

__all__ = ["Reaction3D", "reaction3d"]

_RB = 0.11  # the stick radius of ball-and-stick (Å), as chem.draw and chem.World
# stick slots per whole bond order: (radius × the stick radius, offset across the bond in Å × the stick radius); a
# fractional order blends the slots of the orders either side, so a second stick splits out of the first
_SLOTS = np.array([
    [(0.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
    [(1.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
    [(0.62, -0.461), (0.62, 0.461), (0.0, 0.0)],
    [(0.5, -0.6), (0.5, 0.6), (0.5, 0.0)],
])


def _kabsch(A, B, w=None):
    r"""(R, t) with $A R^\top + t$ closest to B (R a proper rotation)."""
    w = np.ones(len(A)) if w is None else np.asarray(w, float)
    ca, cb = np.average(A, 0, w), np.average(B, 0, w)
    H = ((A - ca) * w[:, None]).T @ (B - cb)
    U, _, Vt = np.linalg.svd(H)
    d = np.sign(np.linalg.det(Vt.T @ U.T)) or 1.0
    R = Vt.T @ np.diag([1.0, 1.0, d]) @ U.T
    return R, cb - ca @ R.T


def _rmsd(A, B, w=None):
    R, t = _kabsch(A, B, w)
    return float(np.sqrt(np.average(np.sum((A @ R.T + t - B) ** 2, 1), weights=w)))


def _automorphisms(mol: Molecule, atoms: list, limit: int = 400) -> list:
    """Permutations of ``atoms`` (heavy atoms) keeping elements, degrees and bonds with their orders."""
    idx = {a: k for k, a in enumerate(atoms)}
    n = len(atoms)
    nb = [dict() for _ in range(n)]
    deg = [0] * len(mol)
    for (i, j), o in zip(mol.bonds.tolist(), mol.orders.tolist()):
        deg[i] += 1
        deg[j] += 1
        if i in idx and j in idx:
            nb[idx[i]][idx[j]] = nb[idx[j]][idx[i]] = o
    lab = [(mol.elements[a], deg[a], tuple(sorted(nb[k].values()))) for k, a in enumerate(atoms)]
    order = []  # breadth first, so each atom after a mapped neighbour
    for s in range(n):
        if s in order:
            continue
        q = [s]
        while q:
            v = q.pop(0)
            if v not in order:
                order.append(v)
                q += [u for u in nb[v] if u not in order]
    out, img = [], [-1] * n
    used = [False] * n

    def go(k):
        if len(out) >= limit:
            return
        if k == n:
            out.append(list(img))
            return
        v = order[k]
        for c in range(n):
            if used[c] or lab[c] != lab[v]:
                continue
            if all(img[u] < 0 or nb[c].get(img[u]) == o for u, o in nb[v].items()) and \
                    all(not (img[u] >= 0 and img[u] in nb[c] and u not in nb[v]) for u in range(n)):
                img[v], used[c] = c, True
                go(k + 1)
                img[v], used[c] = -1, False

    go(0)
    return [[atoms[c] for c in p] for p in out] or [list(atoms)]


class Reaction3D:
    """Reactants becoming products in 3D, atom for atom, as a function of the progress $u$.

    See the module for the motion. ``molecule``: every atom (the products' atoms first, in
    order, then reactant atoms that no product keeps) with every bond that exists at some $u$, at the product's
    geometry; ``elements``; ``reactant[i]``: which reactant atom i comes from (-1: none); ``changes``: the bonds
    formed, broken and changed in order as (atom, atom, order before, order after)."""

    def __init__(self, reactants, products, mapping: dict | None = None, apart: float = 7.0, contact: float = 2.3,
                 twist: float = 35.0, meet: float = 0.5, done: float = 0.8):
        from .atommap import atom_map
        self.reactants, self.products = list(reactants), list(products)
        if not (0.0 <= meet < done <= 1.0):
            raise ValueError("reaction3d needs 0 ≤ meet < done ≤ 1")
        self.apart, self.contact, self.twist, self.meet, self.done = float(apart), float(contact), float(twist), \
            float(meet), float(done)
        m = dict(mapping) if mapping is not None else atom_map(self.reactants, self.products)
        # the products side by side, numbered through
        poff, P1, els = [], [], []
        x = 0.0
        for k, p in enumerate(self.products):
            c = p.coords - p.coords.mean(0)
            if k:
                x += np.ptp(P1[-1][:, 0]) / 2 + np.ptp(c[:, 0]) / 2 + 3.0
            poff.append(sum(len(q) for q in self.products[:k]))
            P1.append(c + [x, 0.0, 0.0])
            els += list(p.elements)
        P1 = np.vstack(P1) - np.vstack(P1).mean(0)
        pidx = {(k, i): poff[k] + i for k, p in enumerate(self.products) for i in range(len(p))}
        src = {pidx[tuple(v)]: tuple(k) for k, v in m.items()}  # product atom ← reactant atom
        n = len(els)
        # each reactant turned onto the product atoms it becomes, over its graph's symmetries
        R0 = P1.copy()
        group = np.full(n, -1, int)
        self.reactant = np.full(n, -1, int)
        extra = []  # reactant atoms no product keeps
        for r, mol in enumerate(self.reactants):
            mine = {i: pidx[tuple(m[(r, i)])] for i in range(len(mol)) if (r, i) in m}
            if not mine:
                continue
            heavy = [i for i in mine if mol.elements[i] != "H"] or list(mine)
            best = None
            for perm in _automorphisms(mol, heavy):
                cand = {a: mine[b] for a, b in zip(heavy, perm)}
                A = mol.coords[list(cand)]
                B = P1[list(cand.values())]
                e = _rmsd(A, B) if len(A) >= 3 else 0.0
                if best is None or e < best[0] - 1e-6:
                    best = (e, cand)
            cand = best[1]
            Rm, t = _kabsch(mol.coords[list(cand)], P1[list(cand.values())]) if len(cand) >= 3 else (np.eye(3), 0)
            X = mol.coords @ Rm.T + t
            # hydrogens: those of each heavy atom paired with the nearest of the product's on its partner
            hs = [i for i in mine if i not in cand]
            for a in list(cand):
                mh = [h for h in hs if any(set(bd) == {a, h} for bd in mol.bonds.tolist())]
                ph = [mine[h] for h in mh]
                if len(mh) > 1:
                    best_p = min(itertools.permutations(ph),
                                 key=lambda q: sum(np.sum((X[h] - P1[j]) ** 2) for h, j in zip(mh, q)))
                    for h, j in zip(mh, best_p):
                        cand[h] = j
                else:
                    cand.update({h: j for h, j in zip(mh, ph)})
            for h in hs:
                cand.setdefault(h, mine[h])
            Rm, t = _kabsch(mol.coords[list(cand)], P1[list(cand.values())])
            X = mol.coords @ Rm.T + t
            for i, j in cand.items():
                R0[j], group[j], self.reactant[j] = X[i], r, i
                src[j] = (r, i)
            extra += [(r, i, X[i]) for i in range(len(mol)) if i not in cand]
        n_all = n + len(extra)
        R0 = np.vstack([R0] + [e[2][None] for e in extra]) if extra else R0
        P1 = np.vstack([P1] + [e[2][None] for e in extra]) if extra else P1
        group = np.r_[group, [e[0] for e in extra]].astype(int)
        self.reactant = np.r_[self.reactant, [e[1] for e in extra]].astype(int)
        els += [self.reactants[e[0]].elements[e[1]] for e in extra]
        self.elements = els
        rname = {(r, i): j for j, (r, i) in src.items()}
        rname.update({(e[0], e[1]): n + k for k, e in enumerate(extra)})
        # bonds: order before (in the reactants) and after (in the products), 0 when absent; aromatic as double
        o0, o1 = {}, {}
        for r, mol in enumerate(self.reactants):
            for (i, j), o in zip(mol.bonds.tolist(), mol.orders.tolist()):
                a, b = rname.get((r, i)), rname.get((r, j))
                if a is not None and b is not None:
                    o0[(min(a, b), max(a, b))] = 2 if o == 4 else o
        for k, p in enumerate(self.products):
            for (i, j), o in zip(p.bonds.tolist(), p.orders.tolist()):
                a, b = pidx[(k, i)], pidx[(k, j)]
                o1[(min(a, b), max(a, b))] = 2 if o == 4 else o
        pairs = sorted(set(o0) | set(o1))
        self.pairs = np.array(pairs, int).reshape(-1, 2)
        self.o0 = np.array([o0.get(q, 0) for q in pairs], float)
        self.o1 = np.array([o1.get(q, 0) for q in pairs], float)
        self.changes = [(a, b, int(x), int(y)) for (a, b), x, y in zip(pairs, self.o0, self.o1) if x != y]
        # atoms that only one side has: product atoms from nowhere grow in, reactant atoms no product keeps drift
        # off and shrink away
        self.born = group < 0
        self.lost = np.arange(n_all) >= n
        cen = R0.mean(0)
        for j in np.flatnonzero(self.lost):
            d = R0[j] - cen
            P1[j] = R0[j] + d / max(np.linalg.norm(d), 1e-9) * 4.0
        self.R0, self.P1, self.group = R0, P1, group
        # how the reactants part: along the forming bonds (two reactants), else away from the centre
        nr = len(self.reactants)
        D = np.zeros((nr, 3))
        formed = [(a, b) for (a, b), x, y in zip(pairs, self.o0, self.o1) if x == 0 and y > 0
                  and group[a] >= 0 and group[b] >= 0 and group[a] != group[b]]
        if nr == 2 and formed:
            v = np.mean([(R0[b] - R0[a]) * (1 if group[b] == 1 else -1) for a, b in formed], 0)
            v /= max(np.linalg.norm(v), 1e-9)
            D[0], D[1] = -0.5 * v, 0.5 * v
        else:
            for r in range(nr):
                if (group == r).any():
                    d = R0[group == r].mean(0) - cen
                    D[r] = 0.5 * d / max(np.linalg.norm(d), 1e-9)
        self.D = D
        self.axis = D[1] - D[0] if nr == 2 else np.array([0.0, 0.0, 1.0])
        self.axis = self.axis / max(np.linalg.norm(self.axis), 1e-9)
        # the separation at which the forming bonds are ``contact`` Å long
        self.formed = formed
        if formed:
            ss = np.linspace(0.0, 8.0, 321)
            fa, fb = np.array(formed).T
            L = [float(np.mean(np.linalg.norm((X := self._apart_at(s))[fb] - X[fa], axis=1))) for s in ss]
            self.s_contact = float(ss[int(np.argmin(np.abs(np.array(L) - self.contact)))])
        else:
            self.s_contact = 0.0
        bonds = self.pairs
        orders = np.maximum(self.o1, self.o0).astype(int)
        self.molecule = Molecule(els, P1, bonds, np.clip(orders, 1, 3), name="reaction")
        self.radii, _ = _radii(self.molecule, "ball-and-stick", 1.0)
        self.colors = _colors(self.molecule, "element")

    def __repr__(self):
        nm = lambda m: m.name or m.formula()  # noqa: E731
        return f"Reaction3D({' + '.join(map(nm, self.reactants))} -> {' + '.join(map(nm, self.products))})"

    def __len__(self):
        return len(self.elements)

    # -------------------------------------------------------- where the atoms are
    def _apart_at(self, s: float, turn: float = 0.0) -> np.ndarray:
        """The reactants rigid, ``s`` Å further apart than in the product, each turned ``turn`` degrees about the
        approach axis (the reactants in opposite senses)."""
        X = self.R0.copy()
        for r in range(len(self.D)):
            sel = self.group == r
            if not sel.any():
                continue
            if turn:
                a = np.radians(turn * (0.5 if r == 0 else -0.5))
                k = self.axis
                K = np.array([[0, -k[2], k[1]], [k[2], 0, -k[0]], [-k[1], k[0], 0]])
                Rm = np.eye(3) + np.sin(a) * K + (1 - np.cos(a)) * K @ K
                c = X[sel].mean(0)
                X[sel] = (X[sel] - c) @ Rm.T + c
            X[sel] += self.D[r] * s
        return X

    def progress(self, u: float) -> float:
        """How far the bonds have changed at $u$: 0 until ``meet``, 1 from ``done``."""
        return float(_smooth((u - self.meet) / (self.done - self.meet)))

    def positions(self, u: float) -> np.ndarray:
        """The atoms at $u$, an $(n, 3)$ array in Å."""
        u = float(u)
        if u >= self.done:
            return self.P1.copy()
        if u <= self.meet:
            g = float(_smooth(u / self.meet)) if self.meet > 0 else 1.0
            s = self.s_contact + (self.apart - self.s_contact) * (1 - g)
            return self._apart_at(s, self.twist * (1 - g) ** 2)
        w = self.progress(u)
        return self._apart_at(self.s_contact * (1 - w)) * (1 - w) + self.P1 * w

    def atom_radii(self, u: float) -> np.ndarray:
        """Ball radii (Å, ball-and-stick) at $u$: atoms only a product has grow in, those it loses shrink away."""
        w = self.progress(u)
        return self.radii * np.where(self.born, w, np.where(self.lost, 1 - w, 1.0))

    def orders(self, u: float) -> np.ndarray:
        """The bonds' (``pairs``) fractional orders at $u$."""
        w = self.progress(u)
        return self.o0 + (self.o1 - self.o0) * w

    def sticks(self, u: float, radius: float = _RB):
        """The half-bond sticks at $u$ as (a, b, r, off), the way chem.World draws them.

        Each runs from atom a towards b, with radius r (Å) and offset across the bond in units of r. A bond forming grows from nothing, a double bond becoming single
        merges its second stick into the first."""
        o = np.clip(self.orders(u), 0.0, 3.0)
        lo = np.floor(o).astype(int)
        hi = np.minimum(lo + 1, 3)
        f = (o - lo)[:, None, None]
        S = _SLOTS[lo] * (1 - f) + _SLOTS[hi] * f  # (B, 3, 2)
        r, lat = S[..., 0] * radius, S[..., 1] * radius
        keep = r > 1e-4
        bi, si = np.nonzero(keep)
        i, j = self.pairs[bi, 0], self.pairs[bi, 1]
        rr, ll = r[bi, si], lat[bi, si]
        off = ll / np.maximum(rr, 1e-9)
        return np.r_[i, j], np.r_[j, i], np.r_[rr, rr], np.r_[off, off]

    def molecule_at(self, u: float) -> Molecule:
        r"""The atoms at $u$ as a molecule (bonds of order $\ge \tfrac{1}{2}$ there, rounded), for :func:`chem.draw`."""
        o = self.orders(u)
        k = o >= 0.5
        return Molecule(self.elements, self.positions(u), self.pairs[k], np.clip(np.rint(o[k]), 1, 3).astype(int),
                        name=f"reaction at {u:.2f}")


def reaction3d(reactants, products=None, mapping: dict | None = None, apart: float = 7.0, contact: float = 2.3,
               twist: float = 35.0, meet: float = 0.5, done: float = 0.8) -> Reaction3D:
    """Build a reaction in 3D from a reaction scheme, or from reactant and product molecules.

    ``reactants`` is a :func:`chem.reaction <splinx.chem.reaction>` (its atom
    mapping is used) or a list of molecules with ``products``; ``apart``: Å further apart than in the product at
    $u = 0$; ``contact``: Å the forming bonds are long when the atoms start to move (``meet``); ``done``: the $u$ at which
    the product is complete; ``twist``: degrees the reactants turn into place on the way in."""
    if products is None:
        rxn = reactants
        if not hasattr(rxn, "reactants") or not hasattr(rxn, "mapping"):
            raise TypeError("reaction3d(rxn) takes a chem.reaction, or reaction3d(reactants, products)")
        reactants, products = rxn.reactants, rxn.products
        mapping = rxn.mapping if mapping is None else mapping
    return Reaction3D(reactants, products, mapping, apart, contact, twist, meet, done)
