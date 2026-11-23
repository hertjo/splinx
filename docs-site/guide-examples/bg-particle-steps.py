import numpy as np
from splinx import draw as sx
import splinx.math as sm

# Particles are integrated once, at fixed steps, and drawn between steps by interpolation. Rows on one time axis:
# frames of a cloud in a linear spiral flow (steps of 0.25), then the largest distance of any particle from the
# exact solution (log scale) for the same steps: along the chord (linear) and along the Hermite cubic, with the
# error at the steps themselves as dots.
INK, DIM, FAINT = "#16143C", "#62667E", "#C9CCDA"
BLUE, ORANGE, INKDOT = "#3B5BDB", "#E8590C", "#16143C"
WHITE = "#FFFFFF"


class TimeRows:
    def __init__(self, x0, x1, t0, t1, gutter=None):
        self.x0, self.x1, self.t0, self.t1 = x0, x1, t0, t1
        self.gutter = gutter if gutter is not None else x0 - 14

    def x(self, t):
        return self.x0 + (np.asarray(t, float) - self.t0) / (self.t1 - self.t0) * (self.x1 - self.x0)

    def label(self, y, text, col=DIM):
        sx.text(text.upper(), self.gutter, y + 4, 9.5, col, anchor="right", weight="bold", tracking=1.1)

    def axis(self, y, ticks, fmt="{:g}"):
        sx.line(self.x0, y, self.x1, y, stroke=FAINT, width=1)
        for t in ticks:
            sx.line(self.x(t), y, self.x(t), y + 4, stroke=FAINT, width=1)
            sx.text(fmt.format(t), float(self.x(t)), y + 17, 10, DIM, anchor="center")


A = np.array([[-0.3, -1.0], [1.0, -0.3]])
f = lambda x, y: (A[0, 0] * x + A[0, 1] * y, A[1, 0] * x + A[1, 1] * y)


def exact(x0, t):
    a, b = -0.3, 1.0                                     # exp(tA) for A = [[a, -b], [b, a]]
    c, s = np.cos(b * t), np.sin(b * t)
    R = np.exp(a * t) * np.array([[c, -s], [s, c]])
    return x0 @ R.T


T = TimeRows(150, 1100, 0, 6, gutter=104)
ramp = ["#C5CEF5", "#748FFC", "#3B5BDB", "#16143C"]
probe = sx.Plot(0, 0, 1, 1, (-2.2, 2.2), (-2.2, 2.2))
H = 0.25
cloud = sm.ODEParticles(probe, f, n=400, seed=5, dt=H, duration=6.0, trail=0.4, pieces=4, width=0.5, dot=1.1,
                        ramp=ramp)
runs = {i: sm.ODEParticles(probe, f, n=400, seed=5, dt=H, duration=6.0, interp=i) for i in ("linear", "hermite")}

with sx.doc("bg-particle-steps", 1180, 430):
    fy, fs = 12, 116
    T.label(fy + fs / 2, "frames")
    for time in (0.0, 1.5, 3.0, 4.5, 6.0):
        cx = float(T.x(time))
        x = min(max(cx - fs / 2, T.x0), T.x1 - fs)          # the first and last frames inside the axis
        sx.rect(x, fy, fs, fs, radius=5, fill=WHITE, stroke=FAINT, width=0.9)
        cloud.P = sx.Plot(x + 4, fy + 4, fs - 8, fs - 8, (-2.2, 2.2), (-2.2, 2.2))
        cloud.draw(time)
        sx.line(cx, fy + fs + 3, cx, fy + fs + 12, stroke=FAINT, width=1)

    # the error, max over particles of |x(t) − exact|, on a log scale
    ey, eh = fy + fs + 40, 210
    T.label(ey + eh / 2, "error")
    lo, hi = -7.0, -1.0
    Y = lambda v: ey + eh - (np.log10(np.maximum(v, 10 ** lo)) - lo) / (hi - lo) * eh  # noqa: E731
    for e in range(-6, 0):
        sx.line(T.x0, Y(10.0 ** e), T.x1, Y(10.0 ** e), stroke="#EEEEF4", width=0.8)
        sx.tex(f"$10^{{{e}}}$", T.x0 - 8, float(Y(10.0 ** e)) + 4, 10, DIM, anchor="right")
    ts = np.linspace(0, 6, 2401)
    x0 = runs["linear"].paths[0]
    for i, col, tag in (("linear", ORANGE, "linear"), ("hermite", BLUE, "hermite")):
        fl = runs[i]
        err = np.array([np.abs(fl.positions(t) - exact(x0, t)).max() for t in ts])
        sx.poly(list(zip(T.x(ts), Y(err))), stroke=col, width=1.4, fill=None)
        sx.text(tag, float(T.x(6.0)) + 8, float(Y(err[ts > 5.5].max())) + 4, 10, col, weight="bold")
    steps = np.arange(0, 6 + 1e-9, H)
    on = np.array([np.abs(runs["hermite"].positions(t) - exact(x0, t)).max() for t in steps])
    for t, v in zip(steps[1:], on[1:]):                      # the steps themselves: Runge–Kutta's error
        sx.circle(float(T.x(t)), float(Y(v)), 2.6, fill=INKDOT, stroke=WHITE, width=1.0)
    sx.text("steps", float(T.x(6.0)) + 8, float(Y(on[-1])) + 16, 10, INKDOT, weight="bold")
    T.axis(ey + eh + 14, range(0, 7))
    sx.tex("$t$", T.x1 + 8, ey + eh + 18, 11, DIM)
