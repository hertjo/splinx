"""Flow matching: the straight conditional path, the exact marginal velocity for Gaussian-mixture targets, minibatch
OT couplings, rectified flow (reflow, with a kernel estimate of the velocity: approximate) and straightness.

    fm = sp.FlowMatching(g)                      # g: a GMM target, source N(0, I)
    fm.velocity(x, t)  fm.marginal(t)  fm.flow(x0, steps)    # exact closed forms; paths (T, N, d)
    x0, x1 = sp.ot_pairs(x0, x1)                 # minibatch OT coupling (exact assignment): nearly straight paths
    rf = sp.RectifiedFlow(x0, x1, bandwidth=0.1)    # one reflow round per rf.reflow(); rf.paths
    view = sp.FlowPaths(P, paths, show=60)       # faint whole paths + particles at view.t (0 → 1)
    sp.straightness(paths)  sp.path_energy(paths)

Time convention (flow matching's own): t = 0 the source (noise), t = 1 the target (data). The conditional path is
x_t = (1 − t) x₀ + t x₁ with velocity x₁ − x₀; the marginal velocity u_t(x) = E[x₁ − x₀ | x_t = x] carries the
source to the target (Lipman et al., 2023; Liu et al., 2023). Its paths are straight lines only if the coupling has
no crossings, which is what OT couplings and reflow aim at; the path energy ∫ E|ẋ|² dt is at least W₂² of the two
ends, with equality for straight paths of an optimal coupling.
"""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from .measures import GMM

__all__ = ["FlowMatching", "cond_path", "ot_pairs", "RectifiedFlow", "kernel_velocity", "straightness",
           "path_energy", "flow_paths_ode", "FlowPaths"]


def cond_path(x0, x1, t):
    """(1 − t) x₀ + t x₁ (the conditional path) and its velocity x₁ − x₀."""
    x0, x1 = np.asarray(x0, float), np.asarray(x1, float)
    return (1 - t) * x0 + t * x1, x1 - x0


def flow_paths_ode(v, x0, steps: int = 100) -> np.ndarray:
    """Integrate dx/dt = v(x, t) from t = 0 to 1 (Heun, ``steps`` steps): (steps + 1, n, d)."""
    from .sde import integrate
    return integrate(x0, v, 0.0, np.linspace(0.0, 1.0, int(steps) + 1), method="heun")


class FlowMatching:
    """Flow matching from N(0, I) (t = 0) to the GMM ``target`` (t = 1) with the independent coupling and the
    straight conditional path, in closed form: x_t is the GMM with means t μ_k and covariances t² Σ_k + (1 − t)² I,
    and the marginal velocity is Σ_k r_k(x) (E[x₁ | x_t = x, k] − E[x₀ | x_t = x, k]) with
    E[x₁ | ·] = μ_k + t Σ_k C_k⁻¹ (x − t μ_k), E[x₀ | ·] = (1 − t) C_k⁻¹ (x − t μ_k), C_k = t² Σ_k + (1 − t)² I."""

    def __init__(self, target: GMM):
        self.target = target
        self.d = target.d

    def marginal(self, t: float) -> GMM:
        g = self.target
        I = np.eye(self.d)
        return GMM(g.w, t * g.mu, t * t * g.S + (1 - t) ** 2 * I[None])

    def velocity(self, x, t: float) -> np.ndarray:
        """u_t(x), (…, d)."""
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
        """Paths of the marginal velocity from ``x0`` (n, d): (steps + 1, n, d)."""
        return flow_paths_ode(self.velocity, x0, steps)


def ot_pairs(x0, x1):
    """Re-pair two equal-size batches by the exact optimal assignment (squared distances): (x0, x1 permuted)."""
    from ._lp import assignment
    x0, x1 = np.asarray(x0, float), np.asarray(x1, float)
    C = ((x0[:, None] - x1[None]) ** 2).sum(-1)
    col, _, _ = assignment(C)
    return x0, x1[col]


def kernel_velocity(x0, x1, bandwidth: float = 0.1):
    """v(x, t) = Σ_i K(x − x_t^i) (x₁^i − x₀^i) / Σ_i K(x − x_t^i): a Nadaraya–Watson estimate of the marginal
    velocity of the coupling (x₀^i, x₁^i) (Gaussian kernel of std ``bandwidth``). An approximation — it stands in
    for the network a rectified flow would train."""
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
    """Rectified flow with a kernel velocity (approximate): start from pairs (x₀, x₁) (e.g. independent), fit the
    velocity of the current coupling (:func:`kernel_velocity`), integrate it from x₀, and take (x₀, end) as the new
    coupling — each :meth:`reflow` makes the paths straighter. ``paths``: the latest ODE paths (T, n, d);
    ``history``: one per round."""

    def __init__(self, x0, x1, bandwidth: float = 0.1, steps: int = 80):
        self.x0, self.x1 = np.asarray(x0, float), np.asarray(x1, float)
        self.bandwidth, self.steps = bandwidth, steps
        self.history = []
        self.paths = flow_paths_ode(kernel_velocity(self.x0, self.x1, bandwidth), self.x0, steps)
        self.history.append(self.paths)

    def reflow(self) -> np.ndarray:
        """One round: new pairs (x₀, current endpoints), refit, re-integrate. Returns the new paths."""
        end = self.paths[-1]
        self.paths = flow_paths_ode(kernel_velocity(self.x0, end, self.bandwidth), self.x0, self.steps)
        self.history.append(self.paths)
        return self.paths


def straightness(paths) -> float:
    """S = ∫₀¹ E|(x₁ − x₀) − ẋ_t|² dt for paths (T, n, d) on an even grid: 0 exactly for straight constant-speed
    paths (Liu et al., 2023)."""
    A = np.asarray(paths, float)
    T = len(A) - 1
    vel = np.diff(A, axis=0) * T
    chord = A[-1] - A[0]
    return float(((vel - chord[None]) ** 2).sum(-1).mean())


def path_energy(paths) -> float:
    """∫₀¹ E|ẋ_t|² dt for paths (T, n, d) on an even grid (≥ the transport cost E|x₁ − x₀|² of their ends)."""
    A = np.asarray(paths, float)
    T = len(A) - 1
    vel = np.diff(A, axis=0) * T
    return float((vel ** 2).sum(-1).mean())


class FlowPaths:
    """Paths (T, n, 2) from t = 0 to 1 on the plot ``P``: the first ``show`` drawn whole and faint (one path), every
    particle at the time ``t`` (a Value; ``view.run()``), coloured from ``colors[0]`` (source, default sky) to
    ``colors[1]`` (target, violet) as t goes."""

    def __init__(self, P, paths, show: int = 60, r: float = 1.2, colors=None, line_opacity: float = 35):
        from ...anim.timeline import Value
        self.P, self.paths = P, np.asarray(paths, float)
        self.show, self.r, self.colors, self.line_opacity = show, r, colors, line_opacity
        self.t = Value(0.0)
        self.__name__ = "FlowPaths"

    def run(self, to: float = 1.0, ease=None):
        return self.t.to(float(to), ease)

    def positions(self, t=None) -> np.ndarray:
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
