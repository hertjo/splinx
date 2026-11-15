"""Atom mapping, which atom of the reactants becomes which atom of the products.

A reaction scheme only lists molecules; to animate it, or to say which bonds it breaks and forms, each reactant
atom has to be paired with a product atom. This module finds that pairing, and is used by
:attr:`splinx.chem.Reaction.mapping`, :meth:`splinx.chem.Reaction.changes` and the reaction animations in 2D and 3D.

Atoms pair up by element along the bond graphs: a greedy common-substructure growth from every seed pair, keeping
the mapping that changes the fewest bonds, then improved by swapping atoms of one element while that changes
fewer. Hydrogens follow their heavy atoms. From a mapping, :func:`changes` lists the bonds broken, formed and
changed in order.

Atoms are named ``(molecule index, atom index)`` on their side.
"""
from __future__ import annotations

import numpy as np

__all__: list = []  # chem.atommap.<name>: used by Reaction.mapping and Reaction.changes

BROKEN = 2.0   # cost of a bond broken or formed (an order change costs its difference)


class Graph:
    """The molecules of one side of a reaction as one graph, atoms numbered through, with ``names[i]`` giving (molecule, atom)."""

    def __init__(self, mols):
        self.el, self.names, self.nb = [], [], []
        self.bonds = {}
        for m, mol in enumerate(mols):
            off = len(self.el)
            self.el += list(mol.elements)
            self.names += [(m, i) for i in range(len(mol))]
            self.nb += [dict() for _ in range(len(mol))]
            for (a, b), o in zip(mol.bonds.tolist(), mol.orders.tolist()):
                w = 1.5 if o == 4 else float(o)
                a, b = a + off, b + off
                self.nb[a][b] = self.nb[b][a] = w
                self.bonds[(min(a, b), max(a, b))] = w
        self.n = len(self.el)
        self.index = {nm: i for i, nm in enumerate(self.names)}
        self.heavy = np.array([e != "H" for e in self.el], bool)
        self.inv = self._invariants()

    def _invariants(self, rounds: int = 3) -> list:
        """Per atom, per round, a label of its neighbourhood (Morgan-style): element and degrees, then the sorted
        labels of its neighbours with the bond orders."""
        cur = [hash((e, sum(self.heavy[j] for j in self.nb[i]), len(self.nb[i]))) for i, e in enumerate(self.el)]
        out = [[c] for c in cur]
        for _ in range(rounds - 1):
            cur = [hash((cur[i], tuple(sorted((cur[j], o) for j, o in self.nb[i].items())))) for i in range(self.n)]
            for i in range(self.n):
                out[i].append(cur[i])
        return out


def _similar(R: Graph, P: Graph, r: int, p: int) -> int:
    return sum(1 for a, b in zip(R.inv[r], P.inv[p]) if a == b)


def cost(R: Graph, P: Graph, m: dict) -> float:
    """The number of bond changes a mapping implies.

    ``m`` maps reactant atoms to product atoms. Broken and formed bonds count :data:`BROKEN` each, and an order change
    counts the difference of the orders."""
    c = 0.0
    seen = set()
    for (a, b), o in R.bonds.items():
        pa, pb = m.get(a), m.get(b)
        if pa is not None and pb is not None:
            k = (min(pa, pb), max(pa, pb))
            o2 = P.bonds.get(k)
            if o2 is not None:
                seen.add(k)
                c += abs(o - o2)
                continue
        c += BROKEN
    c += BROKEN * sum(1 for k in P.bonds if k not in seen)
    return c


def _grow(R: Graph, P: Graph, m: dict, inv: dict, heavy_only: bool = True):
    """Extend ``m`` along the bonds from every mapped pair: unmapped neighbours of one element are paired, those whose
    bond order and neighbourhood agree first."""
    queue = list(m.items())
    while queue:
        r, p = queue.pop(0)
        rn = sorted((j for j in R.nb[r] if j not in m and (R.heavy[j] or not heavy_only)),
                    key=lambda j: (-R.nb[r][j], j))
        for j in rn:
            cands = [q for q in P.nb[p] if q not in inv and P.el[q] == R.el[j]]
            if not cands:
                continue
            q = max(cands, key=lambda q: (P.nb[p][q] == R.nb[r][j], _similar(R, P, j, q), -abs(P.nb[p][q] -
                                                                                              R.nb[r][j]), -q))
            m[j], inv[q] = q, j
            queue.append((j, q))


def _complete(R: Graph, P: Graph, m: dict, fixed=()):
    """Every heavy atom that can be paired, by growing from the best remaining seed; then the hydrogens: each
    heavy pair's hydrogens with each other, the rest by element."""
    inv = {p: r for r, p in m.items()}
    while True:
        best = None
        for r in range(R.n):
            if r in m or not R.heavy[r]:
                continue
            for p in range(P.n):
                if p in inv or P.el[p] != R.el[r]:
                    continue
                # prefer atoms next to mapped atoms whose partners are next to each other
                link = sum(1 for j in R.nb[r] if j in m and m[j] in P.nb[p])
                key = (link, _similar(R, P, r, p), -r, -p)
                if best is None or key > best[0]:
                    best = (key, r, p)
        if best is None:
            break
        _, r, p = best
        m[r], inv[p] = p, r
        _grow(R, P, m, inv)
    for r, p in list(m.items()):  # hydrogens on paired heavy atoms
        if not R.heavy[r]:
            continue
        hr = [j for j in R.nb[r] if not R.heavy[j] and j not in m]
        hp = [q for q in P.nb[p] if not P.heavy[q] and q not in inv]
        for j, q in zip(sorted(hr), sorted(hp)):
            m[j], inv[q] = q, j
    for r in range(R.n):  # the rest by element (protons that move)
        if r in m:
            continue
        for p in range(P.n):
            if p not in inv and P.el[p] == R.el[r]:
                m[r], inv[p] = p, r
                break
    return m


def _improve(R: Graph, P: Graph, m: dict, fixed=frozenset(), passes: int = 4) -> dict:
    """Swap the partners of two atoms of one element (or move one to an unpaired atom) while the bond changes
    get fewer."""
    best = cost(R, P, m)

    def trials(e):
        rs = [r for r in range(R.n) if R.el[r] == e and r not in fixed]
        used = set(m.values())
        free = [p for p in range(P.n) if P.el[p] == e and p not in used]
        for x, a in enumerate(rs):
            for b in rs[x + 1:]:
                if m.get(a) != m.get(b):
                    t = dict(m)
                    for r, p in ((a, m.get(b)), (b, m.get(a))):
                        if p is None:
                            t.pop(r, None)
                        else:
                            t[r] = p
                    yield t
            for p in free:
                t = dict(m)
                t[a] = p
                yield t

    for _ in range(passes):
        better = False
        for e in sorted(set(R.el)):
            for t in trials(e):
                c = cost(R, P, t)
                if c < best - 1e-9:
                    m, best, better = t, c, True
                    break
        if not better:
            break
    return m


def atom_map(reactants, products, fixed: dict | None = None, seeds: int = 48) -> dict:
    """Pair the atoms of reactants and products of the same element so that the fewest bonds change.

    Returns ``{(reactant, atom): (product, atom)}``. ``fixed`` gives pairs by hand, which are kept."""
    R, P = Graph(reactants), Graph(products)
    start = {}
    for k, v in (fixed or {}).items():
        r, p = R.index.get(tuple(k)), P.index.get(tuple(v))
        if r is None or p is None:
            raise KeyError(f"mapping {k} → {v}: no such atom (atoms are (molecule index, atom index))")
        if R.el[r] != P.el[p]:
            raise ValueError(f"mapping {k} → {v} pairs {R.el[r]} with {P.el[p]}")
        start[r] = p
    pairs = [(r, p) for r in range(R.n) if R.heavy[r] and r not in start for p in range(P.n)
             if P.el[p] == R.el[r] and p not in start.values()]
    pairs.sort(key=lambda rp: (-_similar(R, P, *rp), rp))
    tries = []
    for r, p in [(None, None)] + pairs[:seeds]:
        m = dict(start)
        if r is not None:
            m[r] = p
        _grow(R, P, m, {q: s for s, q in m.items()})
        _complete(R, P, m)
        tries.append((cost(R, P, m), len(tries), m))
    tries.sort(key=lambda t: (t[0], t[1]))
    best = None
    for c, _, m in tries[:3]:
        m = _improve(R, P, m, frozenset(start))
        c = cost(R, P, m)
        if best is None or c < best[0] - 1e-9:
            best = (c, m)
    return {R.names[r]: P.names[p] for r, p in sorted(best[1].items())}


def changes(reactants, products, mapping: dict) -> dict:
    """The bonds a mapping changes, as broken, formed and changed in order.

    ``broken`` lists pairs of reactant atoms, ``formed`` pairs of product atoms, and ``order`` entries
    ``((reactant atom, reactant atom), old order, new order)``."""
    R, P = Graph(reactants), Graph(products)
    m = {R.index[k]: P.index[v] for k, v in mapping.items()}
    out = {"broken": [], "formed": [], "order": []}
    seen = set()
    for (a, b), o in sorted(R.bonds.items()):
        pa, pb = m.get(a), m.get(b)
        k = (min(pa, pb), max(pa, pb)) if pa is not None and pb is not None else None
        o2 = P.bonds.get(k) if k else None
        if o2 is None:
            out["broken"].append((R.names[a], R.names[b]))
        else:
            seen.add(k)
            if o2 != o:
                out["order"].append(((R.names[a], R.names[b]), _o(o), _o(o2)))
    for k in sorted(P.bonds):
        if k not in seen:
            out["formed"].append((P.names[k[0]], P.names[k[1]]))
    return out


def _o(w: float):
    return 4 if w == 1.5 else int(w)
