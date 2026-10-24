"""Measures: weighted point clouds and Gaussian mixtures with exact densities, scores and samples.

    c = sp.Cloud(points, weights=None)          # n atoms in R^d, weights normalised to 1
    c = sp.Cloud.moons(400, seed=1)             # also .ring, .crescent, .blobs, .spiral, .gaussian
    g = sp.GMM(weights, means, covs)            # covs: one number, one per component, or (K, d, d)
    g = sp.GMM.ring(8, radius=2, std=0.25)      # the 8-Gaussian ring (also GMM.lattice)
    g.pdf(X) g.logpdf(X) g.score(X)             # X (..., d); score = ∇ log p, exact
    g.grid(P, n=96)                             # (F, xs, ys) on a plot's window, F[i, j] at (xs[j], ys[i])
    g.sample(n, seed) g.affine(A, b) g.convolve(cov) g.scale(a) g.responsibilities(X)

Everything is numpy; ``GMM.affine`` / ``convolve`` / ``scale`` return new mixtures (the law of A·x + b, of x plus
independent N(0, cov) noise, of a·x), which is what diffusion marginals are made of.
"""
from __future__ import annotations

import numpy as np

from ._rng import substream

__all__ = ["Cloud", "GMM"]


def _rng(seed, key):
    return seed if isinstance(seed, np.random.Generator) else substream(0 if seed is None else seed, key)


class Cloud:
    """A discrete measure: ``n`` atoms ``x`` (n, d) with weights ``w`` (n,) summing to 1 (uniform by default)."""

    def __init__(self, points, weights=None):
        x = np.asarray(points, float)
        if x.ndim == 1:
            x = x[:, None]
        if x.ndim != 2 or not len(x):
            raise ValueError("Cloud: points as an (n, d) array, n ≥ 1")
        w = np.full(len(x), 1.0 / len(x)) if weights is None else np.asarray(weights, float).ravel()
        if w.shape != (len(x),) or (w < 0).any() or not w.sum() > 0:
            raise ValueError("Cloud: weights must be n non-negative numbers, not all zero")
        self.x = x
        self.w = w / w.sum()

    def __len__(self):
        return len(self.x)

    def __repr__(self):
        return f"Cloud(n={len(self)}, d={self.d})"

    @property
    def n(self) -> int:
        return len(self.x)

    @property
    def d(self) -> int:
        return self.x.shape[1]

    @property
    def mean(self) -> np.ndarray:
        return self.w @ self.x

    @property
    def cov(self) -> np.ndarray:
        c = self.x - self.mean
        return (c * self.w[:, None]).T @ c

    def affine(self, A, b=0.0) -> "Cloud":
        """The pushforward under x ↦ A x + b (A a number or a d × d matrix)."""
        A = np.asarray(A, float)
        y = self.x * A if A.ndim == 0 else self.x @ A.T
        return Cloud(y + np.asarray(b, float), self.w)

    def sample(self, n: int, seed=0) -> np.ndarray:
        """``n`` draws (with replacement, by weight), (n, d)."""
        g = _rng(seed, "cloud-sample")
        return self.x[g.choice(self.n, size=int(n), p=self.w)]

    # ---------------------------------------------------------------- shapes
    @classmethod
    def gaussian(cls, n: int, mean=(0.0, 0.0), std=1.0, seed=0) -> "Cloud":
        """``n`` draws of N(mean, std²·I)."""
        mean = np.asarray(mean, float)
        return cls(mean + std * _rng(seed, "gaussian").standard_normal((int(n), len(mean))))

    @classmethod
    def moons(cls, n: int, noise: float = 0.08, seed=0) -> "Cloud":
        """Two interleaved half circles (n points), centred near the origin, about 3 wide."""
        g = _rng(seed, "moons")
        n1 = int(n) // 2
        a = np.pi * g.random(n1)
        b = np.pi * g.random(int(n) - n1)
        p = np.r_[np.c_[np.cos(a), np.sin(a)], np.c_[1 - np.cos(b), 0.5 - np.sin(b)]]
        p = (p - [0.5, 0.25]) * 1.5
        return cls(p + noise * g.standard_normal(p.shape))

    @classmethod
    def ring(cls, n: int, radius: float = 1.5, noise: float = 0.06, center=(0.0, 0.0), seed=0) -> "Cloud":
        """A noisy circle."""
        g = _rng(seed, "ring")
        a = 2 * np.pi * g.random(int(n))
        r = radius + noise * g.standard_normal(int(n))
        return cls(np.asarray(center, float) + np.c_[r * np.cos(a), r * np.sin(a)])

    @classmethod
    def crescent(cls, n: int, radius: float = 1.3, width: float = 0.35, center=(0.0, 0.0), seed=0) -> "Cloud":
        """A thick crescent (a lune: the disc minus an offset disc), opening to the right."""
        g = _rng(seed, "crescent")
        out = []
        while sum(len(o) for o in out) < n:
            p = g.uniform(-radius, radius, (4 * int(n) + 16, 2))
            inside = (p ** 2).sum(1) <= radius ** 2
            cut = ((p - [radius * (1 - width) * 0.9, 0.0]) ** 2).sum(1) <= (radius * (1 - width * 0.4)) ** 2
            out.append(p[inside & ~cut])
        return cls(np.concatenate(out)[:int(n)] + np.asarray(center, float))

    @classmethod
    def blobs(cls, n: int, centers, std=0.2, seed=0) -> "Cloud":
        """``n`` points split evenly over Gaussian blobs at ``centers``."""
        c = np.asarray(centers, float)
        g = _rng(seed, "blobs")
        k = np.arange(int(n)) % len(c)
        return cls(c[k] + np.asarray(std, float) * g.standard_normal((int(n), c.shape[1])))

    @classmethod
    def spiral(cls, n: int, turns: float = 1.5, radius: float = 1.6, noise: float = 0.05, seed=0) -> "Cloud":
        """An Archimedean spiral arm."""
        g = _rng(seed, "spiral")
        s = np.sqrt(g.random(int(n)))
        a = 2 * np.pi * turns * s
        p = np.c_[radius * s * np.cos(a), radius * s * np.sin(a)]
        return cls(p + noise * g.standard_normal(p.shape))


class GMM:
    """A Gaussian mixture Σ_k w_k N(μ_k, Σ_k) in R^d. ``covs``: one number (σ² for all), K numbers (σ_k²·I) or K
    d × d matrices. Exact pdf, log-pdf, score ∇ log p, samples; closed under affine maps and added Gaussian noise."""

    def __init__(self, weights, means, covs=1.0):
        mu = np.asarray(means, float)
        if mu.ndim == 1:
            mu = mu[:, None]
        K, d = mu.shape
        w = np.full(K, 1.0 / K) if weights is None else np.asarray(weights, float).ravel()
        if w.shape != (K,) or (w < 0).any() or not w.sum() > 0:
            raise ValueError("GMM: K non-negative weights")
        c = np.asarray(covs, float)
        if c.ndim == 0:
            S = np.broadcast_to(c * np.eye(d), (K, d, d)).copy()
        elif c.ndim == 1:
            S = c[:, None, None] * np.eye(d)
        elif c.ndim == 2 and d > 1 and c.shape == (d, d):
            S = np.broadcast_to(c, (K, d, d)).copy()
        else:
            S = c.reshape(K, d, d).copy()
        S = 0.5 * (S + np.swapaxes(S, 1, 2))
        self.w, self.mu, self.S = w / w.sum(), mu, S
        self._chol = np.linalg.cholesky(S)
        self._inv = np.linalg.inv(S)
        self._logdet = 2 * np.log(np.diagonal(self._chol, axis1=1, axis2=2)).sum(1)
        diag = S[:, np.arange(d), np.arange(d)]
        off = S - diag[:, :, None] * np.eye(d)[None]
        # isotropic components (σ_k² I): distances by one matrix product, much faster for many components
        self._iso = bool(np.allclose(off, 0) and np.allclose(diag, diag[:, :1]))
        self._s2 = diag[:, 0].copy()

    def __repr__(self):
        return f"GMM(K={self.K}, d={self.d})"

    @property
    def K(self) -> int:
        return len(self.w)

    @property
    def d(self) -> int:
        return self.mu.shape[1]

    @property
    def mean(self) -> np.ndarray:
        return self.w @ self.mu

    @property
    def cov(self) -> np.ndarray:
        m = self.mean
        c = self.mu - m
        return np.einsum("k,kij->ij", self.w, self.S) + (c * self.w[:, None]).T @ c

    # ---------------------------------------------------------------- shapes
    @classmethod
    def ring(cls, k: int = 8, radius: float = 2.0, std: float = 0.25, phase: float = 0.0) -> "GMM":
        """``k`` equal Gaussians (std ``std``) evenly round a circle."""
        a = phase + 2 * np.pi * np.arange(k) / k
        return cls(None, np.c_[radius * np.cos(a), radius * np.sin(a)], std ** 2)

    @classmethod
    def lattice(cls, n: int = 3, spacing: float = 1.5, std: float = 0.2) -> "GMM":
        """An n × n grid of equal Gaussians centred on the origin."""
        g = (np.arange(n) - (n - 1) / 2) * spacing
        X, Y = np.meshgrid(g, g)
        return cls(None, np.c_[X.ravel(), Y.ravel()], std ** 2)

    @classmethod
    def fit_cloud(cls, cloud: Cloud, std: float) -> "GMM":
        """A Gaussian of std ``std`` on every atom (a kernel density estimate with the cloud's weights)."""
        return cls(cloud.w, cloud.x, std ** 2)

    # ---------------------------------------------------------------- evaluation
    def _iso_lp(self, X):
        d2 = (X ** 2).sum(1)[:, None] - 2 * X @ self.mu.T + (self.mu ** 2).sum(1)[None]
        d2 = np.maximum(d2, 0.0)
        return np.log(np.maximum(self.w, 1e-300))[None] - 0.5 * (d2 / self._s2[None] + self._logdet[None]
                                                                 + self.d * np.log(2 * np.pi))

    def _parts(self, X):
        """log w_k + log N(x; μ_k, Σ_k) (N, K) and the whitened differences, for X (N, d)."""
        if self._iso:
            return self._iso_lp(X), None
        diff = X[:, None, :] - self.mu[None]  # (N, K, d)
        m = np.einsum("nki,kij,nkj->nk", diff, self._inv, diff)
        lp = np.log(np.maximum(self.w, 1e-300))[None] - 0.5 * (m + self._logdet[None] + self.d * np.log(2 * np.pi))
        return lp, diff

    def _flat(self, X):
        X = np.asarray(X, float)
        if self.d == 1 and (X.ndim == 0 or X.shape[-1] != 1):
            X = X[..., None]
        return X.reshape(-1, self.d), X.shape[:-1]

    def logpdf(self, X) -> np.ndarray:
        """log p at points X (..., d) → (...)."""
        Xf, sh = self._flat(X)
        lp, _ = self._parts(Xf)
        mx = lp.max(1, keepdims=True)
        return (mx[:, 0] + np.log(np.exp(lp - mx).sum(1))).reshape(sh)

    def pdf(self, X) -> np.ndarray:
        """p at points X (..., d) → (...)."""
        return np.exp(self.logpdf(X))

    def responsibilities(self, X) -> np.ndarray:
        """The posterior of the component given x, (..., K)."""
        Xf, sh = self._flat(X)
        lp, _ = self._parts(Xf)
        lp -= lp.max(1, keepdims=True)
        r = np.exp(lp)
        return (r / r.sum(1, keepdims=True)).reshape(sh + (self.K,))

    def score(self, X) -> np.ndarray:
        """∇ log p at points X (..., d) → (..., d): Σ_k r_k(x) Σ_k⁻¹ (μ_k − x), exact."""
        Xf, sh = self._flat(X)
        lp, diff = self._parts(Xf)
        lp -= lp.max(1, keepdims=True)
        r = np.exp(lp)
        r /= r.sum(1, keepdims=True)
        if diff is None:
            q = r / self._s2[None]
            g = q @ self.mu - q.sum(1, keepdims=True) * Xf
            return g.reshape(sh + (self.d,))
        g = -np.einsum("nk,kij,nkj->ni", r, self._inv, diff)
        return g.reshape(sh + (self.d,))

    def grid(self, P, n: int = 96, pad: float = 0.0):
        """The density on an ``n`` × ``n`` grid over the plot ``P``'s window (2D): (F, xs, ys), F[i, j] at
        (xs[j], ys[i]); ``pad`` widens the window by that fraction on every side."""
        if self.d != 2:
            raise ValueError("GMM.grid: a 2D mixture")
        dx, dy = (P.xb - P.xa) * pad, (P.yb - P.ya) * pad
        xs = np.linspace(P.xa - dx, P.xb + dx, n)
        ys = np.linspace(P.ya - dy, P.yb + dy, n)
        X, Y = np.meshgrid(xs, ys)
        return self.pdf(np.stack([X, Y], -1)), xs, ys

    # ---------------------------------------------------------------- sampling and maps
    def sample(self, n: int, seed=0, labels: bool = False):
        """``n`` draws, (n, d) (stratified over components by weight, then shuffled: reproducible for a seed);
        ``labels=True`` also returns each draw's component."""
        g = _rng(seed, "gmm-sample")
        n = int(n)
        k = g.choice(self.K, size=n, p=self.w)
        z = g.standard_normal((n, self.d))
        x = self.mu[k] + np.einsum("nij,nj->ni", self._chol[k], z)
        return (x, k) if labels else x

    def sample_with(self, z, k) -> np.ndarray:
        """Draws from given standard normals ``z`` (n, d) and components ``k`` (n,): μ_k + L_k z. Coherent
        particles: the same z under a changing mixture move smoothly."""
        z = np.asarray(z, float)
        k = np.asarray(k, int)
        return self.mu[k] + np.einsum("nij,nj->ni", self._chol[k], z)

    def affine(self, A, b=0.0) -> "GMM":
        """The law of A x + b (A a number or d × d)."""
        A = np.asarray(A, float)
        A = A * np.eye(self.d) if A.ndim == 0 else A
        mu = self.mu @ A.T + np.asarray(b, float)
        S = np.einsum("ij,kjl,ml->kim", A, self.S, A)
        return GMM(self.w, mu, S)

    def scale(self, a: float) -> "GMM":
        """The law of a·x."""
        return self.affine(float(a))

    def convolve(self, cov) -> "GMM":
        """The law of x + ε, ε ~ N(0, cov) independent (cov a number σ² or d × d)."""
        c = np.asarray(cov, float)
        c = c * np.eye(self.d) if c.ndim == 0 else c
        return GMM(self.w, self.mu, self.S + c[None])

    def marginal(self, axis: int = 0) -> "GMM":
        """The 1D marginal along coordinate ``axis``."""
        return GMM(self.w, self.mu[:, [axis]], self.S[:, axis, axis])
