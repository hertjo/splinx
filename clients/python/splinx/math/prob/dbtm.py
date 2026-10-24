"""Discrete Beckmann transport on products of simplices, after J. Herter, "Discrete Beckmann Transport on Products of
Simplices: Convergence, Sharp Commitment and a Schedule Rule" (cited below as [H]); the model exactly as there.

    code = sp.HierarchicalCode((3, 3), words=[...])      # word w ↦ (cluster, word in cluster): a vertex of Δ² × Δ²
    F = sp.DBTMField((3, 3), a=(5, 1), sigma=0.55)      # the exact autonomous field of [H, Prop. 3.3]
    F.b(x)  F.M(x)  F.pbar(x)                            # b = a_k M (p̄ − x), [H, Lemma 3.6]
    paths = F.flow(x0, ds=0.004)                         # the flow Ẋ = b(X), absorbed within 0.02 of a vertex
    F.commit_times()  F.flow_times()                     # t*_k [H, Eq. 15] and ς*_k [H, Eq. 17]
    F.posterior_entropy(ts)                              # H(x₁ | I_t) / log v_k per level, Monte Carlo [H, Fig. 1]
    view = sp.CoarseToFine(X, F, n=60)                   # prior particles on the flow: soft → violet (cluster
    sx.add(view); sx.play(view.run(1.4))                 # resolved, in its word triangle) → sky (word resolved)

The model [H, §3]: a state x = (x^{(1)}, …, x^{(K)}) stacks one block x^{(k)} ∈ R^{v_k} per level; data are vertices
e_j = (e_{j_1}, …, e_{j_K}) with weights π_j; the prior is N(0, Σ), Σ = diag(σ_k² I); level k interpolates on its
own schedule α_k(t) = (1 − t)^{a_k}: I_t^{(k)} = α_k(t) x₀^{(k)} + (1 − α_k(t)) x₁^{(k)}, t ~ U[0, 1] [H, Assumption
3.2]. The autonomous field b(x) = E[İ_t | I_t = x] averages over t as well [H, Eq. 1]; in closed form [H, Prop. 3.3]

    b^{(k)}(x) = ∫₀¹ Σ_j w_j(t, x) · a_k / (1 − t) · (e_{j_k} − x^{(k)}) dt,

w_j(t, x) the posterior of (t, j) given I_t = x (Gaussian likelihoods [H, Eq. 4]). As in [H, App. G] the t-integral is
a sum over a grid on [0, 0.995] with log-sum-exp weights. Flat DBTM is K = 1.

What [H] proves, and what is used here: the field is smooth off the data and pulls each block towards points of its
own simplex [H, Prop. 3.4]; all blocks share one speed M(x) ≥ 1 [H, Lemma 3.6]; for a.e. prior start the flow
reaches the data in finite time with E τ ≤ 1 and the one-step map pushes the prior to the data [H, Thm. 3.8]; for
product-uniform data each block commits at t*_k = 1 − (1 + σ_k √(2 log(v_k − 1)))^(−1/a_k) [H, Thm. 4.5], the flow
crosses the same thresholds at flow time ς*_k = −ln(1 − t*_k) [H, Cor. 4.8], keeps the order of each block's
coordinates so the map is the blockwise argmax [H, Thm. 4.9], and with a_c > a_f resolves the coarse block first
[H, Cor. 4.13].
"""
from __future__ import annotations

import itertools
import math

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["HierarchicalCode", "DBTMField", "CoarseToFine", "CommitmentPlot"]


class HierarchicalCode:
    """A hierarchical code [H, Def. 3.1]: an injective map γ from a vocabulary to tuples (c⁽¹⁾, …, c⁽ᴷ⁾) ∈ Π [v_k],
    level 1 the coarsest. ``sizes`` (v₁, …, v_K); ``words``: names in code order (word i gets the i-th tuple in
    lexicographic order; default the tuples themselves). ``vertex(w)`` is the stacked one-hot vector of word w."""

    def __init__(self, sizes, words=None):
        self.sizes = tuple(int(v) for v in sizes)
        self.tuples = list(itertools.product(*[range(v) for v in self.sizes]))
        n = len(self.tuples) if words is None else len(words)
        if n > len(self.tuples):
            raise ValueError(f"HierarchicalCode: {n} words but only {len(self.tuples)} code tuples")
        self.words = list(words) if words is not None else [str(t) for t in self.tuples]
        self.tuples = self.tuples[:n]

    @property
    def D(self) -> int:
        return sum(self.sizes)

    def code(self, w) -> tuple:
        i = self.words.index(w) if not isinstance(w, (int, np.integer)) else int(w)
        return self.tuples[i]

    def vertex(self, w) -> np.ndarray:
        """The stacked one-hot vertex of word w (a name or an index)."""
        return np.concatenate([np.eye(v)[c] for v, c in zip(self.sizes, self.code(w))])

    def decode(self, x):
        """The word whose code is the blockwise argmax of x (None when that tuple is unused)."""
        x = np.asarray(x, float)
        c, o = [], 0
        for v in self.sizes:
            c.append(int(np.argmax(x[o:o + v])))
            o += v
        c = tuple(c)
        return self.words[self.tuples.index(c)] if c in self.tuples else None


class DBTMField:
    """The exact autonomous field of discrete Beckmann transport on Δ^{v₁−1} × … × Δ^{v_K−1} [H, Prop. 3.3], one
    block per level (one token; several positions are more blocks). ``a``: the schedule exponents a_k
    (α_k(t) = (1 − t)^{a_k}); ``sigma``: the prior scales σ_k (one number for all); ``weights``: the data weights
    π_j over all code tuples in lexicographic order (default uniform: product-uniform data), or a
    :class:`HierarchicalCode` (uniform over its words, unused tuples weight 0). ``ts``: the t-grid points on
    [0, 0.995] [H, App. G]. Defaults a = (5, 1), σ = 0.55: the figures of [H]."""

    def __init__(self, sizes=(3, 3), a=(5.0, 1.0), sigma=0.55, weights=None, ts: int = 200):
        self.sizes = tuple(int(v) for v in sizes)
        K = len(self.sizes)
        self.a = np.broadcast_to(np.asarray(a, float), (K,)).copy()
        self.sigma = np.broadcast_to(np.asarray(sigma, float), (K,)).copy()
        if (self.a <= 0).any() or (self.sigma <= 0).any() or min(self.sizes) < 2:
            raise ValueError("DBTMField: a_k > 0, σ_k > 0, v_k ≥ 2")
        self.J = np.array(list(itertools.product(*[range(v) for v in self.sizes])), np.int64)  # (n_j, K)
        if isinstance(weights, HierarchicalCode):
            used = set(weights.tuples)
            pi = np.array([1.0 if tuple(j) in used else 0.0 for j in self.J.tolist()])
        else:
            pi = np.ones(len(self.J)) if weights is None else np.asarray(weights, float).ravel()
        if pi.shape != (len(self.J),) or (pi < 0).any() or not pi.sum() > 0:
            raise ValueError(f"DBTMField: {len(self.J)} non-negative data weights")
        self.pi = pi / pi.sum()
        self.offsets = np.r_[0, np.cumsum(self.sizes)][:-1]
        self.D = int(sum(self.sizes))
        self.ts = np.linspace(0.0, 0.995, int(ts))
        self.vertices = np.array([np.concatenate([np.eye(v)[c] for v, c in zip(self.sizes, j)]) for j in self.J])
        self.support = self.vertices[self.pi > 0]

    def __repr__(self):
        return f"DBTMField(sizes={self.sizes}, a={self.a.tolist()}, sigma={self.sigma.tolist()})"

    def blocks(self, x):
        x = np.asarray(x, float)
        return [x[..., o:o + v] for o, v in zip(self.offsets, self.sizes)]

    # ---------------------------------------------------------------- the posterior and the field
    def _weights(self, X):
        """Posterior weights of (t, j) given I_t = x on the grid: (N, T, n_j), each x's summing to 1."""
        N = len(X)
        lw = np.broadcast_to(np.log(np.maximum(self.pi, 1e-300))[None, None, :], (N, len(self.ts), len(self.J))).copy()
        lw[:, :, self.pi <= 0] = -np.inf
        for k, (o, v) in enumerate(zip(self.offsets, self.sizes)):
            al = (1.0 - self.ts) ** self.a[k]  # (T,)
            xb = X[:, o:o + v]
            sq = (xb ** 2).sum(1)  # |x_k|²
            xj = xb[:, self.J[:, k]]  # x_k at each datum's vertex, (N, n_j)
            # |x_k − (1 − α) e_{j_k}|² = |x_k|² − 2(1 − α) x_k[j_k] + (1 − α)²
            d2 = sq[:, None, None] - 2 * (1 - al)[None, :, None] * xj[:, None, :] + ((1 - al) ** 2)[None, :, None]
            s2 = (al * self.sigma[k]) ** 2
            lw += -0.5 * v * np.log(2 * np.pi * s2)[None, :, None] - d2 / (2 * s2)[None, :, None]
        mx = lw.max(axis=(1, 2), keepdims=True)
        w = np.exp(lw - np.where(np.isfinite(mx), mx, 0.0))
        return w / w.sum(axis=(1, 2), keepdims=True)

    def M_pbar(self, x):
        """(M (N,), p̄ (N, D)) of [H, Eq. 6]: M the posterior mean of 1/(1 − t), p̄ the tilted posterior mean of the
        data vertex (block by block a point of its simplex)."""
        X = np.atleast_2d(np.asarray(x, float))
        w = self._weights(X)
        W1 = (w / (1.0 - self.ts)[None, :, None]).sum(1)  # (N, n_j)
        M = W1.sum(1)
        pbar = (W1 @ self.vertices) / M[:, None]
        return M, pbar

    def M(self, x) -> np.ndarray:
        return self.M_pbar(x)[0]

    def pbar(self, x) -> np.ndarray:
        return self.M_pbar(x)[1]

    def b(self, x) -> np.ndarray:
        """The field at points x (N, D) (or one point): block k is a_k M(x) (p̄⁽ᵏ⁾(x) − x⁽ᵏ⁾) [H, Lemma 3.6], the
        same as the integral of [H, Prop. 3.3] on the t-grid."""
        X = np.atleast_2d(np.asarray(x, float))
        M, pbar = self.M_pbar(X)
        rate = np.repeat(self.a, self.sizes)
        out = rate[None, :] * M[:, None] * (pbar - X)
        return out[0] if np.ndim(x) == 1 else out

    def project(self, x) -> np.ndarray:
        """x moved onto the affine hull (every block summing to 1) along the blocks' normals."""
        X = np.array(x, float)
        for o, v in zip(self.offsets, self.sizes):
            X[..., o:o + v] += (1.0 - X[..., o:o + v].sum(-1, keepdims=True)) / v
        return X

    # ---------------------------------------------------------------- the flow
    def nearest_vertex(self, x):
        """(index into ``support``, distance) of the nearest data vertex, per point."""
        X = np.atleast_2d(np.asarray(x, float))
        D = np.linalg.norm(X[:, None, :] - self.support[None], axis=2)
        k = D.argmin(1)
        return k, D[np.arange(len(X)), k]

    def flow(self, x0, ds: float = 0.004, s_max: float = 3.0, stop: float = 0.02, project: bool = True):
        """Integrate Ẋ_s = b(X_s) from the points ``x0`` (N, D) with the midpoint rule in flow time s, re-projected
        onto the affine hull after every step (``project``; [H, App. G]), each path stopping (absorbed) once within
        ``stop`` of a data vertex — then it is set to that vertex. A step is shortened near a vertex, where b grows
        like the inverse distance [H, Thm. 3.7]. Returns a dict: ``s`` (T,) the times, ``X`` (T, N, D) the states
        (absorbed paths stay at their vertex), ``tau`` (N,) the absorption times (inf if not absorbed by
        ``s_max``), ``end`` (N,) the support index reached."""
        X = np.atleast_2d(np.array(x0, float))
        if project:
            X = self.project(X)
        N = len(X)
        live = np.ones(N, bool)
        tau = np.full(N, np.inf)
        end = np.full(N, -1)
        s, out, ss = 0.0, [X.copy()], [0.0]
        while live.any() and s < s_max - 1e-12:
            idx = np.flatnonzero(live)
            Y = X[idx]
            k, dist = self.nearest_vertex(Y)
            v1 = self.b(Y)
            sp = np.linalg.norm(v1, axis=1)
            h = np.minimum(ds, 0.25 * np.maximum(dist - stop * 0.5, 1e-6) / np.maximum(sp, 1e-12))
            h = np.minimum(h, s_max - s)
            hs = float(h.min()) if len(h) else ds
            hs = max(hs, 1e-5)
            Ym = Y + 0.5 * hs * v1
            Y2 = Y + hs * self.b(Ym)
            if project:
                Y2 = self.project(Y2)
            X[idx] = Y2
            s += hs
            k, dist = self.nearest_vertex(Y2)
            done = dist < stop
            if done.any():
                di = idx[done]
                X[di] = self.support[k[done]]
                tau[di] = s
                end[di] = k[done]
                live[di] = False
            out.append(X.copy())
            ss.append(s)
        return {"s": np.array(ss), "X": np.array(out), "tau": tau, "end": end}

    def streamline(self, x0, h: float = 0.012, n: int = 2400, stop: float = 0.02) -> np.ndarray:
        """A streamline through x0 at unit speed (midpoint steps of length h along b/|b|, re-projected onto the
        hull), stopped within ``stop`` of a vertex — as the figures of [H] draw the field. (n_points, D)."""
        x = self.project(np.asarray(x0, float))
        pts = [x.copy()]
        for _ in range(n):
            v = self.b(x)
            sp = np.linalg.norm(v)
            if sp < 1e-12:
                break
            x2 = x + 0.5 * h * v / sp
            v2 = self.b(x2)
            x = self.project(x + h * v2 / (np.linalg.norm(v2) + 1e-12))
            pts.append(x.copy())
            k, d = self.nearest_vertex(x)
            if d[0] < stop:
                pts.append(self.support[k[0]].copy())
                break
        return np.array(pts)

    # ---------------------------------------------------------------- commitment
    def thresholds(self) -> np.ndarray:
        """s_{v_k} = √(2 log(v_k − 1)) per level [H, Thm. 4.2] (0 for v_k = 2)."""
        return np.sqrt(2 * np.log(np.maximum(np.asarray(self.sizes, float) - 1, 1.0)))

    def commit_times(self) -> np.ndarray:
        """t*_k = 1 − (1 + σ_k √(2 log(v_k − 1)))^(−1/a_k) [H, Eq. 15]: when level k of the interpolant commits
        (product-uniform data). Increasing in k when σ_k s_k is non-decreasing, a₁ > a₂ > … and v_k ≥ 3 for k ≥ 2
        [H, Thm. 4.5]."""
        return 1.0 - (1.0 + self.sigma * self.thresholds()) ** (-1.0 / self.a)

    def flow_times(self) -> np.ndarray:
        """ς*_k = ln(1 + σ_k √(2 log(v_k − 1))) / a_k = −ln(1 − t*_k) [H, Eq. 17]: where the flow (in the flow time
        ς = ∫ M ds) crosses the same thresholds."""
        return np.log(1.0 + self.sigma * self.thresholds()) / self.a

    def snr(self, t) -> np.ndarray:
        """ρ_k(t) = (1 − α_k) / (α_k σ_k) per level, (len(t), K) [H, Thm. 4.5]."""
        t = np.atleast_1d(np.asarray(t, float))
        al = (1 - t[:, None]) ** self.a[None]
        return (1 - al) / (al * self.sigma[None])

    def posterior(self, x, t: float) -> list:
        """The per-block posteriors of the data vertex given I_t = x at a fixed t, for product-uniform data: a
        softmax with inverse temperature β_k(t) = (1 − α_k) / (α_k² σ_k²) [H, Prop. 4.1]; a list of (N, v_k)."""
        X = np.atleast_2d(np.asarray(x, float))
        out = []
        for k, xb in enumerate(self.blocks(X)):
            al = (1 - t) ** self.a[k]
            beta = (1 - al) / (al ** 2 * self.sigma[k] ** 2)
            z = beta * xb
            z -= z.max(1, keepdims=True)
            e = np.exp(z)
            out.append(e / e.sum(1, keepdims=True))
        return out

    def posterior_entropy(self, ts, draws: int = 400, seed=0) -> np.ndarray:
        """H(x₁⁽ᵏ⁾ | I_t) / log v_k per level at the times ``ts``, (len(ts), K): Monte Carlo over ``draws`` pairs
        (x₀, x₁), exact softmax posteriors [H, Prop. 4.1, Fig. 1 bottom]; product-uniform data."""
        from ._rng import substream
        g = substream(seed, "dbtm-entropy")
        out = np.zeros((len(ts), len(self.sizes)))
        z = [g.standard_normal((draws, v)) for v in self.sizes]
        c = [g.integers(0, v, draws) for v in self.sizes]
        for i, t in enumerate(np.asarray(ts, float)):
            for k, v in enumerate(self.sizes):
                al = (1 - t) ** self.a[k]
                x = al * self.sigma[k] * z[k] + (1 - al) * np.eye(v)[c[k]]
                p = self.posterior(np.concatenate([x if j == k else np.full((draws, w), 1 / w)
                                                   for j, w in enumerate(self.sizes)], 1), t)[k]
                H = -(p * np.log(np.maximum(p, 1e-300))).sum(1).mean()
                out[i, k] = H / math.log(v)
        return out


# ---------------------------------------------------------------- drawn
class CoarseToFine:
    """Prior particles moved by the exact field on a :class:`ProductSimplex` view ``X`` (sizes (3, 2) or (3, 3)):
    ``n`` draws x₀ ~ N(0, Σ), projected onto the affine hull and integrated once with re-projection after every
    step as in [H, App. G] (:meth:`DBTMField.flow`), then replayed: ``s`` is the flow time (a Value; ``view.run(1.4)``). A particle is soft while undecided, violet
    once its cluster block is within ``tol`` of a vertex (it has entered its cluster's word triangle) and sky once
    its word block is too. ``trails``: the last stretch of each path. ``readout(x, y)``: resolved counts per level."""

    def __init__(self, X, field: DBTMField, n: int = 60, seed=0, ds: float = 0.004,
                 s_max: float = 3.0, tol: float = 0.05, r: float = 1.9, trails: float = 0.18):
        from ._rng import substream
        if tuple(X.sizes) != tuple(field.sizes):
            raise ValueError("CoarseToFine: the view and the field must have the same sizes")
        self.X, self.F, self.tol, self.r, self.trail = X, field, tol, r, trails
        z = substream(seed, "dbtm-prior").standard_normal((int(n), field.D))
        x0 = z * np.repeat(field.sigma, field.sizes)[None]
        self.path = field.flow(x0, ds=ds, s_max=s_max)
        self.S = self.path["s"]
        self.Xs = self.path["X"]  # (T, N, D)
        self.hull = self.Xs
        self.s = Value(0.0)
        # per step: which particles have their cluster / word block resolved
        dist = []
        for o, v in zip(field.offsets, field.sizes):
            B = self.Xs[..., o:o + v]
            dist.append(np.linalg.norm(B - np.eye(v)[B.argmax(-1)], axis=-1))
        self.resolved = [d < tol for d in dist]  # list of (T, N)
        self.__name__ = "CoarseToFine"

    def run(self, s: float | None = None, ease=None) -> Animation:
        """Advance the flow time to ``s`` (default: until every particle is absorbed)."""
        return self.s.to(float(self.S[-1] if s is None else s), ease)

    def _at(self, s):
        i = int(np.clip(np.searchsorted(self.S, s, side="right") - 1, 0, len(self.S) - 1))
        j = min(i + 1, len(self.S) - 1)
        u = 0.0 if j == i else float(np.clip((s - self.S[i]) / (self.S[j] - self.S[i]), 0, 1))
        return i, j, u

    def state(self, s=None):
        """(hull points (N, D), cluster resolved (N,), word resolved (N,)) at flow time s (default now)."""
        s = float(self.s() if s is None else s)
        i, j, u = self._at(s)
        Z = (1 - u) * self.hull[i] + u * self.hull[j]
        return Z, self.resolved[0][i], self.resolved[-1][i]

    def __call__(self):
        from .bands import particles
        t = T()
        s = float(self.s())
        Z, c_ok, w_ok = self.state(s)
        Q, _ = self.X.pt(Z)
        if self.trail > 0:
            i0, _, _ = self._at(max(0.0, s - self.trail))
            i1, j1, u = self._at(s)
            if i1 > i0:
                seg = self.X.pt(self.hull[i0:i1 + 1])[0]  # (m, N, 2)
                seg = np.concatenate([seg, Q[None]], 0)
                from ...plot.fields import _emit
                _emit(np.swapaxes(seg, 0, 1), False, {"stroke": t.soft, "width": 0.6, "fill": None,
                                                      "opacity": 45, "cap": "round"})
        state = np.where(w_ok, 2, np.where(c_ok, 1, 0))
        particles(None, Q, r=self.r, groups=state, colors=[t.soft, t.violet, t.sky], clip=False)

    def readout(self, x: float, y: float, size: float = 10.0, names=("cluster", "word")):
        """A drawing function: how many particles have resolved each level now."""
        def draw():
            from ...anim.timeline import decimal
            t = T()
            _, c_ok, w_ok = self.state()
            n = len(c_ok)
            for k, (lab, ok, col) in enumerate(((names[0], c_ok, t.violet), (names[-1], w_ok, t.sky))):
                yy = y + k * size * 1.6
                w = _draw.text(lab, x, yy, size * 0.95, col)
                decimal(int(ok.sum()), x + 52, yy, size, 0, t.ink, suffix=r"$/\,%d$" % n)
        draw.__name__ = "CoarseToFineReadout"
        return draw


class CommitmentPlot:
    """The posterior entropy H(x₁⁽ᵏ⁾ | I_t) / log v_k of each level against interpolation time t on the plot ``P``
    (x: t ∈ [0, 1], y: [0, 1]), Monte Carlo as in [H, Fig. 1 bottom], with the commitment times t*_k of
    [H, Thm. 4.5] as dotted verticals: level 1 (coarse) violet, the last (fine) sky. ``t`` (a Value or None): a
    cursor."""

    def __init__(self, P, field: DBTMField, n_t: int = 49, draws: int = 600, seed=0, t=None):
        self.P, self.F = P, field
        self.ts = np.linspace(0.005, 0.995, n_t)
        self.H = field.posterior_entropy(self.ts, draws, seed)
        self.t = t
        self.__name__ = "CommitmentPlot"

    def __call__(self):
        t = T()
        P = self.P
        K = len(self.F.sizes)
        cols = [t.violet, t.sky] if K == 2 else [t.violet] + [t.lilac] * (K - 2) + [t.sky]
        _draw.multi([[(P.x0, P.y0 + P.h), (P.x0 + P.w, P.y0 + P.h)], [(P.x0, P.y0), (P.x0, P.y0 + P.h)]],
                    stroke=t.major, width=0.7, fill=None)
        for k in range(K):
            ts = self.F.commit_times()[k]
            _draw.line(float(P.X(ts)), P.y0, float(P.X(ts)), P.y0 + P.h, stroke=cols[k], width=0.8, dash=[1.5, 2.5],
                       opacity=80)
            _draw.poly(np.c_[P.X(self.ts), P.Y(self.H[:, k])], stroke=cols[k], width=1.5, fill=None)
        if self.t is not None:
            u = float(self.t() if callable(self.t) else self.t)
            _draw.line(float(P.X(u)), P.y0, float(P.X(u)), P.y0 + P.h, stroke=t.ink, width=0.6, opacity=60)
