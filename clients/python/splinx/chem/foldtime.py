r"""Timing for a folding trajectory, finding its transition state and playing the run on a variable-speed clock.

A folding run (:func:`~splinx.chem.fold`) spends most of its frames waiting on a plateau and crosses the barrier
in a few. This module finds that transition from the fraction of native contacts $Q$ and builds a clock that
fast-forwards the wait and slows down through the transition, so an animation of the run shows the event that
matters. The clock's frame drives the cartoon, the folding views and the analysis panels alike::

    ts = chem.fold_transition(f)       # ts.start, ts.peak, ts.end (frames), ts.plateau, ts.final (Q levels)
    clock = chem.FoldClock(f, duration=20, start=2, fast=8, slow=0.25)
    k = clock.frame(t)                 # the frame at time t (s), for fold.show(k / (len(f) - 1)) and the panels
    clock.speed(t), clock.label(t)     # how fast it plays now against the clock's base pace: 8.0, "8×"

The transition is found from $Q$ (smoothed): the lock-in is the last rise of $Q$ from the plateau it waited on (its
median over the stretch before the rise) to near the folded value. ``start`` is the last frame before the rise
at the plateau level, ``end`` where $Q$ reaches 90 % of the way up, ``peak`` halfway (the transition state, the top
of the barrier in $Q$). A clock's speed is ``fast`` from the plateau's start to just before the transition, ``slow``
across it, 1 elsewhere, ramped smoothly (in log speed, over ``ramp`` frames), and its base pace set so the whole
trajectory plays in ``duration`` s: frames advance smoothly, without jerks.
"""
from __future__ import annotations

from dataclasses import dataclass

import numpy as np

__all__ = ["FoldClock", "Transition", "fold_transition"]


def _gauss1(a, sigma):
    a = np.asarray(a, float)
    if sigma <= 0 or len(a) < 3:
        return a
    r = int(np.ceil(3 * sigma))
    w = np.exp(-0.5 * (np.arange(-r, r + 1) / sigma) ** 2)
    w /= w.sum()
    return np.convolve(np.r_[[a[0]] * r, a, [a[-1]] * r], w, "valid")


@dataclass(frozen=True)
class Transition:
    r"""The folding transition of a trajectory, as frames where it starts, peaks and ends, and the levels around it.

    ``start`` is where $Q$ leaves its plateau, ``peak`` halfway (the transition state), ``end`` 90 % of the way to
    folded (lock-in); ``plateau`` and ``final`` are the $Q$ levels before and after; ``plateau_start`` is the frame
    from which $Q$ has waited near the plateau level."""

    start: int
    peak: int
    end: int
    plateau: float
    final: float
    plateau_start: int


def fold_transition(f, smooth: float = 3.0) -> Transition:
    r"""Finds the folding transition of ``f`` from its fraction of native contacts, smoothed over ``smooth`` frames.

    See the module for how the start, peak and end are chosen. Returns a :class:`Transition`."""
    q = _gauss1(np.asarray(f.q, float), smooth)
    F = len(q)
    final = float(np.median(q[-max(F // 10, 1):]))
    lock = int(f.folded) if 0 < f.folded < F else int(np.argmax(q >= 0.9 * final))
    hi = 0.9 * final
    # the lock-in: the last time Q rises through hi before (or at) the folded frame
    above = q >= hi
    end = lock
    while end > 0 and above[end - 1]:
        end -= 1
    end = max(end, 1)
    w = max(F // 7, 10)
    plateau = float(np.median(q[max(end - w, 0):max(end - w // 6, 1)]))
    lo = plateau + 0.1 * (hi - plateau)
    below = np.flatnonzero(q[:end] <= lo)
    start = int(below[-1]) if len(below) else 0
    mid = 0.5 * (plateau + hi)
    over = np.flatnonzero(q[start:end + 1] >= mid)
    peak = start + int(over[0]) if len(over) else (start + end) // 2
    # Q got up near the plateau level and stayed within reach of it until the transition
    near = q >= plateau - 0.25 * max(plateau, 1e-6)
    ps = start
    while ps > 0 and near[ps - 1]:
        ps -= 1
    return Transition(start, peak, end, plateau, final, ps)


class FoldClock:
    """A time remap for playing a folding run, fast on the plateau and slow through the transition.

    The run plays in ``duration`` s from ``start`` s (see the module). ``fast`` is the speed on the plateau,
    ``slow`` the speed through the transition (``pad``: frames on either side slowed too, default half its
    length), ``ramp`` the frames over which the speed changes (a Gaussian in log speed). ``transition`` is the
    :class:`Transition`; ``speeds`` (F,) the speed per frame; ``times`` (F,) when each frame plays (s)."""

    def __init__(self, f, duration: float, start: float = 0.0, fast: float = 8.0, slow: float = 0.25,
                 ramp: float = 10.0, pad: float | None = None, transition: Transition | None = None,
                 plateau=None):
        F = len(f)
        ts = transition or fold_transition(f)
        self.transition, self.duration, self.start = ts, float(duration), float(start)
        pad = 0.5 * (ts.end - ts.start) + 2 if pad is None else float(pad)
        a, b = (ts.plateau_start, ts.start - pad - 2 * ramp) if plateau is None else plateau
        logs = np.zeros(F)
        k = np.arange(F)
        logs[(k >= a) & (k <= b)] = np.log(fast)
        logs[(k >= ts.start - pad) & (k <= ts.end + pad)] = np.log(slow)
        logs = _gauss1(logs, ramp)
        self.speeds = np.exp(logs)
        dt = 1.0 / self.speeds  # time per frame at base pace 1 frame/s
        T = np.r_[0.0, np.cumsum(0.5 * (dt[1:] + dt[:-1]))]
        self.rate = T[-1] / self.duration if self.duration > 0 else 1.0  # base pace: frames per second
        self.times = self.start + T / max(self.rate, 1e-12)

    def frame(self, t: float) -> float:
        """The (fractional) frame at time ``t`` in seconds, clamped to the trajectory.

        A cubic Hermite curve through the frames' times with the speed as its slope, so the pace changes smoothly
        (no step at any frame)."""
        T = self.times
        n = len(T)
        if n < 2 or t <= T[0]:
            return 0.0
        if t >= T[-1]:
            return float(n - 1)
        i = min(int(np.searchsorted(T, t, "right")) - 1, n - 2)
        h = T[i + 1] - T[i]
        s = (t - T[i]) / h
        m0, m1 = self.rate * self.speeds[i] * h, self.rate * self.speeds[i + 1] * h
        s2, s3 = s * s, s * s * s
        return float(i + (s3 - 2 * s2 + s) * m0 + (-2 * s3 + 3 * s2) + (s3 - s2) * m1)

    def u(self, t: float) -> float:
        """The frame at time t as a fraction of the trajectory (for ``item.show``)."""
        return self.frame(t) / max(len(self.times) - 1, 1)

    def speed(self, t: float) -> float:
        """How fast the trajectory plays at time t against the base pace (1: base, 8: eight times faster)."""
        return float(np.interp(self.frame(t), np.arange(len(self.speeds)), self.speeds))

    def at(self, frame: float) -> float:
        """When the frame plays (s)."""
        return float(np.interp(frame, np.arange(len(self.times)), self.times))

    def label(self, t: float) -> str:
        """The speed at t as short text: "8×", "1.5×", "0.25×"."""
        s = self.speed(t)
        if s >= 2.0:
            return f"{s:.0f}×"
        if s >= 0.95:
            return f"{s:.1f}×"
        return f"{s:.2f}×"
