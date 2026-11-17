import numpy as np
from scipy.optimize import curve_fit
from scipy.ndimage import gaussian_filter1d
from splinx import draw as sx

# (a) The tutorial's dose-response data (same seed and order as its script: 11 concentrations, 3 wells each), the
# Hill curve fitted in log10 c, R_max, the EC50 at half of it and the tangent there, whose slope per decade is
# h ln10 R_max / 4; below, the residual of every well. (b) The fitted curve with the same EC50 and other Hill
# coefficients: h only sets the steepness.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"

rng = np.random.default_rng(11)
t = np.arange(0, 30.01, 0.25)
for amp in (0.0, 38.0, 15.0):                         # the time courses, drawn first in the tutorial's script
    for cell in range(8):
        rng.lognormal(0, 0.25)
        gaussian_filter1d(rng.normal(0, 4, t.size), 1.5)
dc, dy = [], []
for c in 10.0 ** np.arange(-10, -4.99, 0.5):
    for r in range(3):
        dc.append(c)
        dy.append(40 / (1 + (3e-8 / c) ** 1.1) + rng.normal(0, 2.2))
x, dy = np.log10(dc), np.array(dy)
hill = lambda lc, top, lec, n: top / (1 + 10 ** ((lec - lc) * n))
(top, lec, h), _ = curve_fit(hill, x, dy, p0=(40, -7.5, 1))
res = dy - hill(x, top, lec, h)
g = np.linspace(-10.4, -4.6, 300)
XT = [(v, f"$10^{{{v}}}$") for v in (-10, -8, -6)]

with sx.doc("bg-hill-fit", 660, 340):
    P = sx.Plot(44, 30, 300, 170, (-10.4, -4.6), (-4, 48))
    P.frame(xt=[(v, "") for v, _ in XT], yt=[(v, f"${v}$") for v in (0, 20, 40)], grid=False, size=12)
    sx.line(P.x0, P.Y(top), P.x0 + P.w, P.Y(top), stroke=DIM, width=0.9, dash=[3, 2])
    sx.line(P.x0, P.Y(top / 2), P.X(lec), P.Y(top / 2), stroke=DIM, width=0.9, dash=[3, 2])
    sx.line(P.X(lec), P.Y(top / 2), P.X(lec), P.y0 + P.h, stroke=DIM, width=0.9, dash=[3, 2])
    slope = h * np.log(10) * top / 4                  # dR/dlog10(c) at the EC50
    tx = np.array([lec - 0.75, lec + 0.75])
    P.line(tx, top / 2 + slope * (tx - lec), col=ORANGE, w=1.1)
    P.line(g, hill(g, top, lec, h), col=BLUE, w=1.6)
    P.dots(x, dy, r=1.9, col=INK)
    P.dots([lec], [top / 2], r=3.2, col=ORANGE)
    sx.tex(rf"$R_{{\max}} = {top:.1f}$", P.x0 + 6, P.Y(top) - 7, 12, DIM)
    sx.tex(rf"$\mathrm{{EC}}_{{50}} = {10 ** lec * 1e9:.0f}$ nM", P.X(lec) + 6, P.Y(0) - 6, 12, DIM)
    sx.tex(rf"$h = {h:.2f}$", P.X(lec + 0.25), P.Y(31), 12, ORANGE, anchor="right")
    sx.tex(r"$R$ (\%)", P.x0 - 36, P.y0 - 10, 12, INK)

    Q = sx.Plot(44, 214, 300, 60, (-10.4, -4.6), (-6, 6))
    Q.frame(xt=XT, yt=[(v, f"${v}$") for v in (-5, 0, 5)], grid=False, size=12)
    sx.line(Q.x0, Q.Y(0), Q.x0 + Q.w, Q.Y(0), stroke=FAINT, width=0.8)
    Q.lines([([xi, xi], [0, ri]) for xi, ri in zip(x, res)], col=FAINT, w=0.8)
    Q.dots(x, res, r=1.9, col=INK)
    sx.text("residual", Q.x0 + Q.w + 6, Q.Y(0), 12, DIM, valign="middle")
    sx.text("concentration (M)", Q.x0 + Q.w / 2, Q.y0 + Q.h + 34, 12, DIM, anchor="center")
    sx.text("(a) the fit and its residuals", P.x0 + P.w / 2, 332, 13, DIM, anchor="center")

    B = sx.Plot(430, 30, 200, 170, (-10.4, -4.6), (-4, 48))
    B.frame(xt=XT, yt=[(v, f"${v}$") for v in (0, 20, 40)], grid=False, size=12)
    for hh, col, wd in ((0.5, FAINT, 1.4), (h, BLUE, 1.6), (2.5, DIM, 1.4)):
        B.line(g, hill(g, top, lec, hh), col=col, w=wd)
    B.lines([([lec, lec], [-4, top / 2])], col=DIM, w=0.9, dash=[3, 2])
    for k, (hh, col, wd) in enumerate(((2.5, DIM, 1.4), (h, BLUE, 1.6), (0.5, FAINT, 1.4))):
        y = B.y0 + 8 + 18 * k
        sx.line(B.x0 + 10, y, B.x0 + 30, y, stroke=col, width=wd)
        sx.tex(f"$h = {hh:.2f}$" if hh == h else f"$h = {hh:g}$", B.x0 + 36, y, 12, BLUE if hh == h else DIM,
               valign="middle")
    sx.text("(b) the same EC₅₀, other Hill coefficients", B.x0 + B.w / 2, 332, 13, DIM, anchor="center")
