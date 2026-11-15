r"""Diffusion on categories seen on the simplex, with the Wright–Fisher diffusion, the Dirichlet path and corrupting
Markov chains.

Generative models for discrete data move probability vectors over categories, which are points of a simplex. This
module provides three such processes: the Wright–Fisher diffusion, whose stationary law is Dirichlet; the Dirichlet
probability path of Dirichlet flow matching; and continuous-time Markov chains that corrupt a category, uniformly or
by absorbing it into a mask state. They are drawn on the triangles of :mod:`simplex` and integrated with :mod:`sde`.

    wf = sp.WrightFisher([2, 2, 2], x0, ts)     # paths on the simplex; wf.at(t) -> (n, K); stationary law Dirichlet
    dp = sp.DirichletPath(3)                    # uniform at t = 0, concentrating on the vertex as t grows
    dp.pdf(x, t)  dp.conditional(i, t)
    q = sp.CategoricalCTMC(3, "absorbing", rate=1)  # K categories and a mask state; q.marginal(p0, t), q.sample(...)

Time conventions (each class keeps its own): Wright–Fisher runs forward in $t$ from its start; the Dirichlet path
goes from noise ($t = 0$, uniform) to data ($t$ large), as in Dirichlet flow matching (Stark et al., 2024); the
chains corrupt data forward in $t$ ($t = 0$ the data, $t \to \infty$ uniform or all masked)."""
from __future__ import annotations

import math

import numpy as np

from ._rng import substream
from .sde import integrate
from .simplex import Dirichlet

__all__ = ["WrightFisher", "DirichletPath", "CategoricalCTMC"]


def _to_simplex(X):
    X = np.abs(X)  # reflect off a face, then back onto the plane Σ x = 1
    return X / X.sum(-1, keepdims=True)


class WrightFisher:
    r"""The $K$-type Wright–Fisher diffusion with mutation, whose stationary law is $\operatorname{Dir}(\alpha)$.

    The diffusion is

    $$ dX = \tfrac12 \big( \alpha - \lvert \alpha \rvert X \big)\, dt + B(X)\, dW,
    \qquad B B^\top = \operatorname{diag}(X) - X X^\top, $$

    with $\lvert \alpha \rvert = \sum_k \alpha_k$ and $B = \operatorname{diag}(\sqrt{X}) - X \sqrt{X}^\top$. Paths
    start from ``x0`` (n, K) on the grid ``ts`` (Euler–Maruyama, seeded; a step that leaves the simplex is reflected
    back). ``at(t)`` gives the states at time $t$."""

    def __init__(self, alpha, x0, ts, seed: int = 0):
        self.alpha = np.asarray(alpha, float).ravel()
        x0 = np.atleast_2d(np.asarray(x0, float))
        if x0.shape[1] != len(self.alpha):
            raise ValueError("WrightFisher: x0 has one column per type")
        self.ts = np.asarray(ts, float)
        a0 = self.alpha.sum()

        def drift(X, t):
            return 0.5 * (self.alpha[None] - a0 * X)

        def noise(X, t, dW):
            r = np.sqrt(np.clip(X, 0, None))
            return r * dW - X * (r * dW).sum(1, keepdims=True)

        self.paths = integrate(_to_simplex(x0), drift, noise, self.ts, seed, "em", _to_simplex, key="wright-fisher")
        self.stationary = Dirichlet(self.alpha)

    def at(self, t: float) -> np.ndarray:
        """The states at time ``t``, linear between grid points, shape (n, K)."""
        i = int(np.clip(np.searchsorted(self.ts, t) - 1, 0, len(self.ts) - 2))
        u = float(np.clip((t - self.ts[i]) / (self.ts[i + 1] - self.ts[i]), 0, 1))
        return (1 - u) * self.paths[i] + u * self.paths[i + 1]


class DirichletPath:
    r"""The Dirichlet probability path of Dirichlet flow matching on the simplex $\Delta^{K-1}$.

    Conditionally on the category $i$, $x_t \sim \operatorname{Dir}(\mathbf{1} + t e_i)$ (all ones but $1 + t$ at
    $i$), and the marginal is $\sum_i \pi_i \operatorname{Dir}(\mathbf{1} + t e_i)$. At $t = 0$ it is uniform, and
    it concentrates on the vertices as $t$ grows."""

    def __init__(self, K: int = 3, weights=None):
        self.K = int(K)
        self.pi = np.full(self.K, 1 / self.K) if weights is None else np.asarray(weights, float) / np.sum(weights)

    def conditional(self, i: int, t: float) -> Dirichlet:
        r"""The conditional law $\operatorname{Dir}(\mathbf{1} + t e_i)$ given category ``i``, as a
        :class:`Dirichlet`."""
        a = np.ones(self.K)
        a[i] += float(t)
        return Dirichlet(a)

    def pdf(self, x, t: float) -> np.ndarray:
        """The marginal density at points ``x`` (..., K)."""
        return sum(w * self.conditional(i, t).pdf(x) for i, w in enumerate(self.pi))

    def sample(self, n: int, t: float, seed=0):
        """Draw ``n`` samples at time ``t``, as points (n, K) and their categories (n,)."""
        g = substream(seed, "dirichlet-path")
        c = g.choice(self.K, size=int(n), p=self.pi)
        a = np.ones((int(n), self.K))
        a[np.arange(int(n)), c] += float(t)
        x = g.gamma(a)
        return x / x.sum(1, keepdims=True), c


class CategoricalCTMC:
    r"""A continuous-time Markov chain that corrupts one of ``K`` categories at rate ``rate``.

    With rate $\beta$ there are two kinds:

    - ``"uniform"``: jumps to a uniformly random category, with generator
      $Q = \beta \big( \mathbf{1}\mathbf{1}^\top / K - I \big)$;
    - ``"absorbing"``: jumps once into an extra mask state (index $K$), with
      $Q = \beta \big( \mathbf{1} e_{\mathrm{mask}}^\top - I \big)$ on the $K + 1$ states.

    Distributions over the states are points of a simplex ($\Delta^{K-1}$, or $\Delta^K$ with the mask as its last
    vertex). Time runs forward from the data."""

    def __init__(self, K: int = 3, kind: str = "uniform", rate: float = 1.0):
        if kind not in ("uniform", "absorbing"):
            raise ValueError("CategoricalCTMC: kind 'uniform' or 'absorbing'")
        self.K, self.kind, self.rate = int(K), kind, float(rate)
        self.S = self.K + (kind == "absorbing")

    def generator(self) -> np.ndarray:
        r"""The generator $Q$ ($S \times S$), with rows summing to 0 and $Q_{ij}$ the rate of jumps $i \to j$."""
        S, b = self.S, self.rate
        if self.kind == "uniform":
            return b * (np.ones((S, S)) / S - np.eye(S))
        Q = -b * np.eye(S)
        Q[:, -1] += b
        Q[-1, -1] = 0.0
        return Q

    def transition(self, t: float) -> np.ndarray:
        r"""The transition matrix $e^{tQ}$ in closed form.

        $$ e^{tQ} = e^{-\beta t} I + \big(1 - e^{-\beta t}\big) R, $$

        where every row of $R$ is the uniform law, or all of $R$'s mass goes to the mask."""
        e = math.exp(-self.rate * t)
        S = self.S
        if self.kind == "uniform":
            return e * np.eye(S) + (1 - e) * np.ones((S, S)) / S
        M = e * np.eye(S)
        M[:, -1] += 1 - e
        M[-1, -1] = 1.0
        return M

    def marginal(self, p0, t: float) -> np.ndarray:
        """The law at time ``t`` from the law ``p0`` (..., K), padded with mask mass 0.

        It is $p_0 e^{tQ}$, a straight path from $p_0$ towards the uniform law or the mask vertex."""
        p0 = np.asarray(p0, float)
        if p0.shape[-1] == self.K and self.S > self.K:
            p0 = np.concatenate([p0, np.zeros(p0.shape[:-1] + (1,))], -1)
        return p0 @ self.transition(t)

    def sample(self, states0, ts, seed=0) -> np.ndarray:
        """Exact jump paths, the state of each chain at every time in ``ts``, shape (len(ts), n).

        Chains start from ``states0`` ((n,) integers); holding times are exponential."""
        g = substream(seed, "ctmc")
        s = np.array(states0, int)
        ts = np.asarray(ts, float)
        out = np.empty((len(ts), len(s)), int)
        t_next = g.exponential(1 / self.rate, len(s))
        clock = np.zeros(len(s))
        for k, t in enumerate(ts):
            while True:
                due = (clock + t_next <= t) & ~((self.kind == "absorbing") & (s == self.K))
                if not due.any():
                    break
                idx = np.flatnonzero(due)
                clock[idx] += t_next[idx]
                if self.kind == "uniform":
                    s[idx] = g.integers(0, self.S, len(idx))
                else:
                    s[idx] = self.K
                t_next[idx] = g.exponential(1 / self.rate, len(idx))
            out[k] = s
        return out
