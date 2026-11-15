r"""Exact solvers behind the transport tools, for the assignment problem and the transportation problem.

Both solvers are pure numpy and deterministic, and both return dual certificates. The linear assignment problem is
solved by Jonker–Volgenant (column reduction, augmenting row reduction, shortest augmenting paths) and the
transportation problem by the network simplex on its spanning-tree bases. :mod:`ot` calls them for exact plans.

    col, u, v = assignment(C)           # row i goes to column col[i]; the duals are tight on the matching
    P, u, v = transport_simplex(a, b, C)

A plan with duals satisfying $u_i + v_j \le C_{ij}$ everywhere, with equality wherever the plan is positive, is
optimal: then $\sum_i a_i u_i + \sum_j b_j v_j$ equals the cost."""
from __future__ import annotations

import numpy as np

INF = np.inf


def _lapjv_square(C: np.ndarray):
    """Jonker–Volgenant on a square cost matrix: (x, u, v) with x[i] the column of row i."""
    n = C.shape[0]
    x = np.full(n, -1, np.int64)
    y = np.full(n, -1, np.int64)
    # column reduction: every column to its cheapest row (last columns first), prices v = column minima
    v = C.min(0).copy()
    imin = C.argmin(0)
    for j in range(n - 1, -1, -1):
        i = imin[j]
        if x[i] < 0:
            x[i], y[j] = j, i
    free = [i for i in range(n) if x[i] < 0]
    # reduction transfer: an assigned row passes its slack to its column
    asg = np.flatnonzero(x >= 0)
    if len(asg) and n > 1:
        R = C[asg] - v[None]
        R[np.arange(len(asg)), x[asg]] = INF
        v[x[asg]] -= R.min(1)
    # augmenting row reduction, two passes (bounded: with real costs it can creep in tiny steps)
    for _ in range(2):
        k, newfree, q, budget = 0, [], list(free), 2 * n
        while k < len(q):
            if budget <= 0:
                newfree += q[k:]
                break
            budget -= 1
            i = q[k]
            k += 1
            r = C[i] - v
            j1 = int(np.argmin(r))
            u1 = r[j1]
            r[j1] = INF
            j2 = int(np.argmin(r))
            u2 = r[j2]
            i0 = y[j1]
            if u1 < u2:
                v[j1] -= u2 - u1
            elif i0 >= 0:
                j1 = j2
                i0 = y[j1]
            x[i], y[j1] = j1, i
            if i0 >= 0:
                x[i0] = -1
                if u1 < u2:
                    k -= 1
                    q[k] = i0
                else:
                    newfree.append(i0)
        free = newfree
    # shortest augmenting paths (Dijkstra on reduced costs C − u − v) for the rows still free
    minv, cur, mask = np.empty(n), np.empty(n), np.empty(n)
    lt = np.empty(n, bool)
    way = np.empty(n, np.int64)
    dist = np.empty(n)
    for f in free:
        np.subtract(C[f], v, out=minv)
        way.fill(-1)
        mask.fill(0.0)
        order = []
        while True:
            j = int(np.argmin(minv))
            delta = minv[j]
            dist[j] = delta
            if y[j] < 0:
                break
            order.append(j)
            minv[j] = INF
            mask[j] = INF
            i = y[j]
            np.subtract(C[i], v, out=cur)
            cur += delta - (C[i, j] - v[j])
            cur += mask
            np.less(cur, minv, out=lt)
            way[lt] = j
            np.minimum(minv, cur, out=minv)
        if order:
            o = np.array(order)
            v[o] += dist[o] - delta
        while True:
            pj = way[j]
            i = f if pj < 0 else y[pj]
            y[j], x[i] = i, j
            if pj < 0:
                break
            j = pj
    u = C[np.arange(n), x] - v[x]
    return x, u, v


def assignment(C):
    r"""The cheapest one-to-one assignment of the rows of the cost matrix ``C`` ($n \times m$) to columns, with
    duals.

    Returns ``(col, u, v)``: ``col[i]`` is row $i$'s column ($n \le m$; for $n > m$, ``col`` is indexed by column
    instead), and the dual potentials $u$ (n,), $v$ (m,) satisfy $u_i + v_j \le C_{ij}$ with equality on the
    assignment. The worst case is $O(n^3)$; $n = 500$ takes about 0.2 s."""
    C = np.ascontiguousarray(C, float)
    if C.ndim != 2 or not C.size:
        raise ValueError("assignment: a non-empty 2D cost matrix")
    if not np.isfinite(C).all():
        raise ValueError("assignment: costs must be finite")
    n, m = C.shape
    if n > m:
        col_t, v, u = assignment(C.T)
        col = np.full(n, -1, np.int64)
        col[col_t] = np.arange(m)
        return col, u, v
    if n < m:  # rows of zeros make it square: a dummy row takes each unused column
        Cs = np.vstack([C, np.zeros((m - n, m))])
        x, u, v = _lapjv_square(Cs)
        # every unused column (a dummy's) has the largest price; shift it to 0, so v ≤ 0 with v = 0 off the
        # assignment: the duals of "each column at most once", and Σ u + Σ v is the cost
        vm = v[x[n:]].max()
        return x[:n], u[:n] + vm, v - vm
    return _lapjv_square(C)


# ---------------------------------------------------------------- the transportation problem
def _northwest(a, b):
    """A basic feasible plan (northwest corner rule): n + m − 1 cells forming a spanning tree."""
    n, m = len(a), len(b)
    ra, rb = a.astype(float).copy(), b.astype(float).copy()
    cells, vals = [], []
    i = j = 0
    while i < n and j < m:
        q = min(ra[i], rb[j])
        cells.append((i, j))
        vals.append(q)
        ra[i] -= q
        rb[j] -= q
        if i == n - 1 and j == m - 1:
            break
        if (ra[i] <= rb[j] and i < n - 1) or j == m - 1:
            i += 1
        else:
            j += 1
    return cells, vals


def _initial_basis(a, b, C):
    """A starting basis: the northwest corner rule on rows and columns ordered by their cheapest partners (a good
    start for geometric costs), mapped back."""
    ro = np.argsort(C.argmin(1), kind="stable")
    co = np.argsort(np.argsort(ro)[C.argmin(0)], kind="stable")
    cells, vals = _northwest(a[ro], b[co])
    return [(int(ro[i]), int(co[j])) for i, j in cells], vals


def transport_simplex(a, b, C, max_cells: int = 40000, max_pivots: int | None = None):
    r"""The exact optimal transport plan between histograms by the network simplex, with dual potentials.

    ``a`` (n,) and ``b`` (m,) have the same total and ``C`` is the $n \times m$ cost matrix. The simplex runs on
    spanning-tree bases (Dantzig's rule, Bland's rule if it stalls). Returns ``(P, u, v)`` with $P$ the plan and
    $u$, $v$ dual potentials ($u_i + v_j \le C_{ij}$, equality on the basis). Sizes above ``max_cells`` ($n m$
    entries) raise; use :func:`sinkhorn` there."""
    a = np.asarray(a, float).ravel()
    b = np.asarray(b, float).ravel()
    C = np.asarray(C, float)
    n, m = len(a), len(b)
    if C.shape != (n, m):
        raise ValueError(f"transport: costs {C.shape} for histograms of {n} and {m}")
    if n * m > max_cells:
        raise ValueError(f"transport: {n}×{m} is above the exact solver's size cap ({max_cells} cells); "
                         "use sinkhorn(...) for this size")
    if (a < 0).any() or (b < 0).any():
        raise ValueError("transport: histograms must be non-negative")
    sa, sb = a.sum(), b.sum()
    if not sa > 0 or abs(sa - sb) > 1e-9 * max(sa, sb):
        raise ValueError(f"transport: the histograms must have the same positive mass ({sa} vs {sb})")
    b = b * (sa / sb)
    cells, vals = _initial_basis(a, b, C)
    N = n + m
    adj = [dict() for _ in range(N)]  # node → {neighbour: cell id}
    flow = {}
    for k, ((i, j), q) in enumerate(zip(cells, vals)):
        adj[i][n + j] = (i, j)
        adj[n + j][i] = (i, j)
        flow[(i, j)] = q
    tol = 1e-12 * (abs(C).max() + 1.0)
    max_pivots = max_pivots or 50 * (n + m) * max(1, int(np.sqrt(n * m)))
    stall = 0
    last = np.inf
    for it in range(max_pivots + 1):
        # duals from the tree: u_0 = 0, u_i + v_j = C_ij on basic cells (breadth first)
        pot = np.full(N, np.nan)
        parent = np.full(N, -1, np.int64)
        depth = np.zeros(N, np.int64)
        pot[0] = 0.0
        stack = [0]
        order = []
        while stack:
            p = stack.pop()
            order.append(p)
            for q in adj[p]:
                if np.isnan(pot[q]):
                    i, j = adj[p][q]
                    pot[q] = C[i, j] - pot[p]
                    parent[q] = p
                    depth[q] = depth[p] + 1
                    stack.append(q)
        u, v = pot[:n], pot[n:]
        R = C - u[:, None] - v[None]
        cost = sum(C[c] * q for c, q in flow.items())
        if cost < last - tol:
            stall, last = 0, cost
        else:
            stall += 1
        if stall > 2 * (n + m):  # degenerate pivots going nowhere: Bland's rule (first negative cell) from here
            neg = np.flatnonzero(R.ravel() < -tol)
            if not len(neg):
                break
            ie, je = divmod(int(neg[0]), m)
        else:
            k = int(np.argmin(R))
            if R.flat[k] >= -tol:
                break
            ie, je = divmod(k, m)
        # the cycle: entering cell + tree path from column je back to row ie
        p, q = n + je, ie
        left, right = [], []
        while p != q:
            if depth[p] >= depth[q]:
                left.append(p)
                p = parent[p]
            else:
                right.append(q)
                q = parent[q]
        path = left + [p] + right[::-1]  # nodes from column je to row ie
        edges = [adj[path[k]][path[k + 1]] for k in range(len(path) - 1)]
        minus = edges[0::2]  # signs alternate: −, +, −, … (the entering cell is +)
        plus = edges[1::2]
        theta = min(flow[c] for c in minus)
        leave = min((c for c in minus if flow[c] <= theta + tol), key=lambda c: (c[0] * m + c[1]))
        for c in minus:
            flow[c] -= theta
        for c in plus:
            flow[c] += theta
        flow[(ie, je)] = theta
        del flow[leave]
        li, lj = leave
        del adj[li][n + lj]
        del adj[n + lj][li]
        adj[ie][n + je] = (ie, je)
        adj[n + je][ie] = (ie, je)
    else:
        raise RuntimeError("transport: the simplex did not finish (pivot limit)")
    P = np.zeros((n, m))
    for (i, j), q in flow.items():
        P[i, j] = max(q, 0.0)
    return P, u, v
