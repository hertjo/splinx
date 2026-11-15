"""Live dependencies between values and drawings, and values that update themselves step by step.

This module covers motion that is easier to describe as a rule than as a sequence of transitions: a spring, a
pendulum, a point chasing a target. It provides values that advance by a fixed time step, the scene clock
:func:`now`, and drawings that are redrawn every frame. These values feed the drawing functions of a timeline
like any other value.

    x = sx.ValueTracker(0)                                   # = sx.Value: sx.play(x.to(3)), x.by(1), x.set(2)
    pos = sx.updated((0.0, 0.0), lambda p, dt: p + dt * (target() - p) * 4)   # chases target, frame-rate free
    angle = lambda: 90 * sx.now()                            # the scene's time in seconds
    sx.add(sx.always_redraw(lambda: sx.circle(*pos(), 3)))   # every drawing on screen redraws each frame

An updated value is integrated with a fixed step from the start of the timeline, reading the other values (and
updated values) as they were at each step, so any moment comes out the same whatever the frame rate, whichever
frame is drawn first (scrubbing, parallel export workers). Steps are kept: playing forward costs a few steps per
frame, jumping back costs nothing.
"""
from __future__ import annotations

import numpy as np

__all__ = ["Updated", "updated", "now", "always_redraw"]

# the sequence drawing the moment now (set by Sequence._at): updated values and now() read its time
_CURRENT: list = [None]


def _norm(v):
    a = np.array(v, float)
    return float(a) if a.ndim == 0 else a


def now() -> float:
    """Return the time in seconds of the moment being drawn, or 0 outside a timeline."""
    seq = _CURRENT[0]
    return float(seq._now) if seq is not None else 0.0


def always_redraw(fn):
    """Return ``fn`` unchanged; every drawing function on screen is already redrawn each frame.

    Whatever a drawing function reads (values, updated values, :func:`now`) is therefore always current. The
    function is kept for scripts that state it explicitly."""
    return fn


class Updated:
    """A value that changes by itself, advanced by a step function every ``dt`` seconds of the timeline.

    ``step(state, dt)`` returns the new state; it is applied from the start of the timeline (``initial`` at 0),
    e.g. for a spring, a pendulum, a follower easing towards a target. ``step`` may
    read other values (``x()``), updated values and :func:`now`; they are as they were at each step. Calling it
    gives the state at the moment being drawn; :meth:`at` at any time. ``start``: seconds before which it rests at
    ``initial``. Numbers, points and arrays all work."""

    def __init__(self, initial, step, dt: float = 0.01, start: float = 0.0):
        if not dt > 0:
            raise ValueError("dt must be positive")
        self.initial, self.step, self.dt, self.start = _norm(initial), step, float(dt), float(start)
        self._key = None
        self._states: list = []

    def __call__(self):
        return self.at(now())

    @property
    def value(self):
        return self()

    def get_value(self):
        return self()

    def at(self, seconds: float):
        """Return the state at ``seconds`` into the timeline.

        Between steps the state is interpolated, so motion stays smooth at any frame rate."""
        seq = _CURRENT[0]
        key = (id(seq), id(seq._compile()) if seq is not None else None)
        if key != self._key:
            self._key, self._states = key, [self.initial]
        x = (float(seconds) - self.start) / self.dt
        if x <= 0:
            return self.initial
        i = int(x)
        self._advance(seq, i + 1)
        a, b = self._states[i], self._states[i + 1]
        f = x - i
        return _norm(np.asarray(a) + (np.asarray(b) - np.asarray(a)) * f) if f > 1e-9 else a

    def _advance(self, seq, n: int):
        S = self._states
        if len(S) > n:
            return
        if seq is None:
            while len(S) <= n:
                S.append(_norm(self.step(S[-1], self.dt)))
            return
        saved = seq._now
        try:
            while len(S) <= n:
                t = self.start + (len(S) - 1) * self.dt  # the moment the step starts from
                seq._now = t
                seq._update_values(t)
                S.append(_norm(self.step(S[-1], self.dt)))
        finally:
            seq._now = saved
            seq._update_values(saved)

    def __repr__(self):
        return f"Updated({self()!r})"


def updated(initial, step, dt: float = 0.01, start: float = 0.0) -> Updated:
    """Create an :class:`Updated` value, advanced by ``step(state, dt)`` every ``dt`` seconds."""
    return Updated(initial, step, dt, start)

