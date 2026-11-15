r"""Weighted point clouds and Gaussian mixtures with exact densities, scores and samples.

This module holds the two kinds of probability measure the rest of the pack works with. A :class:`Cloud` is a
discrete measure (weighted atoms), the input of optimal transport and of empirical plots; a :class:`GMM` is a
Gaussian mixture with an exact density, log-density, score and sampler, which is what makes the diffusion,
flow-matching and bridge modules exact rather than learned. Both are plain numpy objects.

    c = sp.Cloud(points, weights=None)          # n atoms in d dimensions, weights normalised to 1
    c = sp.Cloud.moons(400, seed=1)             # also .ring, .crescent, .blobs, .spiral, .gaussian
    g = sp.GMM(weights, means, covs)            # covs: one number, one per component, or (K, d, d)
    g = sp.GMM.ring(8, radius=2, std=0.25)      # the 8-Gaussian ring (also GMM.lattice)
    g.pdf(X) g.logpdf(X) g.score(X)             # X (..., d); the score is the exact gradient of log p
    g.grid(P, n=96)                             # (F, xs, ys) on a plot's window, F[i, j] at (xs[j], ys[i])
    g.sample(n, seed) g.affine(A, b) g.convolve(cov) g.scale(a) g.responsibilities(X)

``GMM.affine``, ``convolve`` and ``scale`` return new mixtures: the law of $A x + b$, of $x + \varepsilon$ with
independent $\varepsilon \sim \mathcal{N}(0, C)$, and of $a x$. These are exactly the operations that diffusion
marginals are made of."""
from __future__ import annotations

import numpy as np

from ._rng import substream

__all__ = ["Cloud", "GMM"]


def _rng(seed, key):
    return seed if isinstance(seed, np.random.Generator) else substream(0 if seed is None else seed, key)


class Cloud:
    r"""A discrete measure of weighted atoms in $\mathbb{R}^d$.

    The atoms are ``x`` (n, d) and the weights ``w`` (n,) are normalised to sum to 1 (uniform by default), so the
    measure is $\mu = \sum_i w_i \delta_{x_i}$. The class methods build common test shapes (moons, a ring, a
    crescent, blobs, a spiral, a Gaussian sample)."""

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
        r"""The pushforward under the affine map $x \mapsto A x + b$.

        ``A`` is a number or a $d \times d$ matrix; the weights are kept."""
        A = np.asarray(A, float)
        y = self.x * A if A.ndim == 0 else self.x @ A.T
        return Cloud(y + np.asarray(b, float), self.w)

    def sample(self, n: int, seed=0) -> np.ndarray:
        """Draw ``n`` atoms with replacement, by weight, as an (n, d) array."""
        g = _rng(seed, "cloud-sample")
        return self.x[g.choice(self.n, size=int(n), p=self.w)]

    # ---------------------------------------------------------------- shapes
    @classmethod
    def gaussian(cls, n: int, mean=(0.0, 0.0), std=1.0, seed=0) -> "Cloud":
        r"""Draw ``n`` points of the Gaussian $\mathcal{N}(m, s^2 I)$ with $m$ = ``mean`` and $s$ = ``std``."""
        mean = np.asarray(mean, float)
        return cls(mean + std * _rng(seed, "gaussian").standard_normal((int(n), len(mean))))

    @classmethod
    def moons(cls, n: int, noise: float = 0.08, seed=0) -> "Cloud":
        """Two interleaved half circles of ``n`` points in all, centred near the origin and about 3 units wide."""
        g = _rng(seed, "moons")
        n1 = int(n) // 2
        a = np.pi * g.random(n1)
        b = np.pi * g.random(int(n) - n1)
        p = np.r_[np.c_[np.cos(a), np.sin(a)], np.c_[1 - np.cos(b), 0.5 - np.sin(b)]]
        p = (p - [0.5, 0.25]) * 1.5
        return cls(p + noise * g.standard_normal(p.shape))

    @classmethod
    def ring(cls, n: int, radius: float = 1.5, noise: float = 0.06, center=(0.0, 0.0), seed=0) -> "Cloud":
        """A noisy circle of radius ``radius`` about ``center``."""
        g = _rng(seed, "ring")
        a = 2 * np.pi * g.random(int(n))
        r = radius + noise * g.standard_normal(int(n))
        return cls(np.asarray(center, float) + np.c_[r * np.cos(a), r * np.sin(a)])

    @classmethod
    def crescent(cls, n: int, radius: float = 1.3, width: float = 0.35, center=(0.0, 0.0), seed=0) -> "Cloud":
        """A thick crescent (a lune, the disc minus an offset disc), opening to the right."""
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
        """Split ``n`` points evenly over Gaussian blobs at ``centers``."""
        c = np.asarray(centers, float)
        g = _rng(seed, "blobs")
        k = np.arange(int(n)) % len(c)
        return cls(c[k] + np.asarray(std, float) * g.standard_normal((int(n), c.shape[1])))

    @classmethod
    def spiral(cls, n: int, turns: float = 1.5, radius: float = 1.6, noise: float = 0.05, seed=0) -> "Cloud":
        """One noisy arm of an Archimedean spiral, turning ``turns`` times out to ``radius``."""
        g = _rng(seed, "spiral")
        s = np.sqrt(g.random(int(n)))
        a = 2 * np.pi * turns * s
        p = np.c_[radius * s * np.cos(a), radius * s * np.sin(a)]
        return cls(p + noise * g.standard_normal(p.shape))


class GMM:
    r"""A Gaussian mixture in $\mathbb{R}^d$ with exact density, score and samples.

    The mixture is

    $$ p(x) = \sum_{k=1}^{K} w_k \, \mathcal{N}(x; \mu_k, \Sigma_k). $$

    ``covs`` is one number $s^2$ (the covariance $s^2 I$ for every component), $K$ numbers $s_k^2$ (covariances
    $s_k^2 I$) or $K$ matrices of size $d \times d$. The pdf, log-pdf, score $\nabla \log p$ and samples are exact,
    and the family is closed under affine maps and added Gaussian noise."""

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
        """Place ``k`` equal Gaussians of standard deviation ``std`` evenly round a circle."""
        a = phase + 2 * np.pi * np.arange(k) / k
        return cls(None, np.c_[radius * np.cos(a), radius * np.sin(a)], std ** 2)

    @classmethod
    def lattice(cls, n: int = 3, spacing: float = 1.5, std: float = 0.2) -> "GMM":
        r"""An $n \times n$ grid of equal Gaussians centred on the origin."""
        g = (np.arange(n) - (n - 1) / 2) * spacing
        X, Y = np.meshgrid(g, g)
        return cls(None, np.c_[X.ravel(), Y.ravel()], std ** 2)

    @classmethod
    def fit_cloud(cls, cloud: Cloud, std: float) -> "GMM":
        """Put a Gaussian of standard deviation ``std`` on every atom of a cloud.

        This is a kernel density estimate that keeps the cloud's weights."""
        return cls(cloud.w, cloud.x, std ** 2)

    # ---------------------------------------------------------------- evaluation
    def _iso_lp(self, X):
        d2 = (X ** 2).sum(1)[:, None] - 2 * X @ self.mu.T + (self.mu ** 2).sum(1)[None]
        d2 = np.maximum(d2, 0.0)
        return np.log(np.maximum(self.w, 1e-300))[None] - 0.5 * (d2 / self._s2[None] + self._logdet[None]
                                                                 + self.d * np.log(2 * np.pi))

    def _parts(self, X):
        r"""Per-component log terms $\log w_k + \log \mathcal{N}(x; \mu_k, \Sigma_k)$, shape (N, K), and the
        differences, for X (N, d)."""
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
        r"""The log-density $\log p$ at points ``X`` (..., d), returned with shape (...)."""
        Xf, sh = self._flat(X)
        lp, _ = self._parts(Xf)
        mx = lp.max(1, keepdims=True)
        return (mx[:, 0] + np.log(np.exp(lp - mx).sum(1))).reshape(sh)

    def pdf(self, X) -> np.ndarray:
        """The density $p$ at points ``X`` (..., d), returned with shape (...)."""
        return np.exp(self.logpdf(X))

    def responsibilities(self, X) -> np.ndarray:
        r"""The posterior probability of each component given $x$, shape (..., K).

        These are $r_k(x) = w_k \mathcal{N}(x; \mu_k, \Sigma_k) / p(x)$."""
        Xf, sh = self._flat(X)
        lp, _ = self._parts(Xf)
        lp -= lp.max(1, keepdims=True)
        r = np.exp(lp)
        return (r / r.sum(1, keepdims=True)).reshape(sh + (self.K,))

    def score(self, X) -> np.ndarray:
        r"""The exact score $\nabla \log p$ at points ``X`` (..., d), returned with shape (..., d).

        With the responsibilities $r_k(x)$,

        $$ \nabla \log p(x) = \sum_k r_k(x) \, \Sigma_k^{-1} (\mu_k - x). $$"""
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
        """The density on an ``n`` by ``n`` grid over the window of the plot ``P`` (2D mixtures only).

        Returns ``(F, xs, ys)`` with ``F[i, j]`` the density at ``(xs[j], ys[i])``. ``pad`` widens the window by
        that fraction on every side."""
        if self.d != 2:
            raise ValueError("GMM.grid: a 2D mixture")
        dx, dy = (P.xb - P.xa) * pad, (P.yb - P.ya) * pad
        xs = np.linspace(P.xa - dx, P.xb + dx, n)
        ys = np.linspace(P.ya - dy, P.yb + dy, n)
        X, Y = np.meshgrid(xs, ys)
        return self.pdf(np.stack([X, Y], -1)), xs, ys

    # ---------------------------------------------------------------- sampling and maps
    def sample(self, n: int, seed=0, labels: bool = False):
        """Draw ``n`` samples as an (n, d) array, reproducibly for a given seed.

        The components are drawn by weight, then each sample from its Gaussian. ``labels=True`` also returns each
        draw's component."""
        g = _rng(seed, "gmm-sample")
        n = int(n)
        k = g.choice(self.K, size=n, p=self.w)
        z = g.standard_normal((n, self.d))
        x = self.mu[k] + np.einsum("nij,nj->ni", self._chol[k], z)
        return (x, k) if labels else x

    def sample_with(self, z, k) -> np.ndarray:
        r"""Samples built from given standard normals ``z`` (n, d) and components ``k`` (n,).

        Each sample is $\mu_k + L_k z$ with $L_k$ the Cholesky factor of $\Sigma_k$. Keeping ``z`` and ``k`` fixed
        while the mixture changes gives coherent particles that move smoothly."""
        z = np.asarray(z, float)
        k = np.asarray(k, int)
        return self.mu[k] + np.einsum("nij,nj->ni", self._chol[k], z)

    def affine(self, A, b=0.0) -> "GMM":
        r"""The law of $A x + b$ for $x$ drawn from the mixture.

        ``A`` is a number or a $d \times d$ matrix. Component $k$ becomes
        $\mathcal{N}(A \mu_k + b, A \Sigma_k A^\top)$."""
        A = np.asarray(A, float)
        A = A * np.eye(self.d) if A.ndim == 0 else A
        mu = self.mu @ A.T + np.asarray(b, float)
        S = np.einsum("ij,kjl,ml->kim", A, self.S, A)
        return GMM(self.w, mu, S)

    def scale(self, a: float) -> "GMM":
        """The law of $a x$ for $x$ drawn from the mixture."""
        return self.affine(float(a))

    def convolve(self, cov) -> "GMM":
        r"""The law of $x + \varepsilon$ with independent noise $\varepsilon \sim \mathcal{N}(0, C)$.

        ``cov`` is the covariance $C$: a number $s^2$ (meaning $s^2 I$) or a $d \times d$ matrix. Every component
        covariance grows by $C$."""
        c = np.asarray(cov, float)
        c = c * np.eye(self.d) if c.ndim == 0 else c
        return GMM(self.w, self.mu, self.S + c[None])

    def marginal(self, axis: int = 0) -> "GMM":
        """The one-dimensional marginal along coordinate ``axis``."""
        return GMM(self.w, self.mu[:, [axis]], self.S[:, axis, axis])
