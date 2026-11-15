"""Simulations for explainers, from particles and cloth to a gas, gravitating bodies, a pendulum, a flock and a liquid.

The module covers particles, cloth, a gas of colliding molecules, gravitating bodies, a double pendulum, a flock,
and a 2D liquid. Each one is run once (``run(seconds, fps)``) and keeps its history, so a frame at any
moment is drawn from what was computed (scrubbing the timeline never re-simulates) and ``@sx.cached`` can keep it
between runs of the script.

    gas = sx.Gas(n=300, box=(60, 80, 420, 380), radius=4, speed=120).run(10)
    sx.add(lambda: gas.draw(sx.now()))                       # discs coloured by speed
    gas.speeds(t) ; sx.Gas.maxwell(v, kT_over_m)             # a speed histogram and the density it settles to

    sky = sx.Particles(emit=(480, 500), rate=300, velocity=((0, -260), 60), gravity=(0, 180), life=2.5).run(8)
    cloth = sx.Cloth(24, 18, size=(300, 220), origin=(330, 80), pinned="top").run(6, wind=(40, 0, 25))
    sun = sx.NBody([[480, 270], [480, 120]], [[0, 0], [90, 0]], masses=[2000, 1]).run(20)
    pend = sx.DoublePendulum(theta=(2.2, 2.4), lengths=(110, 110)).run(20)
    flock = sx.Boids(120, box=(0, 0, 960, 540)).run(15)
    water = sx.Liquid2D(rects=[(100, 100, 200, 160)], box=(80, 40, 800, 480), spacing=6).run(6)

Units are points and seconds, y down (as the page). ``draw(t)`` takes seconds from the start of the simulation and
interpolates between the stored frames.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw

__all__ = ["Particles", "Cloth", "Gas", "NBody", "DoublePendulum", "Boids", "Liquid2D"]


class _History:
    """A simulation run once at a fixed frame rate: ``frames`` of state arrays, read back at any time."""

    fps = 60.0
    frames: list

    def _frame(self, t: float, key: str = "pos"):
        """The state ``key`` at time ``t`` (seconds), linearly between stored frames."""
        if not getattr(self, "frames", None):
            raise RuntimeError(f"{type(self).__name__}: call .run(seconds) first")
        f = float(np.clip(t, 0.0, (len(self.frames) - 1) / self.fps)) * self.fps
        i = min(int(f), len(self.frames) - 2) if len(self.frames) > 1 else 0
        a = f - i
        A = self.frames[i][key]
        if len(self.frames) == 1 or a == 0 or key in ("alive",):
            return A
        B = self.frames[i + 1][key]
        if np.shape(A) != np.shape(B):
            return A
        return (1 - a) * A + a * B

    @property
    def duration(self) -> float:
        return (len(self.frames) - 1) / self.fps


# ---------------------------------------------------------------- particles
class Particles(_History):
    """A particle system whose emitter sheds particles that fall, drift, bounce and fade over their lives.

    The emitter at ``emit`` (a point, or a function of time returning a point) sheds ``rate`` particles a second
    with ``velocity``: a mean ``(vx, vy)`` and a spread in pt/s, or a function of time and a count ``n`` returning
    ``(n, 2)`` velocities. The particles are pulled by ``gravity``, slowed by ``drag`` (per second) and pushed by
    ``field``, a function of positions ``(n, 2)``, velocities and time returning accelerations; each lives
    ``life`` seconds. With ``floor`` (a y coordinate) they bounce off it, keeping ``bounce`` of their speed. At
    most ``limit`` are alive at once."""

    def __init__(self, emit=(0.0, 0.0), rate: float = 200.0, velocity=((0.0, -200.0), 50.0), gravity=(0.0, 300.0),
                 drag: float = 0.0, life: float = 2.0, field=None, floor: float | None = None, bounce: float = 0.4,
                 limit: int = 20000, seed: int = 0):
        self.emit, self.rate, self.velocity, self.gravity = emit, float(rate), velocity, np.asarray(gravity, float)
        self.drag, self.life, self.field, self.floor, self.bounce = float(drag), float(life), field, floor, float(bounce)
        self.limit, self.rng = int(limit), np.random.default_rng(seed)

    def run(self, seconds: float, fps: float = 60.0, substeps: int = 2):
        self.fps = float(fps)
        dt = 1.0 / (fps * substeps)
        pos = np.zeros((0, 2))
        vel = np.zeros((0, 2))
        age = np.zeros(0)
        ident = np.zeros(0, int)
        nid, owed, t = 0, 0.0, 0.0
        self.frames = []
        for k in range(int(round(seconds * fps)) + 1):
            if k:
                for _ in range(substeps):
                    owed += self.rate * dt
                    n = min(int(owed), max(self.limit - len(pos), 0))
                    owed -= int(owed)
                    if n:
                        src = np.asarray(self.emit(t) if callable(self.emit) else self.emit, float)
                        if callable(self.velocity):
                            v = np.asarray(self.velocity(t, n), float).reshape(n, 2)
                        else:
                            mean, spread = self.velocity
                            v = np.asarray(mean, float) + self.rng.normal(0, float(spread), (n, 2))
                        pos = np.r_[pos, np.broadcast_to(src, (n, 2)) + v * self.rng.random((n, 1)) * dt]
                        vel, age = np.r_[vel, v], np.r_[age, np.zeros(n)]
                        ident = np.r_[ident, np.arange(nid, nid + n)]
                        nid += n
                    acc = np.broadcast_to(self.gravity, pos.shape).copy()
                    if self.field is not None and len(pos):
                        acc += np.asarray(self.field(pos, vel, t), float)
                    vel = (vel + acc * dt) * (1.0 - self.drag * dt)
                    pos = pos + vel * dt
                    if self.floor is not None:
                        hit = pos[:, 1] > self.floor
                        pos[hit, 1] = 2 * self.floor - pos[hit, 1]
                        vel[hit, 1] *= -self.bounce
                    age = age + dt
                    keep = age < self.life
                    pos, vel, age, ident = pos[keep], vel[keep], age[keep], ident[keep]
                    t += dt
            self.frames.append({"pos": pos.copy(), "vel": vel.copy(), "age": age.copy(), "id": ident.copy()})
        return self

    def draw(self, t: float, r: float = 2.0, colors=("#E9E6FF", "#1EAAF3", "#6B67EE"), glow: bool = True,
             trail: float = 0.0):
        """Draws the particles at time ``t`` as dots fading over their life through ``colors``.

        ``trail`` adds that many seconds of streak behind each."""
        f = self.frames[int(round(np.clip(t, 0, self.duration) * self.fps))]
        pos, age = f["pos"], f["age"]
        if not len(pos):
            return
        u = np.clip(age / self.life, 0, 1)
        stops = [np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)], float) for c in colors]
        seg = np.minimum((u * (len(stops) - 1)).astype(int), len(stops) - 2)
        w = (u * (len(stops) - 1) - seg)[:, None]
        rgb = np.array(stops)[seg] * (1 - w) + np.array(stops)[seg + 1] * w
        # a handful of colour groups, each one path of dots (fast to send)
        bins = np.minimum((u * 6).astype(int), 5)
        for b in range(6):
            sel = bins == b
            if not sel.any():
                continue
            col = "#%02x%02x%02x" % tuple(int(v) for v in rgb[sel].mean(0))
            op = 100 * (1 - b / 7)
            if trail > 0:
                tail = pos[sel] - f["vel"][sel] * trail
                _draw.multi([np.array([a, c]) for a, c in zip(tail, pos[sel])], stroke=col, width=r * 0.8, fill=None,
                            opacity=op)
            _draw.dots(pos[sel], r * (1 - 0.5 * b / 6), col)


# ---------------------------------------------------------------- cloth
class Cloth(_History):
    """A sheet of cloth made of particles joined by springs, blowing in the wind and hanging from pinned points.

    The sheet has $n_x \\times n_y$ particles (``nx`` by ``ny``) joined by structural, shear and bending springs,
    is ``size`` ``(w, h)`` points with its top-left at ``origin`` ``(x, y, z)`` (z towards the viewer), and is
    integrated by Verlet with ``iterations`` constraint passes a step. ``pinned`` is ``"top"``, ``"corners"``,
    ``"left"`` or a list of ``(i, j)`` grid points held still."""

    def __init__(self, nx: int = 20, ny: int = 15, size=(300.0, 220.0), origin=(0.0, 0.0, 0.0), pinned="top",
                 gravity: float = 400.0, damping: float = 0.01, iterations: int = 12):
        self.nx, self.ny = int(nx), int(ny)
        x = np.linspace(0, size[0], self.nx)
        y = np.linspace(0, size[1], self.ny)
        X, Y = np.meshgrid(x, y)
        o = np.asarray(origin + (0.0,) * (3 - len(origin)), float)
        self.rest = np.stack([X + o[0], np.full_like(X, o[1]), Y * 0 + o[2]], -1).reshape(-1, 3)
        self.rest[:, 1] = (Y + o[1]).ravel()   # the sheet starts flat in the page plane (x right, y down)
        self.gravity, self.damping, self.iterations = float(gravity), float(damping), int(iterations)
        idx = np.arange(self.nx * self.ny).reshape(self.ny, self.nx)
        pairs = [(idx[:, :-1], idx[:, 1:]), (idx[:-1, :], idx[1:, :]), (idx[:-1, :-1], idx[1:, 1:]),
                 (idx[:-1, 1:], idx[1:, :-1]), (idx[:, :-2], idx[:, 2:]), (idx[:-2, :], idx[2:, :])]
        self.springs = np.concatenate([np.c_[a.ravel(), b.ravel()] for a, b in pairs])
        self.length = np.linalg.norm(self.rest[self.springs[:, 0]] - self.rest[self.springs[:, 1]], axis=1)
        if pinned == "top":
            pins = idx[0]
        elif pinned == "corners":
            pins = np.array([idx[0, 0], idx[0, -1]])
        elif pinned == "left":
            pins = idx[:, 0]
        else:
            pins = np.array([idx[j, i] for i, j in pinned])
        self.pins = np.asarray(pins).ravel()

    def run(self, seconds: float, fps: float = 60.0, substeps: int = 4, wind=(0.0, 0.0, 0.0), gust: float = 0.5):
        """Runs the simulation, with a wind that varies over time.

        ``wind`` is an acceleration ``(x, y, z)`` in $\\mathrm{pt/s^2}$; it blows with ``gust`` (from 0 to 1) of
        variation over time."""
        self.fps = float(fps)
        dt = 1.0 / (fps * substeps)
        P = self.rest.copy()
        prev = P.copy()
        pinpos = self.rest[self.pins].copy()
        a, b = self.springs[:, 0], self.springs[:, 1]
        degree = np.bincount(np.r_[a, b], minlength=len(P)).astype(float)[:, None]
        wind = np.asarray(wind, float)
        self.frames = [{"pos": P.copy()}]
        t = 0.0
        for _ in range(int(round(seconds * fps))):
            for _ in range(substeps):
                w = wind * (1 + gust * np.sin(2.3 * t) * np.sin(0.7 * t + 1.0))
                acc = np.array([0.0, self.gravity, 0.0]) + w * (0.6 + 0.4 * np.sin(P[:, :1] * 0.02 + 3 * t))
                nxt = P + (P - prev) * (1 - self.damping) + acc * dt * dt
                prev, P = P, nxt
                for _ in range(self.iterations):   # each spring pulls both ends half way; a point averages its springs
                    d = P[b] - P[a]
                    L = np.linalg.norm(d, axis=1)
                    corr = d * ((L - self.length) / np.maximum(L, 1e-9) * 0.5)[:, None]
                    acc_c = np.zeros_like(P)
                    np.add.at(acc_c, a, corr)
                    np.add.at(acc_c, b, -corr)
                    P += 1.6 * acc_c / degree
                    P[self.pins] = pinpos
                t += dt
            self.frames.append({"pos": P.copy()})
        return self

    def grid(self, t: float):
        """The sheet at time ``t`` as ``(X, Y, Z)`` grids of shape ``(ny, nx)``, for ``Scene3D.surface``.

        The y axis points down, so pass ``-Y`` for a scene with y up."""
        P = self._frame(t).reshape(self.ny, self.nx, 3)
        return P[..., 0], P[..., 1], P[..., 2]

    def draw(self, t: float, col="#C9C6FF", w: float = 0.8, fill=None):
        """Draws the sheet at time ``t`` seen from the front, its threads as lines.

        ``fill`` gives a colour for the faces."""
        X, Y, _ = self.grid(t)
        if fill:
            quads = [np.array([[X[j, i], Y[j, i]], [X[j, i + 1], Y[j, i + 1]], [X[j + 1, i + 1], Y[j + 1, i + 1]],
                               [X[j + 1, i], Y[j + 1, i]]]) for j in range(self.ny - 1) for i in range(self.nx - 1)]
            _draw.multi(quads, closed=True, fill=fill, stroke=None)
        lines = [np.c_[X[j], Y[j]] for j in range(self.ny)] + [np.c_[X[:, i], Y[:, i]] for i in range(self.nx)]
        _draw.multi(lines, stroke=col, width=w, fill=None)


# ---------------------------------------------------------------- a gas
class Gas(_History):
    """An ideal gas of hard discs colliding elastically, whose speeds settle into the Maxwell–Boltzmann distribution.

    ``n`` discs of ``radius`` move in the box ``(x, y, w, h)``, starting at random with speeds about ``speed``
    (pt/s) in random directions and colliding elastically with each other and the walls. ``gravity`` (in
    $\\mathrm{pt/s^2}$, pointing down) makes it an atmosphere."""

    def __init__(self, n: int = 200, box=(0.0, 0.0, 400.0, 300.0), radius: float = 4.0, speed: float = 100.0,
                 gravity: float = 0.0, seed: int = 0):
        rng = np.random.default_rng(seed)
        self.n, self.box, self.radius, self.gravity = int(n), tuple(map(float, box)), float(radius), float(gravity)
        x, y, w, h = self.box
        side = int(np.ceil(np.sqrt(n * w / h)))
        gx = np.linspace(x + 2 * radius, x + w - 2 * radius, side)
        gy = np.linspace(y + 2 * radius, y + h - 2 * radius, int(np.ceil(n / side)))
        G = np.stack(np.meshgrid(gx, gy), -1).reshape(-1, 2)[:n]
        self.pos0 = G + rng.uniform(-0.3, 0.3, G.shape) * radius
        ang = rng.uniform(0, 2 * np.pi, n)
        self.vel0 = np.c_[np.cos(ang), np.sin(ang)] * float(speed)

    def run(self, seconds: float, fps: float = 60.0, substeps: int = 4):
        self.fps = float(fps)
        dt = 1.0 / (fps * substeps)
        P, V = self.pos0.copy(), self.vel0.copy()
        x, y, w, h = self.box
        r = self.radius
        iu = np.triu_indices(self.n, 1)
        # total energy (kinetic + gravity's, y down): simultaneous collisions don't share impulses exactly, so the
        # speeds are rescaled each step to keep it (the gas stays at its temperature, collisions elastic overall)
        energy = 0.5 * (V ** 2).sum() - self.gravity * P[:, 1].sum()
        self.frames = [{"pos": P.copy(), "vel": V.copy()}]
        for _ in range(int(round(seconds * fps))):
            for _ in range(substeps):
                V[:, 1] += self.gravity * dt
                P += V * dt
                # walls
                for k, lo, hi in ((0, x + r, x + w - r), (1, y + r, y + h - r)):
                    out = P[:, k] < lo
                    P[out, k], V[out, k] = 2 * lo - P[out, k], np.abs(V[out, k])
                    out = P[:, k] > hi
                    P[out, k], V[out, k] = 2 * hi - P[out, k], -np.abs(V[out, k])
                # collisions: pairs closer than a diameter and approaching
                d = P[:, None, :] - P[None, :, :]
                dist2 = (d ** 2).sum(-1)
                close = (dist2[iu] < (2 * r) ** 2)
                if close.any():
                    i, j = iu[0][close], iu[1][close]
                    dij = P[i] - P[j]
                    dist = np.sqrt((dij ** 2).sum(1)).clip(1e-9)
                    nrm = dij / dist[:, None]
                    rel = ((V[i] - V[j]) * nrm).sum(1)
                    go = rel < 0
                    i, j, nrm, rel, dist = i[go], j[go], nrm[go], rel[go], dist[go]
                    imp = rel[:, None] * nrm
                    np.add.at(V, i, -imp)
                    np.add.at(V, j, imp)
                    push = (2 * r - dist)[:, None] * nrm * 0.5
                    np.add.at(P, i, push)
                    np.add.at(P, j, -push)
                kin = 0.5 * (V ** 2).sum()
                want = energy + self.gravity * P[:, 1].sum()
                if kin > 0 and want > 0:
                    V *= np.sqrt(want / kin)
            self.frames.append({"pos": P.copy(), "vel": V.copy()})
        return self

    def speeds(self, t: float) -> np.ndarray:
        f = self.frames[int(round(np.clip(t, 0, self.duration) * self.fps))]
        return np.linalg.norm(f["vel"], axis=1)

    @staticmethod
    def maxwell(v, kT_over_m: float):
        """The two-dimensional Maxwell–Boltzmann speed density at speeds ``v``.

        With $a = kT/m$ given by ``kT_over_m``, the density is

        $$ p(v) = \\frac{v}{a} \\, e^{-v^2 / (2a)}. $$"""
        v = np.asarray(v, float)
        return v / kT_over_m * np.exp(-v * v / (2 * kT_over_m))

    def temperature(self, t: float = 0.0) -> float:
        """The temperature per unit mass, $kT/m$, from the mean kinetic energy at time ``t``.

        In two dimensions it is $\\langle v^2 \\rangle / 2$."""
        return float((self.speeds(t) ** 2).mean() / 2)

    def draw(self, t: float, cold: str = "#6B67EE", hot: str = "#FFB86B", vmax: float | None = None, outline=True):
        """The discs at ``t``, coloured from ``cold`` (slow) to ``hot`` (fast); the box outlined."""
        f = self.frames[int(round(np.clip(t, 0, self.duration) * self.fps))]
        sp = np.linalg.norm(f["vel"], axis=1)
        vm = vmax or np.percentile(np.linalg.norm(self.vel0, axis=1), 95) * 1.6
        c0 = np.array([int(cold[i:i + 2], 16) for i in (1, 3, 5)], float)
        c1 = np.array([int(hot[i:i + 2], 16) for i in (1, 3, 5)], float)
        bins = np.minimum((sp / vm * 6).astype(int), 5)
        for b in range(6):
            sel = bins == b
            if sel.any():
                col = "#%02x%02x%02x" % tuple(int(v) for v in c0 + (c1 - c0) * (b / 5))
                _draw.dots(f["pos"][sel], self.radius, col)
        if outline:
            x, y, w, h = self.box
            _draw.rect(x, y, w, h, fill=None, stroke="#3B3990", width=1.2)


# ---------------------------------------------------------------- gravity
class NBody(_History):
    """Gravitating bodies attracting each other, integrated by leapfrog so that energy stays put over long runs.

    The bodies start at ``positions`` with ``velocities`` and ``masses``; the gravitational constant is $G = 1$
    in these units, and a ``softening`` length keeps close passes finite."""

    def __init__(self, positions, velocities, masses, softening: float = 4.0):
        self.p0, self.v0 = np.asarray(positions, float), np.asarray(velocities, float)
        self.m, self.eps = np.asarray(masses, float), float(softening)

    def _acc(self, P):
        d = P[None, :, :] - P[:, None, :]
        r2 = (d ** 2).sum(-1) + self.eps ** 2
        np.fill_diagonal(r2, np.inf)
        return (d * (self.m[None, :, None] / r2[..., None] ** 1.5)).sum(1)

    def run(self, seconds: float, fps: float = 60.0, substeps: int = 20):
        self.fps = float(fps)
        dt = 1.0 / (fps * substeps)
        P, V = self.p0.copy(), self.v0.copy()
        a = self._acc(P)
        self.frames = [{"pos": P.copy(), "vel": V.copy()}]
        for _ in range(int(round(seconds * fps))):
            for _ in range(substeps):
                V += 0.5 * dt * a
                P += dt * V
                a = self._acc(P)
                V += 0.5 * dt * a
            self.frames.append({"pos": P.copy(), "vel": V.copy()})
        return self

    def energy(self, t: float) -> float:
        """Kinetic plus potential energy at ``t`` (stays nearly constant)."""
        f = self.frames[int(round(np.clip(t, 0, self.duration) * self.fps))]
        P, V = f["pos"], f["vel"]
        kin = 0.5 * (self.m * (V ** 2).sum(1)).sum()
        d = np.sqrt(((P[None] - P[:, None]) ** 2).sum(-1) + self.eps ** 2)
        iu = np.triu_indices(len(P), 1)
        return float(kin - (self.m[iu[0]] * self.m[iu[1]] / d[iu]).sum())

    def draw(self, t: float, trail: float = 3.0, colors=None, sizes=None, w: float = 1.4):
        """The bodies at ``t`` with ``trail`` seconds of their paths behind them, glowing."""
        k = int(round(np.clip(t, 0, self.duration) * self.fps))
        k0 = max(0, k - int(trail * self.fps))
        cols = colors or ["#FFD27A", "#1EAAF3", "#C9C6FF", "#6B67EE", "#2FD3C9"]
        path = np.array([self.frames[j]["pos"] for j in range(k0, k + 1)])
        for b in range(len(self.m)):
            col = cols[b % len(cols)]
            if len(path) > 1:
                _draw.poly(path[:, b], stroke=col, width=w, fill=None, opacity=70, glow=True)
            rad = (sizes[b] if sizes else 3 + 2.5 * np.log10(1 + self.m[b] / self.m.min()))
            _draw.circle(*path[-1, b], rad, fill=col, stroke=None, glow={"color": col, "size": 2.5 * rad})


# ---------------------------------------------------------------- a double pendulum
class DoublePendulum(_History):
    """A double pendulum of two rods hanging from a pivot, a simple machine with chaotic motion.

    The rods (``lengths`` pt, ``masses``) hang from ``pivot`` and start at angles ``theta`` (radians from straight
    down) with angular speeds ``omega``. The motion is integrated by the classical fourth-order Runge–Kutta
    method."""

    def __init__(self, theta=(2.0, 2.2), omega=(0.0, 0.0), lengths=(100.0, 100.0), masses=(1.0, 1.0),
                 pivot=(480.0, 200.0), g: float = 980.0):
        self.s0 = np.array([*theta, *omega], float)
        self.L, self.M, self.pivot, self.g = np.asarray(lengths, float), np.asarray(masses, float), np.asarray(pivot, float), float(g)

    def _deriv(self, s):
        t1, t2, w1, w2 = s
        (l1, l2), (m1, m2), g = self.L, self.M, self.g
        d = t1 - t2
        den = 2 * m1 + m2 - m2 * np.cos(2 * d)
        a1 = (-g * (2 * m1 + m2) * np.sin(t1) - m2 * g * np.sin(t1 - 2 * t2)
              - 2 * np.sin(d) * m2 * (w2 * w2 * l2 + w1 * w1 * l1 * np.cos(d))) / (l1 * den)
        a2 = (2 * np.sin(d) * (w1 * w1 * l1 * (m1 + m2) + g * (m1 + m2) * np.cos(t1)
                               + w2 * w2 * l2 * m2 * np.cos(d))) / (l2 * den)
        return np.array([w1, w2, a1, a2])

    def run(self, seconds: float, fps: float = 60.0, substeps: int = 20):
        self.fps = float(fps)
        h = 1.0 / (fps * substeps)
        s = self.s0.copy()
        self.frames = [{"state": s.copy(), "pos": self._points(s)}]
        for _ in range(int(round(seconds * fps))):
            for _ in range(substeps):
                k1 = self._deriv(s)
                k2 = self._deriv(s + 0.5 * h * k1)
                k3 = self._deriv(s + 0.5 * h * k2)
                k4 = self._deriv(s + h * k3)
                s = s + h / 6 * (k1 + 2 * k2 + 2 * k3 + k4)
            self.frames.append({"state": s.copy(), "pos": self._points(s)})
        return self

    def _points(self, s):
        p1 = self.pivot + self.L[0] * np.array([np.sin(s[0]), np.cos(s[0])])
        return np.array([self.pivot, p1, p1 + self.L[1] * np.array([np.sin(s[1]), np.cos(s[1])])])

    def draw(self, t: float, trail: float = 4.0, col="#E9E6FF", trail_col="#1EAAF3"):
        """The rods and bobs at ``t``, the lower bob's path for ``trail`` seconds behind it."""
        k = int(round(np.clip(t, 0, self.duration) * self.fps))
        k0 = max(0, k - int(trail * self.fps))
        path = np.array([self.frames[j]["pos"][2] for j in range(k0, k + 1)])
        if len(path) > 1:
            _draw.poly(path, stroke=trail_col, width=1.4, fill=None, opacity=80, glow=True)
        P = self.frames[k]["pos"]
        _draw.poly(P, stroke=col, width=2.2, fill=None)
        _draw.circle(*P[0], 3, fill=col, stroke=None)
        for q in P[1:]:
            _draw.circle(*q, 7, fill=col, stroke=None, glow={"color": trail_col, "size": 10})


# ---------------------------------------------------------------- a flock
class Boids(_History):
    """A flock of birds following Reynolds' three rules of separation, alignment and cohesion.

    ``n`` birds fly in the box ``(x, y, w, h)``; they keep ``separation`` from neighbours,
    match their heading (``alignment``) and steer towards their centre (``cohesion``), within ``sight`` points,
    at speeds up to ``speed``; the box wraps round."""

    def __init__(self, n: int = 100, box=(0.0, 0.0, 960.0, 540.0), speed: float = 160.0, sight: float = 60.0,
                 separation: float = 1.5, alignment: float = 1.0, cohesion: float = 0.8, seed: int = 0):
        rng = np.random.default_rng(seed)
        self.box = tuple(map(float, box))
        x, y, w, h = self.box
        self.p0 = np.c_[rng.uniform(x, x + w, n), rng.uniform(y, y + h, n)]
        ang = rng.uniform(0, 2 * np.pi, n)
        self.v0 = np.c_[np.cos(ang), np.sin(ang)] * speed * 0.6
        self.speed, self.sight = float(speed), float(sight)
        self.k = (float(separation), float(alignment), float(cohesion))

    def run(self, seconds: float, fps: float = 60.0, substeps: int = 2):
        self.fps = float(fps)
        dt = 1.0 / (fps * substeps)
        P, V = self.p0.copy(), self.v0.copy()
        x, y, w, h = self.box
        size = np.array([w, h])
        ks, ka, kc = self.k
        self.frames = [{"pos": P.copy(), "vel": V.copy()}]
        for _ in range(int(round(seconds * fps))):
            for _ in range(substeps):
                d = P[None, :, :] - P[:, None, :]
                d -= size * np.round(d / size)                     # nearest copy across the wrap
                dist = np.sqrt((d ** 2).sum(-1))
                near = (dist < self.sight) & (dist > 0)
                cnt = near.sum(1, keepdims=True).clip(1)
                coh = (d * near[..., None]).sum(1) / cnt
                ali = (V[None, :, :] * near[..., None]).sum(1) / cnt - V
                close = near & (dist < self.sight * 0.4)
                sep = -(d * close[..., None] / (dist[..., None] ** 2 + 1)).sum(1) * self.sight
                acc = ks * sep + ka * ali + kc * coh
                V = V + acc * dt
                sp = np.linalg.norm(V, axis=1, keepdims=True).clip(1e-9)
                V = V / sp * np.clip(sp, 0.4 * self.speed, self.speed)
                P = (P + V * dt - (x, y)) % size + (x, y)
            self.frames.append({"pos": P.copy(), "vel": V.copy()})
        return self

    def draw(self, t: float, size: float = 6.0, col="#C9C6FF"):
        """The birds at ``t`` as small arrowheads pointing where they fly."""
        f = self.frames[int(round(np.clip(t, 0, self.duration) * self.fps))]
        P, V = f["pos"], f["vel"]
        u = V / np.linalg.norm(V, axis=1, keepdims=True).clip(1e-9)
        n = np.c_[-u[:, 1], u[:, 0]]
        tips = [np.array([p + u_ * size, p - u_ * size * 0.6 + n_ * size * 0.45, p - u_ * size * 0.3,
                          p - u_ * size * 0.6 - n_ * size * 0.45]) for p, u_, n_ in zip(P, u, n)]
        _draw.multi(tips, closed=True, fill=col, stroke=None)


# ---------------------------------------------------------------- a 2D liquid
class Liquid2D(_History):
    """Water simulated with Position Based Fluids in native code, poured from coloured parts that mix where they meet.

    The fluid is incompressible and slightly viscous, and keeps its swirls. The parts ``rects``
    ``[(x, y, w, h), …]`` (and ``polygons``, each an array of points of shape ``(n, 2)``) are filled with particles
    ``spacing`` apart, each part dyed its colour from ``dyes``, falling inside ``box`` (x, y, w, h: walls and floor;
    open at the top); ``shelf``, as ``(x0, x1, y)``, is a ledge to pour off. ``mixing``: how fast colours blend where they meet.
    Needs the native helper (``splinx-cli``)."""

    def __init__(self, rects=(), polygons=(), box=(0.0, 0.0, 600.0, 400.0), spacing: float = 6.0, dyes=None,
                 gravity: float = 900.0, mixing: float = 0.6, shelf=None):
        parts = [np.array([[x, y], [x + w, y], [x + w, y + h], [x, y + h]], float) for x, y, w, h in rects]
        parts += [np.asarray(p, float) for p in polygons]
        if not parts:
            raise ValueError("Liquid2D: give rects or polygons to fill with water")
        dyes = list(dyes or ["#1EAAF3", "#6B67EE", "#2FD3C9", "#C9C6FF"])
        pts, dye = [], []
        h = float(spacing)
        for k, poly in enumerate(parts):
            (x0, y0), (x1, y1) = poly.min(0), poly.max(0)
            gx, gy = np.meshgrid(np.arange(x0 + h / 2, x1, h), np.arange(y0 + h / 2, y1, h))
            G = np.c_[gx.ravel(), gy.ravel()]
            G = G[_inside(G, poly)]
            pts.append(G)
            rgb = np.array([int(dyes[k % len(dyes)][i:i + 2], 16) for i in (1, 3, 5)], float) / 255.0
            dye.append(np.tile(rgb ** 2.2, (len(G), 1)))   # dye mixes in linear light
        self.pos0, self.dye0 = np.concatenate(pts), np.concatenate(dye)
        self.box, self.spacing, self.gravity, self.mixing, self.shelf = tuple(map(float, box)), h, float(gravity), float(mixing), shelf

    def run(self, seconds: float, fps: float = 60.0):
        from .. import native
        self.fps = float(fps)
        x, y, w, hh = self.box
        n = len(self.pos0)
        frames = int(round(seconds * fps)) + 1
        out = native.liquid2d(self.pos0, self.dye0, self.spacing, x, x + w, y + hh, self.gravity, 1.0 / fps,
                              self.mixing, self.shelf, frames)
        if out is None:
            raise RuntimeError("Liquid2D needs Splinx's native helper (splinx-cli raster-serve); it isn't available")
        self.frames = [{"pos": P, "dye": D} for P, D in out]
        self.n = n
        return self

    def image(self, t: float, scale: float = 1.0, threshold: float = 0.45, light=(-0.4, -0.8)):
        """The water at time ``t`` as an RGBA image over its box.

        At ``scale`` pixels per point, the particles are splatted to a density, its surface where the density crosses ``threshold``, coloured by the dye and lit from ``light``."""
        x, y, w, hh = self.box
        P, D = self._frame(t, "pos"), self.frames[int(round(np.clip(t, 0, self.duration) * self.fps))]["dye"]
        W, H = max(int(w * scale), 2), max(int(hh * scale), 2)
        q = (P - (x, y)) * scale
        dens = np.zeros((H, W))
        col = np.zeros((H, W, 3))
        ix = np.clip(q[:, 0].astype(int), 0, W - 1)
        iy = np.clip(q[:, 1].astype(int), 0, H - 1)
        np.add.at(dens, (iy, ix), 1.0)
        np.add.at(col, (iy, ix), D)
        k = max(1, int(round(self.spacing * scale * 0.9)))
        from ..three.scene import _box_blur
        for _ in range(2):
            dens = _box_blur(dens, (2 * k + 1, 2 * k + 1))
            col = np.stack([_box_blur(col[..., c], (2 * k + 1, 2 * k + 1)) for c in range(3)], -1)
        rgb = col / np.maximum(dens[..., None], 1e-9)
        dens = dens / ((1.0 / (self.spacing * scale)) ** 2 + 1e-12)   # 1 ≈ water at rest
        alpha = np.clip((dens - threshold) / 0.15, 0, 1)
        gy, gx = np.gradient(dens)
        nrm = np.stack([-gx, -gy, np.full_like(gx, 0.15)], -1)
        nrm /= np.linalg.norm(nrm, axis=-1, keepdims=True)
        L = np.array([light[0], light[1], 0.6])
        L /= np.linalg.norm(L)
        shade = 0.75 + 0.35 * (nrm @ L)
        spec = np.clip(nrm @ ((L + [0, 0, 1]) / np.linalg.norm(L + [0, 0, 1])), 0, 1) ** 30
        disp = np.clip(rgb ** (1 / 2.2) * shade[..., None] + 0.5 * spec[..., None], 0, 1)
        return np.concatenate([disp * 255, alpha[..., None] * 230], -1).astype(np.uint8)

    def draw(self, t: float, scale: float = 1.0, name: str = "water"):
        """The water at ``t`` placed over its box."""
        x, y, w, hh = self.box
        _draw.image(self.image(t, scale), x, y, w, hh, name=name, smooth=True)


def _inside(P, poly):
    """Which points ``P`` (n, 2) lie inside the polygon (even-odd)."""
    x, y = P[:, 0], P[:, 1]
    inside = np.zeros(len(P), bool)
    n = len(poly)
    for i in range(n):
        (ax, ay), (bx, by) = poly[i], poly[(i - 1) % n]
        cross = (ay > y) != (by > y)
        with np.errstate(divide="ignore", invalid="ignore"):
            xi = (bx - ax) * (y - ay) / (by - ay) + ax
        inside ^= cross & (x < xi)
    return inside
