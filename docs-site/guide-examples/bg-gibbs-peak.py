import numpy as np
from scipy.special import sici
from splinx import draw as sx

# (a) The partial sums S_N of the square wave next to its jump at 0, for N = 3, 9 and 27 odd harmonics. Each first
# peak sits at x_N = pi / (2N) (dots) and has nearly the same height, which tends to (2/pi) Si(pi) = 1.1790.
# (b) Against N (log axes): the largest error, S_N(x_N) - 1, stays near 0.179, while the largest error at a distance
# of at least 1/2 from the jumps falls like 1/N. Pointwise convergence without uniform convergence.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
LIMIT = 2 / np.pi * sici(np.pi)[0]


def S(N, x):
    k = np.arange(1, N + 1)[:, None]
    return 4 / np.pi * (np.sin((2 * k - 1) * np.atleast_1d(x)) / (2 * k - 1)).sum(axis=0)


with sx.doc("bg-gibbs-peak", 660, 262):
    P = sx.Plot(40, 30, 330, 180, (-0.04, 0.72), (-0.15, 1.3))
    P.frame(xt=[(0, "$0$"), (0.2, "$0.2$"), (0.4, "$0.4$"), (0.6, "$0.6$")],
            yt=[(0, "$0$"), (1, "$1$")], grid=False, size=12)
    sx.line(P.x0, P.Y(LIMIT), P.x0 + P.w, P.Y(LIMIT), stroke=ORANGE, width=0.9, dash=[3, 2])
    sx.line(P.X(0), P.Y(1), P.x0 + P.w, P.Y(1), stroke=DIM, width=2.2)
    sx.line(P.X(0), P.Y(0), P.X(0), P.Y(1), stroke=FAINT, width=0.8, dash=[2, 2])
    x = np.linspace(-0.04, 0.72, 1600)
    for N, col, dc in ((3, "#B5BAD0", DIM), (9, "#8C97E6", "#6F7BD9"), (27, BLUE, BLUE)):
        P.line(x, S(N, x), col=col, w=1.4)
        xn = np.pi / (2 * N)
        P.dots([xn], S(N, xn), r=2.8, col=dc)
        sx.tex(f"$N = {N}$", P.X(xn), P.Y(LIMIT) - 11, 12, dc, anchor="center")
    sx.tex(f"${LIMIT:.3f}$", P.x0 - 3.5, P.Y(LIMIT) + 4, 12, ORANGE, anchor="right")
    sx.tex("$x$", P.x0 + P.w + 6, P.y0 + P.h + 4, 13, DIM)
    sx.text("(a) the first peak", P.x0 + P.w / 2, 252, 13, DIM, anchor="center")

    Q = sx.Plot(450, 30, 180, 180, (0, 3), (-3.6, 0))
    Ns = np.unique(np.round(np.logspace(0, 3, 60)).astype(int))
    peak = np.array([S(N, np.pi / (2 * N))[0] - 1 for N in Ns])
    xs = np.linspace(0.5, np.pi / 2, 20000)           # by symmetry, [1/2, pi - 1/2] has the same largest error
    acc, far, k = np.zeros_like(xs), {}, 0
    for k in range(1, Ns[-1] + 1):
        acc += 4 / np.pi * np.sin((2 * k - 1) * xs) / (2 * k - 1)
        if k in set(Ns):
            far[k] = np.abs(acc - 1).max()
    fixed = np.array([far[N] for N in Ns])
    Q.frame(xt=[(v, f"$10^{{{v}}}$" if v else "$1$") for v in (0, 1, 2, 3)],
            yt=[(v, f"$10^{{{v}}}$" if v else "$1$") for v in (-3, -2, -1, 0)], grid=False, size=12)
    Q.line(np.log10(Ns), np.log10(fixed), col=BLUE, w=1.6)
    Q.line(np.log10(Ns), np.log10(peak), col=ORANGE, w=1.6)
    sx.text("largest error", Q.X(3), Q.Y(np.log10(0.179)) - 10, 12, ORANGE, anchor="right")
    sx.text("at least ½ from a jump", Q.X(0.12), Q.Y(-3.3), 12, BLUE)
    sx.tex("$N$", Q.x0 + Q.w + 6, Q.y0 + Q.h + 4, 13, DIM)
    sx.text("(b) the error against N", Q.x0 + Q.w / 2, 252, 13, DIM, anchor="center")
