"""Curvature, developability and paper models of triangle meshes, with a fast way to draw them in a 3D scene.

This module measures and reshapes surfaces given as triangle meshes. It loads meshes from files (and the Stanford
bunny), computes Gaussian curvature as the angle defect, mean curvature from the cotangent Laplacian, principal
curvatures and directions, checks the discrete Gauss–Bonnet theorem, and measures developability: how far each
vertex is from flattening without stretching. On top of that it bends meshes towards developable ones, cuts them
into paper pieces, unfolds and unrolls them, and draws everything into a Scene3D in one rasterised pass. The
operators of :mod:`splinx.math.gp` work on the same ``(V, F)`` arrays.

    V, F = sm.stanford_bunny()                # the Stanford bunny (downloaded once, then cached)
    V, F = sm.load_mesh("part.obj")           # OBJ or ASCII PLY, unused vertices dropped
    K = sm.gaussian_curvature(V, F)           # angle defect over area: 0 where the surface could be flattened
    H = sm.mean_curvature(V, F)               # half the trace of the shape operator (positive on convex parts)
    k1, k2 = sm.principal_curvatures(V, F); d1, d2 = sm.principal_directions(V, F)
    total, two_pi_chi = sm.gauss_bonnet(V, F) # the angle defects (boundary turning included) sum to 2 pi chi
    D = sm.developability(V, F)               # 0 where the normals around a vertex lie on one great circle
    steps = sm.developable_flow(V, F, iterations=300, keep=20)   # snapshots of the mesh bending towards developable
    sm.draw_mesh(S, V, F, values=K)           # rasterised in one go in a Scene3D, coloured and shaded

The Stanford bunny is from the Stanford 3D Scanning Repository (graphics.stanford.edu/data/3Dscanrep), fetched
from the common-3d-test-models mirror; it is not part of this package. Developability follows Stein, Grinspun and
Crane, "Developability of Triangle Meshes" (2018): the smallest eigenvalue of the angle-weighted covariance of a
vertex's face normals."""
from __future__ import annotations

import os
import warnings

import numpy as np

from .. import draw as _draw
from .. import storage
from .theme import _hex_rgb, math_theme

__all__ = ["load_mesh", "stanford_bunny", "face_normals", "vertex_normals", "angle_defect", "vertex_areas",
           "gaussian_curvature", "mean_curvature", "principal_curvatures", "principal_directions",
           "euler_characteristic", "gauss_bonnet", "developability", "developable_flow", "smooth_values",
           "segment_mesh", "flatten_patch", "patch_stretch", "Papercraft", "papercraft", "Unfolding", "unfold", "Unroll", "unroll", "smoothing_flow", "match_shape", "curvature_colors", "draw_mesh"]

BUNNY_URL = "https://raw.githubusercontent.com/alecjacobson/common-3d-test-models/master/data/stanford-bunny.obj"


# ---------------------------------------------------------------- loading
def load_mesh(path: str, normalize: bool = True):
    """Load a triangle mesh from an OBJ or ASCII PLY file.

    Returns ``(V, F)`` with ``V`` of shape $(n, 3)$ and ``F`` of shape $(m, 3)$. Polygons are fanned into triangles
    and vertices that no face uses are dropped. With ``normalize`` the mesh is centred and scaled to fit the cube
    $[-1, 1]^3$."""
    V, F = [], []
    with open(path, encoding="utf-8", errors="replace") as fh:
        first = fh.readline()
        if first.strip() == "ply":
            nv = nf = 0
            line = first
            while not line.startswith("end_header"):
                line = fh.readline()
                if line.startswith("element vertex"):
                    nv = int(line.split()[-1])
                elif line.startswith("element face"):
                    nf = int(line.split()[-1])
            for _ in range(nv):
                V.append([float(x) for x in fh.readline().split()[:3]])
            for _ in range(nf):
                ids = [int(x) for x in fh.readline().split()]
                F += [[ids[1], ids[i], ids[i + 1]] for i in range(2, ids[0])]
        else:
            for line in [first, *fh]:
                if line.startswith("v "):
                    V.append([float(x) for x in line.split()[1:4]])
                elif line.startswith("f "):
                    ids = [int(x.split("/")[0]) for x in line.split()[1:]]
                    ids = [i - 1 if i > 0 else len(V) + i for i in ids]
                    F += [[ids[0], ids[i], ids[i + 1]] for i in range(1, len(ids) - 1)]
    V, F = np.array(V, float), np.array(F, int)
    used = np.unique(F)
    remap = -np.ones(len(V), int)
    remap[used] = np.arange(len(used))
    V, F = V[used], remap[F]
    if normalize:
        V = V - (V.max(0) + V.min(0)) / 2
        V = V / np.abs(V).max()
    return V, F


def stanford_bunny(normalize: bool = True):
    r"""The Stanford bunny as a triangle mesh, downloaded once into the cache.

    It has 35 947 vertices and 69 451 triangles and is open at the bottom, so $\chi = -3$; $y$ points up, as scanned.
    From the Stanford 3D Scanning Repository."""
    folder = storage.cache_dir("models")
    path = os.path.join(folder, "stanford-bunny.obj")
    if not os.path.exists(path):
        import urllib.request
        os.makedirs(folder, exist_ok=True)
        part = path + f".{os.getpid()}.part"
        urllib.request.urlretrieve(BUNNY_URL, part)
        os.replace(part, path)
    return load_mesh(path, normalize)


# ---------------------------------------------------------------- the basics
def _corners(V, F):
    a, b, c = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]
    n = np.cross(b - a, c - a)

    def ang(p, q, r):
        u, w = q - p, r - p
        return np.arctan2(np.linalg.norm(np.cross(u, w), axis=1), np.einsum("ij,ij->i", u, w))
    return n, np.stack([ang(a, b, c), ang(b, c, a), ang(c, a, b)], 1)


def face_normals(V, F) -> np.ndarray:
    n = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
    return n / (np.linalg.norm(n, axis=1, keepdims=True) + 1e-300)


def vertex_normals(V, F) -> np.ndarray:
    """The unit normal at each vertex, the angle-weighted average of the normals of its faces."""
    n, th = _corners(V, F)
    N = n / (np.linalg.norm(n, axis=1, keepdims=True) + 1e-300)
    out = np.zeros_like(V)
    for k in range(3):
        np.add.at(out, F[:, k], N * th[:, k:k + 1])
    return out / (np.linalg.norm(out, axis=1, keepdims=True) + 1e-300)


def _boundary(V, F) -> np.ndarray:
    E = np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], axis=1)
    ue, cnt = np.unique(E, axis=0, return_counts=True)
    b = np.zeros(len(V), bool)
    b[ue[cnt == 1].ravel()] = True
    return b


def angle_defect(V, F) -> np.ndarray:
    r"""The angle defect at each vertex, the discrete Gaussian curvature concentrated there.

    At an interior vertex it is $2\pi - \sum_j \theta_j$ over the angles $\theta_j$ round the vertex; on the boundary
    it is $\pi - \sum_j \theta_j$, the boundary's turning angle. It is zero at a vertex whose star could be
    flattened."""
    _, th = _corners(V, F)
    S = np.zeros(len(V))
    np.add.at(S, F.ravel(), th.ravel())
    return np.where(_boundary(V, F), np.pi, 2 * np.pi) - S


def vertex_areas(V, F) -> np.ndarray:
    """The barycentric area of each vertex, a third of the area of each triangle round it."""
    n = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
    A = np.zeros(len(V))
    np.add.at(A, F.ravel(), np.repeat(np.linalg.norm(n, axis=1) / 6, 3))
    return A


def gaussian_curvature(V, F) -> np.ndarray:
    """The Gaussian curvature at each vertex, its angle defect divided by its area.

    Returns $K$ per vertex; it is $0$ on the boundary, where the defect measures turning instead."""
    K = angle_defect(V, F) / vertex_areas(V, F)
    K[_boundary(V, F)] = 0.0
    return K


def mean_curvature(V, F) -> np.ndarray:
    r"""The mean curvature at each vertex, from the cotangent Laplacian.

    It uses $\Delta x = -2 H n$, so $H$ is positive where the surface is convex (with outward normals), and $0$ on the
    boundary."""
    _, th = _corners(V, F)
    L = np.zeros_like(V)
    for k in range(3):  # the edge opposite corner k, weighted by cot of that corner
        i, j = F[:, (k + 1) % 3], F[:, (k + 2) % 3]
        w = 1.0 / np.tan(np.clip(th[:, k], 1e-6, np.pi - 1e-6))
        d = (V[j] - V[i]) * w[:, None]
        np.add.at(L, i, d)
        np.add.at(L, j, -d)
    L /= (2 * vertex_areas(V, F))[:, None]
    H = -0.5 * np.einsum("ij,ij->i", L, vertex_normals(V, F))
    H[_boundary(V, F)] = 0.0
    return H


def principal_curvatures(V, F):
    r"""The two principal curvatures at each vertex, from the mean and Gaussian curvatures.

    Returns $\kappa_1 \ge \kappa_2$ with

    $$\kappa_{1,2} = H \pm \sqrt{H^2 - K},$$

    the square root clamped at $0$."""
    K, H = gaussian_curvature(V, F), mean_curvature(V, F)
    r = np.sqrt(np.maximum(H * H - K, 0.0))
    return H + r, H - r


def _neighbours(V, F, max_valence: int = 16):
    E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], axis=1), axis=0)
    E = np.r_[E, E[:, ::-1]]
    E = E[np.argsort(E[:, 0], kind="stable")]
    counts = np.bincount(E[:, 0], minlength=len(V))
    start = np.r_[0, np.cumsum(counts)[:-1]]
    rank = np.arange(len(E)) - start[E[:, 0]]
    nb = -np.ones((len(V), max_valence), int)
    keep = rank < max_valence
    nb[E[keep, 0], rank[keep]] = E[keep, 1]
    return nb


def principal_directions(V, F):
    r"""The unit principal directions at each vertex, from a quadric fitted to its neighbours.

    Returns $d_1$ for $\kappa_1$ and $d_2$ for $\kappa_2$, from a least-squares quadric $z = a x^2 + b x y + c y^2$
    fitted to the vertex's neighbours in its tangent frame."""
    N = vertex_normals(V, F)
    nb = _neighbours(V, F)
    helper = np.where(np.abs(N[:, 0:1]) < 0.9, np.array([[1.0, 0, 0]]), np.array([[0, 1.0, 0]]))
    t1 = np.cross(N, helper)
    t1 /= np.linalg.norm(t1, axis=1, keepdims=True)
    t2 = np.cross(N, t1)
    P = V[np.maximum(nb, 0)] - V[:, None, :]
    ok = (nb >= 0)[..., None]
    x, y, z = (np.einsum("nkd,nd->nk", P, t) for t in (t1, t2, N))
    M = np.stack([x * x, x * y, y * y], -1) * ok
    rhs = (z[..., None] * ok)[..., 0]
    A = np.einsum("nki,nkj->nij", M, M) + 1e-12 * np.eye(3)
    coef = np.linalg.solve(A, np.einsum("nki,nk->ni", M, rhs)[..., None])[..., 0]
    II = np.stack([np.stack([2 * coef[:, 0], coef[:, 1]], -1), np.stack([coef[:, 1], 2 * coef[:, 2]], -1)], 1)
    w, vec = np.linalg.eigh(-II)  # −II: z grows away from the outward normal on convex parts
    d2 = vec[:, 0, 0:1] * t1 + vec[:, 1, 0:1] * t2   # the smaller eigenvalue: κ₂
    d1 = vec[:, 0, 1:2] * t1 + vec[:, 1, 1:2] * t2
    return d1, d2


def euler_characteristic(V, F) -> int:
    E = np.unique(np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], axis=1), axis=0)
    return int(len(np.unique(F)) - len(E) + len(F))


def gauss_bonnet(V, F):
    r"""Both sides of the discrete Gauss–Bonnet theorem for a triangle mesh.

    Returns ``(total, two_pi_chi)``: the sum of the angle defects, the boundary's turning angles included, and
    $2\pi\chi$. The two are equal for any triangle mesh, however it is bent."""
    return float(angle_defect(V, F).sum()), float(2 * np.pi * euler_characteristic(V, F))


# ---------------------------------------------------------------- developability
def _covariance(V, F):
    n, th = _corners(V, F)
    An = np.linalg.norm(n, axis=1, keepdims=True) + 1e-300
    N = n / An
    C = np.zeros((len(V), 3, 3))
    outer = N[:, :, None] * N[:, None, :]
    for k in range(3):
        np.add.at(C, F[:, k], th[:, k, None, None] * outer)
    return C, N, n, An, th


def developability(V, F) -> np.ndarray:
    r"""How far each vertex is from developable, as the smallest eigenvalue of its weighted normal covariance.

    The covariance is $\sum \theta\, N N^{\mathsf T}$ over the vertex's triangles, with $\theta$ the triangle's angle
    at the vertex and $N$ its normal. It is zero when the normals round the vertex lie on one great circle, so that
    its star bends like paper: a flat vertex, or one on a single straight crease."""
    C, *_ = _covariance(V, F)
    return np.linalg.eigvalsh(C)[:, 0]


def developable_flow(V, F, iterations: int = 300, step: float | None = None, keep: int = 20, fixed=None):
    """Bend a mesh towards a piecewise developable one by gradient descent on the total developability.

    The normals and the covariance eigenvectors are differentiated, with the angle weights held fixed within each
    step, and each step moves the vertices by at most ``step`` (default 0.2 % of the size). Returns ``keep`` + 1
    snapshots of ``V``, the first the input. ``fixed`` lists vertex indices that stay put."""
    V = np.array(V, float)
    step = step or 0.002 * np.ptp(V, axis=0).max()
    snaps = [V.copy()]
    every = max(1, iterations // max(keep, 1))
    for it in range(1, iterations + 1):
        C, N, n, An, th = _covariance(V, F)
        w, vec = np.linalg.eigh(C)
        u = vec[:, :, 0]  # the eigenvector of the smallest eigenvalue, per vertex
        gN = np.zeros_like(N)  # ∂E/∂N_f = Σ over its corners 2 θ (u·N) u
        for k in range(3):
            uk = u[F[:, k]]
            gN += 2 * th[:, k:k + 1] * np.einsum("ij,ij->i", uk, N)[:, None] * uk
        gn = (gN - np.einsum("ij,ij->i", gN, N)[:, None] * N) / An  # through N = n / |n|
        a, b, c = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]
        g = np.zeros_like(V)  # n = (b − a) × (c − a): ∂n·gn per vertex
        np.add.at(g, F[:, 0], np.cross(b - c, gn))
        np.add.at(g, F[:, 1], np.cross(c - a, gn))
        np.add.at(g, F[:, 2], np.cross(a - b, gn))
        if fixed is not None:
            g[np.asarray(fixed)] = 0.0
        mx = np.abs(g).max()
        if mx < 1e-15:
            break
        V -= g / mx * step
        if it % every == 0:
            snaps.append(V.copy())
    while len(snaps) < keep + 1:
        snaps.append(V.copy())
    return snaps


def smooth_values(V, F, values, iterations: int = 4) -> np.ndarray:
    """Average per-vertex values with their neighbours a few times, to show a curvature field without speckle.

    Meant for scanned, noisy meshes; ``values`` are averaged ``iterations`` times, and the geometry itself is left as
    it is."""
    nb = _neighbours(V, F)
    ok = nb >= 0
    v = np.asarray(values, float).copy()
    for _ in range(int(iterations)):
        s = np.where(ok, v[np.maximum(nb, 0)], 0.0).sum(1)
        v = 0.5 * v + 0.5 * s / np.maximum(ok.sum(1), 1)
    return v


# ---------------------------------------------------------------- papercraft: cut, flatten, lay out
def _sum_rows(index, values, n):
    """Sum ``values`` of shape $(k,)$ or $(k, d)$ into ``n`` rows by ``index``, like ``np.add.at`` but with bincount."""
    if values.ndim == 1:
        return np.bincount(index, values, minlength=n)
    return np.stack([np.bincount(index, values[:, c], minlength=n) for c in range(values.shape[1])], 1)


def _face_pairs(F):
    """The pairs of faces sharing an edge: (a, b, edge vertex pairs)."""
    E = np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]
    fid = np.tile(np.arange(len(F)), 3)
    key = np.sort(E, 1)
    o = np.lexsort((key[:, 1], key[:, 0]))
    ks = key[o]
    same = np.all(ks[1:] == ks[:-1], 1)
    return fid[o][:-1][same], fid[o][1:][same], ks[:-1][same]


def _components(n, a, b):
    r"""Connected components of $n$ nodes joined by the pairs ``(a, b)``, as labels $0, \dots, k - 1$."""
    comp = np.arange(n)
    while True:
        m = np.minimum(comp[a], comp[b])
        new = comp.copy()
        np.minimum.at(new, a, m)
        np.minimum.at(new, b, m)
        new = new[new]
        if np.array_equal(new, comp):
            return np.unique(comp, return_inverse=True)[1]
        comp = new


def _majority(lab, a, b, passes):
    """Each face takes the label most of its edge neighbours have (ragged cut lines straightened)."""
    lab = lab.copy()
    for _ in range(passes):
        u, inv = np.unique(lab, return_inverse=True)
        cnt = np.zeros((len(lab), len(u)))
        np.add.at(cnt, (a, inv[b]), 1)
        np.add.at(cnt, (b, inv[a]), 1)
        best = cnt.argmax(1)
        win = cnt[np.arange(len(lab)), best] >= 2
        lab = np.where(win, u[best], lab)
    return lab


def _merge_small(lab, a, b, min_faces):
    """Pieces under ``min_faces`` faces joined to the neighbour they share most edges with."""
    lab = np.unique(lab, return_inverse=True)[1]
    while True:
        sizes = np.bincount(lab)
        la, lb = lab[a], lab[b]
        d = la != lb
        pa, pb = np.r_[la[d], lb[d]], np.r_[lb[d], la[d]]
        k = (sizes[pa] < min_faces) & (sizes[pb] > sizes[pa])
        if not k.any():
            return lab
        pa, pb = pa[k], pb[k]
        u, c = np.unique(pa * len(sizes) + pb, return_counts=True)
        src, dst = u // len(sizes), u % len(sizes)
        o = np.lexsort((-c, src))
        src, dst = src[o], dst[o]
        first = np.r_[True, src[1:] != src[:-1]]
        mp = np.arange(len(sizes))
        mp[src[first]] = dst[first]
        lab = np.unique(mp[lab], return_inverse=True)[1]


def _smooth_face_normals(V, F, smooth):
    N = vertex_normals(V, F)
    N = np.stack([smooth_values(V, F, N[:, i], smooth) for i in range(3)], 1)
    FN = N[F].sum(1)
    return FN / (np.linalg.norm(FN, axis=1, keepdims=True) + 1e-300)


def _cluster(X, k, iters=12, seed=0):
    """k-means labels of the rows of X, seeded far apart."""
    rng = np.random.default_rng(seed)
    c = [X[rng.integers(len(X))]]
    d = ((X - c[0]) ** 2).sum(1)
    for _ in range(1, k):
        c.append(X[d.argmax()])
        d = np.minimum(d, ((X - c[-1]) ** 2).sum(1))
    c = np.array(c)
    for _ in range(iters):
        lab = (-2 * X @ c.T + (c * c).sum(1)).argmin(1)
        for j in range(k):
            m = lab == j
            if m.any():
                c[j] = X[m].mean(0)
    return lab


def segment_mesh(V, F, pieces: int = 36, weight: float = 0.5, smooth: int = 12, seed: int = 0) -> np.ndarray:
    """Cut a mesh into connected patches of similar normal, returning a label per face.

    About ``pieces`` patches are made by k-means on smoothed face normals and ``weight`` times position, so the cuts
    fall along creases; cut lines are then straightened and small islands merged into their neighbours."""
    V, F = np.asarray(V, float), np.asarray(F)
    FN = _smooth_face_normals(V, F, smooth)
    C = V[F].mean(1)
    X = np.c_[FN, weight * 2 * (C - C.mean(0)) / np.ptp(V, 0).max()]
    a, b, _ = _face_pairs(F)
    lab = _majority(_cluster(X, pieces, seed=seed), a, b, 12)
    s = lab[a] == lab[b]
    lab = _components(len(F), a[s], b[s])
    lab = _merge_small(lab, a, b, max(20, len(F) // (pieces * 4)))
    s = lab[a] == lab[b]
    return _merge_small(_components(len(F), a[s], b[s]), a, b, 20)


def _local_frames(V, F):
    """Each triangle in its own plane, as isometric coordinates $(T, 3, 2)$, together with twice its area."""
    a, b, c = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]
    e1, e2 = b - a, c - a
    n = np.cross(e1, e2)
    A2 = np.linalg.norm(n, axis=1) + 1e-300
    l1 = np.linalg.norm(e1, axis=1) + 1e-300
    X = e1 / l1[:, None]
    Y = np.cross(n / A2[:, None], X)
    z = np.zeros(len(F))
    P = np.stack([np.c_[z, z], np.c_[l1, z], np.c_[np.einsum("ij,ij->i", e2, X), np.einsum("ij,ij->i", e2, Y)]], 1)
    return P, A2


def _lscm(V, F, P, A2, iters=3000):
    """Least-squares conformal map (Lévy et al. 2002), two far-apart vertices pinned where the best-fit plane puts
    them, solved matrix-free by conjugate gradients on the normal equations."""
    n, T = len(V), len(F)
    c = V.mean(0)
    _, _, Vt = np.linalg.svd(V - c, full_matrices=False)
    Q = (V - c) @ Vt[:2].T
    s = 1 / np.sqrt(A2)
    x, y = P[..., 0], P[..., 1]
    Wr = np.stack([x[:, 2] - x[:, 1], x[:, 0] - x[:, 2], x[:, 1] - x[:, 0]], 1) * s[:, None]
    Wi = np.stack([y[:, 2] - y[:, 1], y[:, 0] - y[:, 2], y[:, 1] - y[:, 0]], 1) * s[:, None]
    rows = np.r_[np.repeat(np.arange(T), 6), np.repeat(np.arange(T) + T, 6)]
    cols = np.tile(np.c_[F, F + n].ravel(), 2)
    vals = np.r_[np.c_[Wr, -Wi].ravel(), np.c_[Wi, Wr].ravel()]
    pin = np.array([Q[:, 0].argmin(), Q[:, 0].argmax()])
    z = np.r_[Q[:, 0], Q[:, 1]]
    free = np.ones(2 * n)
    free[np.r_[pin, pin + n]] = 0

    def A(w):
        return np.bincount(rows, vals * w[cols], minlength=2 * T)

    def At(r):
        return np.bincount(cols, vals * r[rows], minlength=2 * n) * free

    xk = z * free
    r = -A(z * (1 - free)) - A(xk)
    g = At(r)
    p, gg = g.copy(), g @ g
    tol = 1e-20 * max(gg, 1e-300)
    for _ in range(iters):
        q = A(p)
        al = gg / (q @ q)
        xk += al * p
        r -= al * q
        g = At(r)
        gn = g @ g
        if gn < tol:
            break
        p, gg = g + gn / gg * p, gn
    z = xk + z * (1 - free)
    return np.c_[z[:n], z[n:]]


def _arap(F, U, P, iters=8):
    """As-rigid-as-possible relaxation (Liu et al. 2008): each triangle's best rotation, then one Poisson solve
    (conjugate gradients, cotangent weights) for the positions; lengths come out nearly kept."""
    n = len(U)
    w = np.zeros((len(F), 3))
    for k in range(3):
        u, v = P[:, (k + 1) % 3] - P[:, k], P[:, (k + 2) % 3] - P[:, k]
        w[:, k] = np.einsum("ij,ij->i", u, v) / np.maximum(np.abs(u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]), 1e-12)
    w = np.clip(w, 1e-4, 1e3) * 0.5
    I = np.r_[F[:, 1], F[:, 2], F[:, 0]]
    J = np.r_[F[:, 2], F[:, 0], F[:, 1]]
    Wt = np.r_[w[:, 0], w[:, 1], w[:, 2]]
    diag = np.bincount(I, Wt, minlength=n) + np.bincount(J, Wt, minlength=n)
    keep = np.ones((n, 1))
    keep[0] = 0  # one vertex pinned: the rest are fixed up to that

    def L(x):
        d = Wt[:, None] * (x[I] - x[J])
        return (_sum_rows(I, d, n) - _sum_rows(J, d, n)) * keep

    E = P[:, [1, 2, 0]] - P[:, [2, 0, 1]]   # edge (k+1 → k+2) opposite corner k, in the triangle's plane
    for _ in range(iters):
        D = U[F[:, [1, 2, 0]]] - U[F[:, [2, 0, 1]]]
        S = np.einsum("tk,tki,tkj->tij", w, D, E)
        Us, _, Vt = np.linalg.svd(S)
        Us[np.linalg.det(Us @ Vt) < 0, :, 1] *= -1
        R = Us @ Vt
        r = w[..., None] * np.einsum("tij,tkj->tki", R, E)
        rhs = (_sum_rows(I, r.transpose(1, 0, 2).reshape(-1, 2), n)
               - _sum_rows(J, r.transpose(1, 0, 2).reshape(-1, 2), n)) * keep
        x = U.copy()
        res = rhs - L(x)
        z = res / diag[:, None]
        p = z.copy()
        rz = (res * z).sum()
        for _ in range(500):   # Jacobi-preconditioned CG
            q = L(p)
            al = rz / (p * q).sum()
            x += al * p
            res -= al * q
            if (res * res).sum() < 1e-20 * n:
                break
            z = res / diag[:, None]
            rz2 = (res * z).sum()
            p, rz = z + rz2 / rz * p, rz2
        U = x
    return U


def _signed_area2(U, F):
    e1, e2 = U[F[:, 1]] - U[F[:, 0]], U[F[:, 2]] - U[F[:, 0]]
    return e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]


def flatten_patch(V, F, arap: int = 8) -> np.ndarray:
    """A flat layout of a disc-like piece of mesh, the pattern to cut from a sheet.

    A least-squares conformal map is followed by ``arap`` rounds of as-rigid-as-possible relaxation, so that lengths,
    not just angles, are nearly kept. Returns $(n, 2)$ coordinates."""
    V, F = np.asarray(V, float), np.asarray(F)
    P, A2 = _local_frames(V, F)
    U = _lscm(V, F, P, A2)
    a2 = _signed_area2(U, F)
    if (a2 < 0).sum() > len(F) / 2:
        U[:, 1] *= -1
    U *= np.sqrt(A2.sum() / np.abs(_signed_area2(U, F)).sum())
    return _arap(F, U, P, arap) if arap else U


def patch_stretch(V, F, U) -> np.ndarray:
    r"""How much a flat layout changes the area of each face.

    Returns $\lvert \log(A_{\text{flat}} / A_{\text{surface}}) \rvert$ per face, so $0.05$ is about 5 %; infinity
    for a face that the layout turns over."""
    _, A2 = _local_frames(np.asarray(V, float), np.asarray(F))
    a2 = _signed_area2(U, F)
    out = np.abs(np.log(np.maximum(np.abs(a2), 1e-300) / A2))
    out[a2 <= 0] = np.inf
    return out


class Papercraft:
    """A mesh cut into pieces that each flatten with little stretch, as returned by :func:`papercraft`.

    ``labels`` gives the piece of each face. ``pieces`` holds, per piece, a dictionary with ``faces`` (indices into
    ``F``), ``verts`` (indices into ``V``), ``F`` (the faces in local vertex numbers), ``uv`` (its flat layout,
    centred on its bounding box with the long side along $x$) and ``stretch`` (the 95th percentile of
    :func:`patch_stretch`). ``seams`` lists the cut edges as vertex pairs $(k, 2)$; ``sheet`` holds per piece the
    offset that packs the flat pieces into rows, and ``sheet_size`` their width and height."""

    def __init__(self, V, F, labels, pieces, seams, sheet, sheet_size):
        self.V, self.F, self.labels = V, F, labels
        self.pieces, self.seams, self.sheet, self.sheet_size = pieces, seams, sheet, sheet_size

    def __len__(self):
        return len(self.pieces)

    def colors(self, palette=None) -> np.ndarray:
        """A colour per piece, so that neighbouring pieces always differ, by greedy graph colouring.

        Returns $(k, 3)$ values from 0 to 255."""
        th = math_theme()
        pal = np.array([np.array(_hex_rgb(c)) * 255 for c in (palette or (th.sky, th.violet, th.lilac, "#4C7BE0",
                                                                            "#9C9AE8", "#2FD3C9", "#E9E6FF"))])
        a, b, _ = _face_pairs(self.F)
        la, lb = self.labels[a], self.labels[b]
        d = la != lb
        nbrs = [set() for _ in self.pieces]
        for i, j in zip(la[d], lb[d]):
            nbrs[i].add(j)
            nbrs[j].add(i)
        pick = -np.ones(len(self.pieces), int)
        for i in np.argsort([-len(s) for s in nbrs]):
            used = {pick[j] for j in nbrs[i]}
            pick[i] = next((c for c in range(len(pal)) if c not in used), i % len(pal))
        return pal[pick % len(pal)]


def _pack(uvs, gap, aspect):
    """Shelf packing of the pieces in rows, tallest first.

    The pieces already have their long side along $x$; rows are about ``aspect`` times as wide as the whole is tall.
    Returns the offsets $(k, 2)$ of each piece's centre and the sheet's (width, height)."""
    boxes = np.array([np.ptp(u, 0) for u in uvs]) + gap
    width = max(np.sqrt(boxes.prod(1).sum() * aspect) * 1.08, boxes[:, 0].max())
    order = np.argsort(-boxes[:, 1])
    off = np.zeros((len(uvs), 2))
    x = y = row_h = 0.0
    for i in order:
        w, h = boxes[i]
        if x + w > width and x > 0:
            x, y, row_h = 0.0, y + row_h, 0.0
        off[i] = (x + w / 2, y + h / 2)
        x += w
        row_h = max(row_h, h)
    W, H = max(off[:, 0] + boxes[:, 0] / 2), y + row_h
    return off - (W / 2, H / 2), (W, H)


def papercraft(V, F, pieces: int = 36, tolerance: float = 0.1, min_faces: int = 120, arap: int = 8, gap: float = 0.03,
               aspect: float = 1.1, seed: int = 0) -> Papercraft:
    """Cut a mesh into pieces that could be cut from paper and glued back together.

    The mesh is segmented by :func:`segment_mesh` into about ``pieces`` patches, cut along creases (run
    :func:`developable_flow` first for fewer, cleaner ones), and each patch is flattened by :func:`flatten_patch`. A
    piece that is not a disc, or that stretches more than ``tolerance`` (the 95th percentile of
    :func:`patch_stretch`), is split in two by its normals and tried again, down to ``min_faces``. The flat pieces are
    packed into a sheet ``aspect`` times as wide as it is tall, ``gap`` apart, in model units."""
    V, F = np.asarray(V, float), np.asarray(F)
    FN = _smooth_face_normals(V, F, 12)
    C = V[F].mean(1)
    size = np.ptp(V, 0).max()
    lab = segment_mesh(V, F, pieces, seed=seed)
    queue = [np.flatnonzero(lab == k) for k in range(lab.max() + 1)]
    done = []
    while queue:
        f = queue.pop()
        verts, Fl = np.unique(F[f], return_inverse=True)
        Fl = Fl.reshape(-1, 3)
        E = np.unique(np.sort(np.r_[Fl[:, [0, 1]], Fl[:, [1, 2]], Fl[:, [2, 0]]], 1), axis=0)
        disc = len(verts) - len(E) + len(Fl) == 1
        uv = flatten_patch(V[verts], Fl, arap) if disc else None
        st = float(np.percentile(patch_stretch(V[verts], Fl, uv), 95)) if disc else np.inf
        if st <= tolerance or len(f) < 2 * min_faces:
            done.append((f, verts, Fl, uv, st))
            continue
        a, b, _ = _face_pairs(Fl)   # split in two by normal (and a little position), then tidy the cut
        half = _cluster(np.c_[FN[f], 0.3 * 2 * (C[f] - C[f].mean(0)) / size], 2, seed=seed)
        half = _majority(half, a, b, 6)
        s = half[a] == half[b]
        parts = _merge_small(_components(len(f), a[s], b[s]), a, b, min_faces // 2)
        if parts.max() == 0:
            done.append((f, verts, Fl, uv, st))
            continue
        queue += [f[parts == k] for k in range(parts.max() + 1)]
    out, labels = [], np.zeros(len(F), int)
    for k, (f, verts, Fl, uv, st) in enumerate(done):
        labels[f] = k
        if uv is None:   # not a disc and too small to split further: flattened anyway (overlaps possible)
            uv = flatten_patch(V[verts], Fl, arap)
        uv = uv - uv.mean(0)
        _, _, Vt = np.linalg.svd(uv, full_matrices=False)
        uv = uv @ Vt.T * np.array([1.0, np.sign(np.linalg.det(Vt)) or 1.0])
        uv = uv - (uv.min(0) + uv.max(0)) / 2   # centred on its box, which the sheet packs
        out.append(dict(faces=f, verts=verts, F=Fl, uv=uv, stretch=st))
    a, b, e = _face_pairs(F)
    seams = e[labels[a] != labels[b]]
    sheet, sheet_size = _pack([p["uv"] for p in out], gap * size, aspect)
    return Papercraft(V, F, labels, out, seams, sheet, sheet_size)


# ---------------------------------------------------------------- hinge folding
def _rotation(axis, angle):
    """Rotation matrices $(k, 3, 3)$ about unit axes $(k, 3)$ by angles $(k,)$, by the Rodrigues formula."""
    k = np.zeros((len(axis), 3, 3))
    k[:, 0, 1], k[:, 0, 2], k[:, 1, 2] = -axis[:, 2], axis[:, 1], -axis[:, 0]
    k -= np.transpose(k, (0, 2, 1))
    a = angle[:, None, None]
    return np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * k @ k


class Unfolding:
    """A mesh unfolded like paper one hinge at a time, as returned by :func:`unfold`.

    Every face turns about the edge it shares with its parent in a spanning tree of the faces until it lies in the
    plane of the root face.

    ``U.at(t)`` gives the points $(3m, 3)$ of the faces, each face with its own three corners in ``U.faces`` order
    (draw with ``U.F``), from folded at $t = 0$ (the mesh as given) to flat at $t = 1$. ``wave``, from 0 to 1, says how
    much the hinges take turns from the root outwards (0: all together). ``U.depth`` gives each face's distance from
    the root in the tree, ``U.parent`` its parent, and ``U.hinges`` each face's shared edge as vertex indices ($-1$
    for the root)."""

    def __init__(self, V, F, root: int, parent, hinge, depth, angle, order, wave: float):
        self.V, self.faces = np.asarray(V, float), np.asarray(F)
        self.root, self.parent, self.hinges, self.depth = root, parent, hinge, depth
        self.angle, self.order, self.wave = angle, order, float(wave)
        self.F = np.arange(3 * len(self.faces)).reshape(-1, 3)
        self._levels = [order[depth[order] == d] for d in range(int(depth.max()) + 1)]

    def amounts(self, t: float) -> np.ndarray:
        """How far each hinge has turned at time ``t``, from 0 to 1 per face."""
        t = float(np.clip(t, 0.0, 1.0))
        D = max(int(self.depth.max()), 1)
        if self.wave <= 0:
            return np.full(len(self.faces), t)
        span = 1.0 - self.wave * (1.0 - 1.0 / D) if D > 1 else 1.0  # each hinge's share of the time
        start = (self.depth - 1).clip(0) / D * (1.0 - span) * (D / max(D - 1, 1))
        return np.clip((t - start) / span, 0.0, 1.0)

    def at(self, t: float) -> np.ndarray:
        """The corners of every face at time ``t``.

        Returns an array $(3m, 3)$."""
        s = self.amounts(t)
        m = len(self.faces)
        R = np.tile(np.eye(3), (m, 1, 1))
        T = np.zeros((m, 3))
        V = self.V
        for lvl in self._levels[1:]:
            a, b = self.hinges[lvl, 0], self.hinges[lvl, 1]
            axis = V[b] - V[a]
            axis /= np.linalg.norm(axis, axis=1, keepdims=True) + 1e-300
            Rl = _rotation(axis, self.angle[lvl] * s[lvl])           # about the hinge, in the face's rest frame
            p = self.parent[lvl]
            # x ↦ R_p (R_l (x − a) + a) + T_p
            R[lvl] = R[p] @ Rl
            T[lvl] = np.einsum("kij,kj->ki", R[p], V[a] - np.einsum("kij,kj->ki", Rl, V[a])) + T[p]
        P = V[self.faces]                                             # (m, 3, 3)
        return (np.einsum("kij,kcj->kci", R, P) + T[:, None, :]).reshape(-1, 3)

    def flat(self) -> np.ndarray:
        """The unfolded net as 2D points in the plane of the root face.

        Returns $(3m, 2)$ points in that plane's own axes."""
        P = self.at(1.0)
        r = self.faces[self.root]
        o = self.V[r[0]]
        e1 = self.V[r[1]] - o
        e1 /= np.linalg.norm(e1)
        n = np.cross(self.V[r[1]] - o, self.V[r[2]] - o)
        n /= np.linalg.norm(n)
        e2 = np.cross(n, e1)
        return np.c_[(P - o) @ e1, (P - o) @ e2]


def unfold(V, F, root: int | None = None, wave: float = 0.6) -> Unfolding:
    """Unfold a mesh along hinges, keeping each face attached to one neighbour until all lie flat.

    The mesh may be a piece of paper, a polyhedron or a papercraft piece. A breadth-first spanning tree of its faces
    from ``root`` (default: the face nearest the middle) keeps each face attached to one neighbour, and every face
    turns about that shared edge until it is flat. This is exact for a polyhedron's net and for any developable piece;
    a curved piece unfolds too, with each face rigid, so slight gaps or overlaps show what stretching would have to
    absorb. ``wave`` says how much the hinges take turns, from the root outwards."""
    V, F = np.asarray(V, float), np.asarray(F)
    m = len(F)
    a, b, e = _face_pairs(F)
    if root is None:
        C = V[F].mean(1)
        root = int(np.argmin(np.linalg.norm(C - C.mean(0), axis=1)))
    adj = [[] for _ in range(m)]
    for i, j, (u, w) in zip(a.tolist(), b.tolist(), e.tolist()):
        adj[i].append((j, u, w))
        adj[j].append((i, u, w))
    parent = -np.ones(m, int)
    hinge = -np.ones((m, 2), int)
    depth = -np.ones(m, int)
    depth[root] = 0
    order = [root]
    head = 0
    while head < len(order):
        f = order[head]
        head += 1
        for g, u, w in adj[f]:
            if depth[g] < 0:
                depth[g], parent[g] = depth[f] + 1, f
                hinge[g] = (u, w)
                order.append(g)
    if len(order) < m:   # faces not connected to the root: each part unfolds about its own first face
        for f in range(m):
            if depth[f] < 0:
                depth[f], parent[f] = 0, f
                order.append(f)
    order = np.array(order)
    n = face_normals(V, F)
    angle = np.zeros(m)
    child = np.flatnonzero(parent >= 0)
    child = child[hinge[child, 0] >= 0]
    u = V[hinge[child, 1]] - V[hinge[child, 0]]
    u /= np.linalg.norm(u, axis=1, keepdims=True) + 1e-300
    nf, np_ = n[child], n[parent[child]]
    angle[child] = np.arctan2(np.einsum("ij,ij->i", np.cross(nf, np_), u), np.einsum("ij,ij->i", nf, np_))
    return Unfolding(V, F, root, parent, hinge, depth, angle, order, wave)


class Unroll:
    """A piece of surface rolling flat onto its pattern without tearing, as returned by :func:`unroll`.

    ``U.at(t)`` gives the vertex positions $(n, 3)$ from the surface at $t = 0$ to the flat pattern at $t = 1$, drawn
    with the mesh's own faces."""

    def __init__(self, V, F, Q, R, c0, c1):
        self.V, self.F, self.Q = V, F, Q
        self.R, self.c0, self.c1 = R, c0, c1
        tr = np.clip((np.trace(R, axis1=1, axis2=2) - 1) / 2, -1, 1)
        self.angle = np.arccos(tr)
        ax = np.stack([R[:, 2, 1] - R[:, 1, 2], R[:, 0, 2] - R[:, 2, 0], R[:, 1, 0] - R[:, 0, 1]], 1)
        self.axis = ax / (np.linalg.norm(ax, axis=1, keepdims=True) + 1e-300)
        self.count = np.bincount(F.ravel(), minlength=len(V)).astype(float)[:, None]
        self.miss = Q - self._blend(1.0)       # what the blend leaves at the end, closed gradually

    def _blend(self, t):
        Rt = _rotation(self.axis, self.angle * t)
        ct = (1 - t) * self.c0 + t * self.c1
        P = self.V[self.F] - self.c0[:, None, :]
        X = np.einsum("kij,kcj->kci", Rt, P) + ct[:, None, :]
        out = np.zeros_like(self.V)
        np.add.at(out, self.F.ravel(), X.reshape(-1, 3))
        return out / np.maximum(self.count, 1)

    def at(self, t: float) -> np.ndarray:
        t = float(np.clip(t, 0.0, 1.0))
        return self._blend(t) + t * self.miss


def unroll(V, F, uv, frame=None) -> Unroll:
    r"""Roll a piece of surface flat onto its 2D pattern in one smooth motion, without gaps.

    The pattern ``uv`` $(n, 2)$ may come from :func:`flatten_patch` or be a papercraft piece's ``uv``. Every face
    turns rigidly from where it lies to where it lies on the pattern, all at once, and the faces sharing a vertex agree
    on it by averaging. Unless ``frame`` is given, the pattern lies in the plane fitted to the piece; ``frame`` is a
    $3 \times 3$ rotation whose first two columns span the plane, and the pattern's centre goes to the piece's
    centroid. ``U.Q`` is the pattern in space."""
    V, F, uv = np.asarray(V, float), np.asarray(F), np.asarray(uv, float)
    c = V.mean(0)
    U3 = np.c_[uv - uv.mean(0), np.zeros(len(uv))]
    if frame is None:   # the rotation taking the pattern best onto the piece (Kabsch)
        u, _, vt = np.linalg.svd(U3.T @ (V - c))
        d = np.sign(np.linalg.det(u @ vt))
        frame = (u @ np.diag([1, 1, d]) @ vt).T
    Q = U3 @ np.asarray(frame, float).T + c
    # each face's rigid motion from its place on the surface to its place on the pattern (Kabsch per triangle)
    A = V[F] - V[F].mean(1, keepdims=True)
    B = Q[F] - Q[F].mean(1, keepdims=True)
    u, _, vt = np.linalg.svd(np.einsum("kci,kcj->kij", A, B))
    d = np.sign(np.linalg.det(u @ vt))
    D = np.tile(np.eye(3), (len(F), 1, 1))
    D[:, 2, 2] = d
    R = np.transpose(u @ D @ vt, (0, 2, 1))
    return Unroll(V, F, Q, R, V[F].mean(1), Q[F].mean(1))


# ---------------------------------------------------------------- shape to shape
def smoothing_flow(V, F, iterations: int = 200, keep: int = 20, lam: float = 0.5, mu: float = -0.53):
    r"""Relax a mesh towards a smooth blob without shrinking it, returning snapshots.

    Uses Taubin's $\lambda | \mu$ smoothing: a shrinking step and then an inflating one, both of the neighbour
    averages. Returns ``keep`` + 1 snapshots of ``V``, the first the input. A bunny's fur goes first, then its ears;
    many iterations make it round."""
    V = np.array(V, float)
    nb = _neighbours(V, F)
    ok = nb >= 0
    cnt = np.maximum(ok.sum(1), 1)[:, None]
    snaps = [V.copy()]
    every = max(1, iterations // max(keep, 1))
    for it in range(1, iterations + 1):
        for f in (lam, mu):
            avg = np.where(ok[..., None], V[np.maximum(nb, 0)], 0.0).sum(1) / cnt
            V = V + f * (avg - V)
        if it % every == 0:
            snaps.append(V.copy())
    while len(snaps) < keep + 1:
        snaps.append(V.copy())
    return snaps


def _radius_field(V, center, bins: int = 96):
    r"""The outermost radius of the points about a centre in each direction bin, as a function on the sphere.

    The bins are in $(\theta, \phi)$; empty bins are filled from their neighbours. This describes a star-shaped
    surface."""
    d = V - center
    r = np.linalg.norm(d, axis=1)
    th = np.arccos(np.clip(d[:, 2] / np.maximum(r, 1e-300), -1, 1))
    ph = np.arctan2(d[:, 1], d[:, 0])
    i = np.clip((th / np.pi * bins).astype(int), 0, bins - 1)
    j = np.clip(((ph + np.pi) / (2 * np.pi) * 2 * bins).astype(int), 0, 2 * bins - 1)
    field = np.full((bins, 2 * bins), np.nan)
    np.fmax.at(field, (i, j), r)
    for _ in range(4 * bins):   # fill empty bins from their neighbours (wrapping in φ)
        miss = np.isnan(field)
        if not miss.any():
            break
        pad = np.pad(field, ((1, 1), (0, 0)), mode="edge")
        stack = np.stack([pad[:-2], pad[2:], np.roll(field, 1, 1), np.roll(field, -1, 1)])
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", RuntimeWarning)   # all-empty neighbourhoods stay empty this round
            fill = np.nanmean(stack, 0)
        field = np.where(miss, fill, field)
    return field


def match_shape(VA, VB, center=None, bins: int = 96) -> np.ndarray:
    r"""Carry the shape of one point set onto the vertices of a mesh, for morphing between shapes.

    Each vertex of ``VA`` moves along its direction from ``center`` (default: the centroid of ``VA``) to the outermost
    surface of ``VB`` in that direction; ``VB`` may be any points, such as another mesh's vertices. With $V_B'$ the
    result, $(1 - t)\, V_A + t\, V_B'$ morphs $A$ into $B$ with the triangles of $A$. Suits
    star-shaped shapes (a bunny, a head, a blob, a sphere); a shape with holes through it comes out filled."""
    VA, VB = np.asarray(VA, float), np.asarray(VB, float)
    c = VA.mean(0) if center is None else np.asarray(center, float)
    field = _radius_field(VB, c, bins)
    d = VA - c
    r = np.linalg.norm(d, axis=1)
    u = d / np.maximum(r, 1e-300)[:, None]
    th = np.arccos(np.clip(u[:, 2], -1, 1)) / np.pi * bins - 0.5
    ph = (np.arctan2(u[:, 1], u[:, 0]) + np.pi) / (2 * np.pi) * 2 * bins - 0.5
    i0 = np.clip(np.floor(th).astype(int), 0, bins - 1)
    i1 = np.clip(i0 + 1, 0, bins - 1)
    ti = np.clip(th - np.floor(th), 0, 1)
    j0 = np.floor(ph).astype(int) % (2 * bins)
    j1 = (j0 + 1) % (2 * bins)
    tj = ph - np.floor(ph)
    rb = (field[i0, j0] * (1 - tj) + field[i0, j1] * tj) * (1 - ti) + (field[i1, j0] * (1 - tj) + field[i1, j1] * tj) * ti
    return c + u * rb[:, None]


# ---------------------------------------------------------------- drawing
def curvature_colors(values, scale: float | None = None, stops=None) -> np.ndarray:
    """Colours for signed values, violet for negative, pale at zero and sky for positive.

    Returns RGB floats $(n, 3)$, saturating at ``scale`` (default: the 95th percentile of the absolute values)."""
    t = math_theme()
    v = np.asarray(values, float)
    s = scale or (np.percentile(np.abs(v[np.isfinite(v)]), 95) or 1.0)
    x = np.clip(np.nan_to_num(v) / s, -1, 1)
    neg, mid, pos = (np.array(_hex_rgb(c)) * 255 for c in (stops or (t.violet, "#E9E6FF", t.sky)))
    out = np.where(x[:, None] < 0, mid + (neg - mid) * (-x[:, None]), mid + (pos - mid) * x[:, None])
    return out


def draw_mesh(S, V, F, values=None, colors=None, R=None, shade: float = 0.55, light=(0.35, -0.4, 0.85),
              name: str = "mesh", scale: float | None = None, place: bool = True, material: str | dict | None = None):
    """Draw a triangle mesh into a 3D scene, rasterised in one pass into its z-buffer.

    The mesh is coloured by per-vertex ``values`` (signed, through :func:`curvature_colors`) or by ``colors``
    $(n, 3)$ from 0 to 255 (default: the theme's lilac), shaded by the angle to ``light``, and rotated by ``R``. With
    ``material`` ("matte", "plastic", "ceramic", "metal", "glass", "paper", "glow"; see ``Scene3D.lit``) it is lit
    instead by lights that move with the camera, with highlights and rims. ``place`` puts the image on the page;
    otherwise call ``S.place`` later, after more surfaces."""
    V = np.asarray(V, float) @ (np.eye(3) if R is None else np.asarray(R, float)).T
    if colors is None:
        colors = curvature_colors(values, scale) if values is not None else np.tile(np.array(_hex_rgb(math_theme().lilac)) * 255, (len(V), 1))
    N = vertex_normals(V, F)
    if material is not None:
        Nn = N * np.array([b[1] - b[0] for b in S.box]) / S.aspect   # normals in the drawn space (inverse scaling)
        col = S.lit(Nn / (np.linalg.norm(Nn, axis=1, keepdims=True) + 1e-300), colors, material)
    else:
        L = np.asarray(light, float)
        L /= np.linalg.norm(L)
        lam = np.abs(N @ L)
        col = np.clip(np.asarray(colors, float) * ((1 - shade) + shade * lam)[:, None], 0, 255)
    sx_, sy_, d = S.proj_local(V[:, 0], V[:, 1], V[:, 2])
    r = S.res
    S._opaque(sx_[F] * r, sy_[F] * r, d[F], col[F])
    if place:
        S.place(name)
