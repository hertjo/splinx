r"""2D drawings of molecules that cannot be drawn flat, the way textbooks draw them.

Some molecules (helicenes, cages, bridged ring systems) have no clean flat depiction, and the one a database
supplies may put atoms on top of each other. This module detects such drawings, redraws them from the 3D conformer
and adds the crossings and stereo wedges a textbook figure shows. A molecule's own 2D layout
(:class:`~splinx.chem.Molecule`) falls back on it when the stored depiction is bad, so every drawing in the pack
benefits.

* :func:`layout_problems` finds a bad 2D drawing: atoms nearly on top of each other, an atom inside a ring it isn't
  part of, many bonds crossing (PubChem's depiction of hexahelicene draws its terminal rings over the first ones).
* :func:`relaxed_layout` draws such a molecule from its 3D conformer instead: projected onto its best plane, then
  relaxed towards textbook geometry (rings regular polygons, bonds one length, $120^\circ$ between neighbours) while the
  projection's stacking (which ring lies over which) stays.
* :func:`crossings` lists the bonds that cross on the page, so the one behind can be drawn broken around the one in
  front (as in knot diagrams); :func:`stereo_bonds` picks wedges and hashes at stereocentres from the conformer's
  chirality (or keeps the bonds a record's own wedge flags mark).
"""
from __future__ import annotations

import numpy as np

__all__: list = []  # helpers of the 2D drawing: chem.layout.<name>, not sx.<name>


def neighbours(n: int, bonds) -> list:
    """Return each of the ``n`` atoms' bonded neighbours, as one list of atom indices per atom."""
    nb = [[] for _ in range(n)]
    for a, b in np.asarray(bonds, int).reshape(-1, 2).tolist():
        nb[a].append(b)
        nb[b].append(a)
    return nb


def ring_through(nb, i, j, heavy, longest=8):
    """Return the atoms of the smallest ring through bond $i$–$j$, or None when the bond is in no ring.

    The ring is a shortest path from $j$ to $i$ avoiding that bond."""
    prev = {j: None}
    frontier = [j]
    for _ in range(longest - 1):
        nxt = []
        for v in frontier:
            for w in nb[v]:
                if w in prev or not heavy[w] or (v == j and w == i):
                    continue
                prev[w] = v
                if w == i:
                    path, p = [], i
                    while p is not None:
                        path.append(p)
                        p = prev[p]
                    return np.array(path)
                nxt.append(w)
        frontier = nxt
    return None


def small_rings(nb, bonds, heavy, longest=8) -> list:
    """Return the smallest ring through each heavy bond (each ring once), as atom index arrays in ring order."""
    seen, out = set(), []
    for i, j in np.asarray(bonds, int).reshape(-1, 2).tolist():
        if not (heavy[i] and heavy[j]):
            continue
        r = ring_through(nb, i, j, heavy, longest)
        if r is not None and frozenset(r.tolist()) not in seen:
            seen.add(frozenset(r.tolist()))
            out.append(r)
    return out


def _cross2(a, b):
    return a[..., 0] * b[..., 1] - a[..., 1] * b[..., 0]


def _candidate_pairs(A, B, pad: float) -> np.ndarray:
    """Pairs ($i < j$) of segments from A[k] to B[k] whose bounding boxes (grown by pad) overlap."""
    lo, hi = np.minimum(A, B) - pad, np.maximum(A, B) + pad
    m = len(A)
    if m < 2:
        return np.zeros((0, 2), int)
    if m <= 700:
        i, j = np.triu_indices(m, 1)
    else:  # a grid of cells one median segment wide: only segments sharing a cell are compared
        cell = max(float(np.median(np.linalg.norm(B - A, axis=1))), pad, 1e-6)
        c0, c1 = np.floor(lo / cell).astype(int), np.floor(hi / cell).astype(int)
        buckets: dict = {}
        for k in range(m):
            for gx in range(c0[k, 0], c1[k, 0] + 1):
                for gy in range(c0[k, 1], c1[k, 1] + 1):
                    buckets.setdefault((gx, gy), []).append(k)
        pairs = set()
        for ks in buckets.values():
            for x in range(len(ks)):
                for y in range(x + 1, len(ks)):
                    pairs.add((ks[x], ks[y]) if ks[x] < ks[y] else (ks[y], ks[x]))
        if not pairs:
            return np.zeros((0, 2), int)
        i, j = np.array(sorted(pairs)).T
    keep = np.all((lo[i] <= hi[j]) & (lo[j] <= hi[i]), axis=1)
    return np.stack([i[keep], j[keep]], 1)


def crossings(P, bonds, skip=None, near: float = 0.0):
    """Find the bonds that cross on the page, so the one behind can be drawn broken around the one in front.

    Returns pairs (a $(K, 2)$ array) of bond indices that share no atom and whose segments (``P`` an $(N, 2)$
    array) intersect, with where along each (``t`` a $(K, 2)$ array, 0 at the bond's first atom). ``near`` > 0: also pairs passing within
    that distance (the lines of a double bond), with t at their closest approach. ``skip``: atoms (bool (N,)) whose
    bonds do not count."""
    P = np.asarray(P, float)[:, :2]
    bonds = np.asarray(bonds, int).reshape(-1, 2)
    idx = np.arange(len(bonds))
    if skip is not None and len(bonds):
        idx = idx[~(skip[bonds[:, 0]] | skip[bonds[:, 1]])]
    empty = (np.zeros((0, 2), int), np.zeros((0, 2)))
    if len(idx) < 2:
        return empty
    bb = bonds[idx]
    A, B = P[bb[:, 0]], P[bb[:, 1]]
    pr = _candidate_pairs(A, B, near)
    if not len(pr):
        return empty
    i, j = pr[:, 0], pr[:, 1]
    share = (bb[i, 0] == bb[j, 0]) | (bb[i, 0] == bb[j, 1]) | (bb[i, 1] == bb[j, 0]) | (bb[i, 1] == bb[j, 1])
    i, j = i[~share], j[~share]
    r, s, qp = B[i] - A[i], B[j] - A[j], A[j] - A[i]
    den = _cross2(r, s)
    ok = np.abs(den) > 1e-12
    dd = np.where(ok, den, 1.0)
    t, v = _cross2(qp, s) / dd, _cross2(qp, r) / dd
    eps = 1e-6
    hit = ok & (t > eps) & (t < 1 - eps) & (v > eps) & (v < 1 - eps)
    T = np.stack([t, v], 1)
    if near > 0:  # closest approach of the rest: the nearest end point to the other segment
        rest = ~hit
        if rest.any():
            ii, jj = i[rest], j[rest]
            best = np.full(rest.sum(), np.inf)
            tb = np.zeros((rest.sum(), 2))
            for p, a0, a1, which, own in ((A[ii], A[jj], B[jj], 1, 0.0), (B[ii], A[jj], B[jj], 1, 1.0),
                                          (A[jj], A[ii], B[ii], 0, 0.0), (B[jj], A[ii], B[ii], 0, 1.0)):
                d = a1 - a0
                w = np.clip(np.einsum("ij,ij->i", p - a0, d) / np.maximum(np.einsum("ij,ij->i", d, d), 1e-18), 0, 1)
                dist = np.linalg.norm(a0 + d * w[:, None] - p, axis=1)
                upd = dist < best
                best = np.where(upd, dist, best)
                tb[upd, which] = w[upd]
                tb[upd, 1 - which] = own
            close = best < near
            sel = np.flatnonzero(rest)[close]
            hit[sel] = True
            T[sel] = tb[close]
    return np.stack([idx[i[hit]], idx[j[hit]]], 1), T[hit]


def _close_pairs(P, r: float) -> np.ndarray:
    """Pairs ($i < j$) of points closer than $r$."""
    n = len(P)
    if n < 2:
        return np.zeros((0, 2), int)
    if n <= 1500:
        d = np.linalg.norm(P[:, None] - P[None], axis=-1)
        i, j = np.nonzero(np.triu(d < r, 1))
        return np.stack([i, j], 1)
    g = np.floor(P / r).astype(int)
    buckets: dict = {}
    for k, key in enumerate(map(tuple, g.tolist())):
        buckets.setdefault(key, []).append(k)
    out = []
    for (gx, gy), ks in buckets.items():
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                for b in buckets.get((gx + dx, gy + dy), ()):
                    for a in ks:
                        if a < b and np.hypot(*(P[a] - P[b])) < r:
                            out.append((a, b))
    return np.array(out, int).reshape(-1, 2)


def _inside(pts, poly) -> np.ndarray:
    """Which points lie strictly inside the polygon (even-odd rule)."""
    x, y = pts[:, 0][:, None], pts[:, 1][:, None]
    x0, y0 = poly[:, 0][None], poly[:, 1][None]
    x1, y1 = np.roll(poly[:, 0], -1)[None], np.roll(poly[:, 1], -1)[None]
    cond = (y0 > y) != (y1 > y)
    xs = x0 + (y - y0) * (x1 - x0) / np.where(y1 != y0, y1 - y0, 1.0)
    return (cond & (x < xs)).sum(1) % 2 == 1


def bond_length(P, bonds, heavy) -> float:
    """Return the median length of the bonds between heavy atoms in the drawing ``P`` (all bonds if there are none)."""
    b = np.asarray(bonds, int).reshape(-1, 2)
    hb = b[heavy[b[:, 0]] & heavy[b[:, 1]]] if len(b) else b
    hb = hb if len(hb) else b
    if not len(hb):
        return 1.0
    L = float(np.median(np.linalg.norm(P[hb[:, 0], :2] - P[hb[:, 1], :2], axis=1)))
    return L if L > 1e-9 else 1.0


def layout_problems(P, bonds, heavy) -> dict:
    """Report what is wrong with a 2D drawing, heavy atoms only.

    ``P`` is an $(N, 2)$ array. The report gives ``close`` pairs of atoms nearer than 0.4 bond
    lengths, ``inside`` atoms inside a ring they aren't on (overlapping rings), ``crossings`` of bonds."""
    P = np.asarray(P, float)[:, :2]
    heavy = np.asarray(heavy, bool)
    bonds = np.asarray(bonds, int).reshape(-1, 2)
    L = bond_length(P, bonds, heavy)
    hv = np.flatnonzero(heavy)
    close = len(_close_pairs(P[hv], 0.4 * L))
    nb = neighbours(len(P), bonds)
    inside = 0
    for ring in small_rings(nb, bonds, heavy):
        poly = P[ring]
        lo, hi = poly.min(0), poly.max(0)
        cand = hv[np.all((P[hv] > lo) & (P[hv] < hi), axis=1)]
        cand = cand[~np.isin(cand, ring)]
        if len(cand):
            inside += int(_inside(P[cand], poly).sum())
    pairs, _ = crossings(P, bonds, skip=~heavy)
    return {"close": close, "inside": inside, "crossings": len(pairs)}


def _score(problems: dict) -> int:
    return 3 * problems["close"] + problems["inside"] + problems["crossings"]


def is_bad(problems: dict) -> bool:
    """Tell whether a drawing should be redone because atoms overlap, rings overlap or many bonds cross.

    A crossing or two and
    one bridge over a ring are how textbooks draw bridged molecules (morphine, artemisinin): those stay."""
    return problems["close"] >= 2 or problems["inside"] >= 3 or problems["crossings"] > 4


def better(new: dict, old: dict) -> bool:
    """Tell whether a redrawn layout has fewer problems than the one it would replace."""
    return _score(new) < _score(old)


def _ideal_angle(deg: int) -> float:
    return 2 * np.pi / 3 if deg <= 3 else 2 * np.pi / deg


def relaxed_layout(coords, bonds, heavy, iters: int = 300, anchor: float = 0.02, repel: float = 0.3) -> np.ndarray:
    r"""Draw a molecule in 2D from its 3D conformer, keeping which ring lies over which.

    The result is an $(N, 2)$ array: the conformer projected onto the heavy atoms' best plane (looking down a helix's
    axis), then relaxed towards textbook geometry — each small ring a regular polygon, every bond the median bond
    length, neighbours $120^\circ$ apart ($90^\circ$ around four) in the order the projection shows them — with atoms that land on
    top of each other pushed apart (closer than ``repel`` bond lengths), every atom pulled a little (``anchor``) back
    towards its projection so the drawing keeps the conformer's shape. Nothing is mirrored or flipped over, so rings stacked in 3D stay stacked in the
    same order. Centred on the heavy atoms, in Å."""
    X = np.asarray(coords, float)
    heavy = np.asarray(heavy, bool)
    bonds = np.asarray(bonds, int).reshape(-1, 2)
    n = len(X)
    use = heavy if heavy.sum() >= 3 else np.ones(n, bool)
    X = X - X[use].mean(0)
    _, _, Vt = np.linalg.svd(X[use], full_matrices=True)
    P = X @ Vt[:2].T
    if n < 3 or not len(bonds):
        return P
    nb = neighbours(n, bonds)
    l3 = np.linalg.norm(X[bonds[:, 0]] - X[bonds[:, 1]], axis=1)
    hh = heavy[bonds[:, 0]] & heavy[bonds[:, 1]]
    L = float(np.median(l3[hh])) if hh.any() else float(np.median(l3))
    target = np.where(hh, L, l3)
    blen = {}
    for (a, b), t in zip(bonds.tolist(), target.tolist()):
        blen[(a, b)] = blen[(b, a)] = t
    ci, cj, ct, cw = [], [], [], []

    def add(i, j, t, w):
        ci.append(i), cj.append(j), ct.append(t), cw.append(w)

    for (a, b), t in zip(bonds.tolist(), target.tolist()):
        add(a, b, t, 1.0)
    rings = small_rings(nb, bonds, heavy)
    in_ring = set()
    for ring in rings:  # a regular polygon: every pair of its atoms at its chord length
        m = len(ring)
        R = L / (2 * np.sin(np.pi / m))
        for x in range(m):
            for y in range(x + 2, m):
                if x == 0 and y == m - 1:
                    continue
                k = min(y - x, m - (y - x))
                add(int(ring[x]), int(ring[y]), 2 * R * np.sin(k * np.pi / m), 0.6)
        for x in range(m):
            in_ring.add((int(ring[x]), frozenset((int(ring[x - 1]), int(ring[(x + 1) % m])))))
    for c in range(n):  # angles around each atom, in the order the projection shows its neighbours
        ns = nb[c]
        if len(ns) < 2:
            continue
        ang = np.arctan2(*(P[ns] - P[c]).T[::-1])
        order = [ns[k] for k in np.argsort(ang)]
        deg = len(order)
        pairs = [(order[k], order[(k + 1) % deg]) for k in range(deg if deg > 2 else 1)]
        for p, q in pairs:
            if (c, frozenset((p, q))) in in_ring:
                continue
            th = _ideal_angle(deg)
            l1, l2 = blen[(c, p)], blen[(c, q)]
            add(p, q, float(np.sqrt(l1 * l1 + l2 * l2 - 2 * l1 * l2 * np.cos(th))), 0.35)
    ci, cj = np.array(ci), np.array(cj)
    ct, cw = np.array(ct, float), np.array(cw, float)
    bonded = set(map(tuple, np.sort(bonds, 1).tolist()))
    rep = np.zeros((0, 2), int)
    P0 = P.copy()
    for it in range(iters):
        if it % 25 == 0:  # atoms crowding each other (not bonded): kept apart
            rep = _close_pairs(P, repel * L)
            rep = np.array([p for p in rep.tolist() if tuple(p) not in bonded], int).reshape(-1, 2)
        ii, jj, tt, ww = ci, cj, ct, cw
        if len(rep):
            d = np.linalg.norm(P[rep[:, 0]] - P[rep[:, 1]], axis=1)
            near = d < repel * L
            ii = np.r_[ci, rep[near, 0]]
            jj = np.r_[cj, rep[near, 1]]
            tt = np.r_[ct, np.full(near.sum(), repel * L)]
            ww = np.r_[cw, np.full(near.sum(), 0.3)]
        v = P[jj] - P[ii]
        d = np.maximum(np.linalg.norm(v, axis=1), 1e-9)
        corr = (v * ((d - tt) / d * ww * 0.5)[:, None])
        acc = np.zeros_like(P)
        np.add.at(acc, ii, corr)
        np.add.at(acc, jj, -corr)
        cnt = np.bincount(np.r_[ii, jj], weights=np.r_[ww, ww], minlength=n)
        P = P + acc / np.maximum(cnt, 1.0)[:, None] * 1.6
        if anchor > 0:
            P = P + (P0 - P) * anchor
    P = P - P[use].mean(0)
    return P


def fit_to_drawing(coords, L, use, mirror: bool = True):
    r"""Turn a conformer to lie as close as possible to a 2D drawing laid in the plane, keeping its chirality.

    The conformer is rotated (so its chirality stays) towards the drawing ``L``; the drawing is mirrored
    ($y \mapsto -y$) if that fits better (``mirror=False``: never, the drawing stays as drawn). Returns (turned
    coordinates, the drawing as an $(N, 3)$ array at $z = 0$, $-1$ if mirrored else $1$). The rotation is the
    Kabsch least-squares fit."""
    X = np.asarray(coords, float)
    X = X - X[use].mean(0)
    best = None
    for flip in ((1.0, -1.0) if mirror else (1.0,)):
        Y = np.c_[L[:, 0], flip * L[:, 1], np.zeros(len(L))]
        U, _, Vt = np.linalg.svd(X[use].T @ Y[use])
        d = np.sign(np.linalg.det(Vt.T @ U.T)) or 1.0
        R = Vt.T @ np.diag([1.0, 1.0, d]) @ U.T  # a rotation (det +1): no mirror image of the conformer
        Xr = X @ R.T
        err = float(np.sum((Xr[use] - Y[use]) ** 2))
        if best is None or err < best[0] - 1e-9:
            best = (err, Xr, Y, flip)
    return best[1], best[2], best[3]


# ---------------------------------------------------------------- stereo: wedges and hashes
def _classes(elements, nb, bonds, orders) -> list:
    """Atom classes of the bond graph (iterated neighbourhoods, as Morgan's algorithm): atoms in different classes
    are told apart by constitution alone."""
    n = len(elements)
    order = {}
    for (a, b), o in zip(np.asarray(bonds, int).reshape(-1, 2).tolist(), np.asarray(orders).tolist()):
        order[(a, b)] = order[(b, a)] = o
    lab = [(elements[i], len(nb[i])) for i in range(n)]
    ids = {v: k for k, v in enumerate(sorted(set(lab)))}
    cur = [ids[v] for v in lab]
    for _ in range(n):
        sig = [(cur[i], tuple(sorted((cur[j], order[(i, j)]) for j in nb[i]))) for i in range(n)]
        ids = {v: k for k, v in enumerate(sorted(set(sig)))}
        new = [ids[s] for s in sig]
        if len(ids) == len(set(cur)):
            return new
        cur = new
    return cur


def stereocentres(elements, bonds, orders) -> list:
    r"""Find the tetrahedral stereocentres of a molecule from its constitution.

    These are $\mathrm{sp^3}$ C, Si, P or N with four neighbours told apart by constitution (three, plus
    an implicit hydrogen, when the molecule has no explicit hydrogens)."""
    n = len(elements)
    bonds = np.asarray(bonds, int).reshape(-1, 2)
    orders = np.asarray(orders, int).reshape(-1)
    nb = neighbours(n, bonds)
    cls = _classes(elements, nb, bonds, orders)
    multiple = np.zeros(n, bool)
    for (a, b), o in zip(bonds.tolist(), orders.tolist()):
        if o != 1:
            multiple[a] = multiple[b] = True
    implicit_h = "H" not in elements
    out = []
    for c in range(n):
        if elements[c] not in ("C", "Si", "P", "N") or multiple[c]:
            continue
        k = len(nb[c])
        if not (k == 4 or (k == 3 and implicit_h and elements[c] == "C")):
            continue
        if len({cls[j] for j in nb[c]}) == k:
            out.append(c)
    return out


def _wedge_kind(c, w, nb, P2, P3) -> int:
    """1 (solid wedge: w towards the viewer) or 6 (hashed: away) so the drawing P2 with that wedge shows the
    handedness of the conformer P3 at centre c; 0 if the drawing can't tell."""
    others = [j for j in nb[c] if j != w]
    best, kind = 0.0, 0
    for x in range(len(others)):
        for y in range(x + 1, len(others)):
            p, q = others[x], others[y]
            v2 = np.array([P2[p] - P2[c], P2[q] - P2[c]])
            area = abs(_cross2(v2[0], v2[1]))
            if len(others) == 2 and area < 1e-9:
                continue
            lw = max(float(np.linalg.norm(P2[w] - P2[c])), 1e-9)
            A = np.array([[*(P2[w] - P2[c]), lw], [*v2[0], 0.0], [*v2[1], 0.0]])
            B = np.array([P3[w] - P3[c], P3[p] - P3[c], P3[q] - P3[c]])
            d2, d3 = np.linalg.det(A), np.linalg.det(B)
            if abs(d2) > best and abs(d3) > 1e-6:
                best, kind = abs(d2), 1 if np.sign(d2) == np.sign(d3) else 6
    return kind


def stereo_bonds(elements, bonds, orders, P2, P3=None, flags=None) -> list:
    """Choose wedges and hashes for a 2D drawing from the conformer's chirality or a record's own wedge flags.

    For a drawing ``P2`` (an $(N, 2)$ array) it returns (bond index, narrow-end atom, 1 solid or 6 hashed).
    ``flags`` (one per bond): a
    record's wedge flags (1 / 6, narrow end the bond's first atom; negative: its second) — those bonds are kept,
    their kind recomputed from the conformer P3 when there is one. Without flags: one wedge per stereocentre from
    P3's chirality, the wide end at a substituent (a chain atom, else a hydrogen, which is then written out, else
    a ring atom)."""
    bonds = np.asarray(bonds, int).reshape(-1, 2)
    n = len(elements)
    P2 = np.asarray(P2, float)[:, :2]
    has3d = P3 is not None and len(P3) == n and np.ptp(np.asarray(P3)[:, 2]) > 1e-3 if n else False
    nb = neighbours(n, bonds)
    out = []
    if flags is not None and np.any(flags):
        for k in np.flatnonzero(flags):
            f = int(flags[k])
            c, w = (bonds[k, 0], bonds[k, 1]) if f > 0 else (bonds[k, 1], bonds[k, 0])
            kind = abs(f)
            if kind not in (1, 6):
                continue
            if has3d and len(nb[c]) >= 3:
                kind = _wedge_kind(c, w, nb, P2, P3) or kind
            out.append((int(k), int(c), kind))
        return out
    if not has3d or not len(bonds):
        return out
    orders = np.asarray(orders, int).reshape(-1)
    centres = stereocentres(elements, bonds, orders)
    if not centres:
        return out
    from .structures import bridges as _bridges

    bridges = _bridges(n, bonds)
    index = {}
    for k, (a, b) in enumerate(bonds.tolist()):
        index[(a, b)] = index[(b, a)] = k
    is_centre = np.zeros(n, bool)
    is_centre[centres] = True
    used = set()
    for c in centres:
        cand = []
        for w in nb[c]:
            k = index[(c, w)]
            if k in used or orders[k] != 1:
                continue
            ring = k not in bridges
            h = elements[w] == "H"
            score = (3 if ring else 1 if h else 0) + (1 if is_centre[w] else 0)
            cand.append((score, len(nb[w]), w, k))
        if not cand:
            continue
        for _, _, w, k in sorted(cand):
            kind = _wedge_kind(c, w, nb, P2, P3)
            if kind:
                out.append((k, c, kind))
                used.add(k)
                break
    return out
