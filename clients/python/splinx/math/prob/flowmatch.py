r"""Flow matching with straight conditional paths, exact velocities for Gaussian-mixture targets, OT couplings and
rectified flow.

Flow matching learns a velocity field whose flow carries a source distribution (noise) to a target (data) along
prescribed conditional paths. This module gives the straight conditional path, the exact marginal velocity when the
target is a Gaussian mixture, minibatch optimal transport couplings (from :mod:`ot`), rectified flow (reflow, with a
kernel estimate of the velocity, hence approximate) and measures of straightness, together with a view that draws
the paths.

    fm = sp.FlowMatching(g)                      # g: a GMM target, source standard normal
    fm.velocity(x, t)  fm.marginal(t)  fm.flow(x0, steps)    # exact closed forms; paths (T, N, d)
    x0, x1 = sp.ot_pairs(x0, x1)                 # minibatch OT coupling (exact assignment): nearly straight paths
    rf = sp.RectifiedFlow(x0, x1, bandwidth=0.1)    # one reflow round per rf.reflow(); rf.paths
    view = sp.FlowPaths(P, paths, show=60)       # faint whole paths and particles at view.t (0 to 1)
    sp.straightness(paths)  sp.path_energy(paths)

Time convention (flow matching's own): $t = 0$ is the source (noise) and $t = 1$ the target (data). The conditional
path is $x_t = (1 - t)\, x_0 + t\, x_1$ with velocity $x_1 - x_0$; the marginal velocity

$$ u_t(x) = \mathbb{E}\big[ x_1 - x_0 \mid x_t = x \big] $$

carries the source to the target (Lipman et al., 2023; Liu et al., 2023). Its paths are straight lines only if the
coupling has no crossings, which is what OT couplings and reflow aim at. The path energy
$\int_0^1 \mathbb{E} \lvert \dot x_t \rvert^2 \, dt$ is at least $W_2^2$ of the two ends, with equality for straight
paths of an optimal coupling."""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from .measures import GMM

__all__ = ["FlowMatching", "cond_path", "ot_pairs", "RectifiedFlow", "kernel_velocity", "straightness",
           "path_energy", "flow_paths_ode", "FlowPaths"]


def cond_path(x0, x1, t):
    r"""The straight conditional path $(1 - t)\, x_0 + t\, x_1$ at time ``t`` and its velocity $x_1 - x_0$."""
    x0, x1 = np.asarray(x0, float), np.asarray(x1, float)
    return (1 - t) * x0 + t * x1, x1 - x0


def flow_paths_ode(v, x0, steps: int = 100) -> np.ndarray:
    """Integrate $dx/dt = v(x, t)$ from $t = 0$ to $t = 1$ with Heun's method, returning shape (steps + 1, n, d)."""
    from .sde import integrate
    return integrate(x0, v, 0.0, np.linspace(0.0, 1.0, int(steps) + 1), method="heun")


class FlowMatching:
    r"""Flow matching from a standard normal source to a Gaussian-mixture target, in closed form.

    The source $\mathcal{N}(0, I)$ sits at $t = 0$ and the GMM ``target`` at $t = 1$, with the independent coupling
    and the straight conditional path. Then $x_t$ is the GMM with means $t \mu_k$ and covariances
    $C_k = t^2 \Sigma_k + (1 - t)^2 I$, and the marginal velocity is

    $$ u_t(x) = \sum_k r_k(x) \Big( \mathbb{E}[x_1 \mid x_t = x, k] - \mathbb{E}[x_0 \mid x_t = x, k] \Big), $$

    with $r_k$ the responsibilities of $x_t$ and

    $$ \mathbb{E}[x_1 \mid x_t = x, k] = \mu_k + t \Sigma_k C_k^{-1} (x - t \mu_k),
    \qquad \mathbb{E}[x_0 \mid x_t = x, k] = (1 - t)\, C_k^{-1} (x - t \mu_k). $$"""

    def __init__(self, target: GMM):
        self.target = target
        self.d = target.d

    def marginal(self, t: float) -> GMM:
        r"""The law of $x_t$, a GMM with means $t \mu_k$ and covariances $t^2 \Sigma_k + (1 - t)^2 I$."""
        g = self.target
        I = np.eye(self.d)
        return GMM(g.w, t * g.mu, t * t * g.S + (1 - t) ** 2 * I[None])

    def velocity(self, x, t: float) -> np.ndarray:
        """The exact marginal velocity $u_t(x)$, shape (..., d)."""
        g = self.target
        X = np.atleast_2d(np.asarray(x, float))
        t = float(np.clip(t, 0.0, 1.0 - 1e-6))
        C = t * t * g.S + (1 - t) ** 2 * np.eye(self.d)[None]
        Ci = np.linalg.inv(C)
        r = self.marginal(t).responsibilities(X)  # (N, K)
        d = X[:, None, :] - t * g.mu[None]  # (N, K, d)
        Cd = np.einsum("kij,nkj->nki", Ci, d)
        e1 = g.mu[None] + t * np.einsum("kij,nkj->nki", g.S, Cd)
        e0 = (1 - t) * Cd
        u = (r[..., None] * (e1 - e0)).sum(1)
        return u if np.ndim(x) > 1 else u[0]

    def flow(self, x0, steps: int = 100) -> np.ndarray:
        """Paths of the marginal velocity from ``x0`` (n, d), shape (steps + 1, n, d)."""
        return flow_paths_ode(self.velocity, x0, steps)


def ot_pairs(x0, x1):
    """Re-pair two equal-size batches by the exact optimal assignment for squared distances, returning ``(x0, x1)``
    permuted."""
    from ._lp import assignment
    x0, x1 = np.asarray(x0, float), np.asarray(x1, float)
    C = ((x0[:, None] - x1[None]) ** 2).sum(-1)
    col, _, _ = assignment(C)
    return x0, x1[col]


def kernel_velocity(x0, x1, bandwidth: float = 0.1):
    r"""A Nadaraya–Watson estimate of the marginal velocity of a coupling, returned as a function $v(x, t)$.

    For the pairs $(x_0^i, x_1^i)$ with $x_t^i = (1 - t)\, x_0^i + t\, x_1^i$,

    $$ v(x, t) = \frac{\sum_i K(x - x_t^i)\, (x_1^i - x_0^i)}{\sum_i K(x - x_t^i)}, $$

    with a Gaussian kernel $K$ of standard deviation ``bandwidth``. It is an approximation that stands in for the
    network a rectified flow would train."""
    x0, x1 = np.asarray(x0, float), np.asarray(x1, float)
    dv = x1 - x0

    def v(x, t):
        xt = (1 - t) * x0 + t * x1
        d2 = (x ** 2).sum(1)[:, None] - 2 * x @ xt.T + (xt ** 2).sum(1)[None]
        lw = -0.5 * d2 / bandwidth ** 2
        lw -= lw.max(1, keepdims=True)
        w = np.exp(lw)
        return (w @ dv) / w.sum(1, keepdims=True)
    return v


class RectifiedFlow:
    """Rectified flow with a kernel velocity estimate, making the paths straighter with each reflow round.

    Starting from pairs $(x_0, x_1)$ (independent, say), each round fits the velocity of the current coupling
    (:func:`kernel_velocity`), integrates it from $x_0$, and takes $x_0$ with the end point as the new coupling.
    Each :meth:`reflow` makes the paths straighter; the result is approximate because the velocity is a kernel
    estimate. ``paths`` holds the latest ODE paths (T, n, d) and ``history`` one set per round."""

    def __init__(self, x0, x1, bandwidth: float = 0.1, steps: int = 80):
        self.x0, self.x1 = np.asarray(x0, float), np.asarray(x1, float)
        self.bandwidth, self.steps = bandwidth, steps
        self.history = []
        self.paths = flow_paths_ode(kernel_velocity(self.x0, self.x1, bandwidth), self.x0, steps)
        self.history.append(self.paths)

    def reflow(self) -> np.ndarray:
        """Run one reflow round, pairing $x_0$ with the current end points, refitting the velocity and
        re-integrating; returns the new paths."""
        end = self.paths[-1]
        self.paths = flow_paths_ode(kernel_velocity(self.x0, end, self.bandwidth), self.x0, self.steps)
        self.history.append(self.paths)
        return self.paths


def straightness(paths) -> float:
    r"""The straightness defect of paths (T, n, d) on an even grid, zero exactly for straight constant-speed paths.

    $$ S = \int_0^1 \mathbb{E} \big\lvert (x_1 - x_0) - \dot x_t \big\rvert^2 \, dt $$

    (Liu et al., 2023)."""
    A = np.asarray(paths, float)
    T = len(A) - 1
    vel = np.diff(A, axis=0) * T
    chord = A[-1] - A[0]
    return float(((vel - chord[None]) ** 2).sum(-1).mean())


def path_energy(paths) -> float:
    r"""The kinetic energy $\int_0^1 \mathbb{E} \lvert \dot x_t \rvert^2 \, dt$ of paths (T, n, d) on an even grid.

    It is at least the transport cost $\mathbb{E} \lvert x_1 - x_0 \rvert^2$ of their ends."""
    A = np.asarray(paths, float)
    T = len(A) - 1
    vel = np.diff(A, axis=0) * T
    return float((vel ** 2).sum(-1).mean())


class FlowPaths:
    """Paths from $t = 0$ to $t = 1$ drawn on a plot, faint whole paths with particles moving along them.

    ``paths`` (T, n, 2) are drawn on the plot ``P``: the first ``show`` whole and faint (one path), and every
    particle at the time ``t`` (a Value; ``view.run()``), coloured from ``colors[0]`` (source, default sky) to
    ``colors[1]`` (target, default violet) as $t$ advances."""

    def __init__(self, P, paths, show: int = 60, r: float = 1.2, colors=None, line_opacity: float = 35):
        from ...anim.timeline import Value
        self.P, self.paths = P, np.asarray(paths, float)
        self.show, self.r, self.colors, self.line_opacity = show, r, colors, line_opacity
        self.t = Value(0.0)
        self.__name__ = "FlowPaths"

    def run(self, to: float = 1.0, ease=None):
        """Animate the time to ``to``."""
        return self.t.to(float(to), ease)

    def positions(self, t=None) -> np.ndarray:
        """The particles at time ``t`` (default now), linear between grid points."""
        t = float(self.t() if t is None else t)
        k = t * (len(self.paths) - 1)
        i = min(int(k), len(self.paths) - 2)
        u = k - i
        return (1 - u) * self.paths[i] + u * self.paths[i + 1]

    def __call__(self):
        from ...anim.morphs import lerp_color
        from ...plot.fields import _emit
        from ..theme import T
        from .bands import particles
        th = T()
        P = self.P
        L = self.paths[:, :self.show]
        if self.line_opacity > 0 and L.shape[1]:
            from ..sampling import clip_polyline
            Q = np.stack([P.X(L[..., 0]), P.Y(L[..., 1])], -1)
            box = (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)
            inside = ((Q[..., 0] >= box[0]) & (Q[..., 0] <= box[2]) & (Q[..., 1] >= box[1])
                      & (Q[..., 1] <= box[3])).all(0)
            if inside.any():  # whole paths in one go; the few leaving the window are clipped one by one
                _emit(np.swapaxes(Q[:, inside], 0, 1), False, {"stroke": th.soft, "width": 0.6, "fill": None,
                                                               "opacity": self.line_opacity, "cap": "round"})
            runs = [r for k in np.flatnonzero(~inside) for r in clip_polyline(Q[:, k], box)]
            if runs:
                _draw.multi(runs, stroke=th.soft, width=0.6, fill=None, opacity=self.line_opacity, cap="round")
        t = float(self.t())
        c0, c1 = self.colors or (th.sky, th.violet)
        particles(P, self.positions(t), r=self.r, color=lerp_color(c0, c1, float(np.clip(t, 0, 1))))
