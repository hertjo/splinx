import numpy as np
from scipy.stats import gaussian_kde, ks_2samp
from splinx import draw as sx

# nanoparticle diameters from two synthesis routes (TEM, n = 400 each), log-normally distributed
rng = np.random.default_rng(11)
routes = [("Hot injection", rng.lognormal(np.log(12.0), 0.16, 400), "#3B5BDB"),
          ("Heat-up", rng.lognormal(np.log(14.5), 0.24, 400), "#E8590C")]
d = np.linspace(4, 32, 300)
edges = np.arange(4, 32.1, 1.0)

def axis_titles(p, xl, yl):
    sx.tex(xl, p.x0 + p.w / 2, p.y0 + p.h + 22, 7.5, anchor="center")
    sx.rotate(lambda: sx.tex(yl, p.x0 - 28, p.y0 + p.h / 2, 7.5, anchor="center", valign="middle"), -90)()

with sx.doc("science-figures-plots-distributions", 480, 200):
    # (a) histograms as densities, with a kernel density estimate over each
    a = sx.Plot(50, 30, 180, 130, xlim=(4, 32), ylim=(0, 0.22))
    a.frame(xt="auto", yt="auto", grid="y")
    for name, s, col in routes:
        h, _ = np.histogram(s, edges, density=True)
        a.steps(edges, h, col=col, w=0.6, fill=col, fill_op=22)
        a.line(d, gaussian_kde(s)(d), col=col, w=1.3)
        a.line([np.median(s)] * 2, [0, 0.215], col=col, w=0.7, dash=[2, 1.5])
    key = lambda: sx.legend([(name, col, "box") for name, _, col in routes], 162, 42)
    sx.backdrop(key, pad=3)
    key()
    axis_titles(a, "Diameter (nm)", "Density (nm$^{-1}$)")

    # (b) the empirical distribution functions and the Kolmogorov–Smirnov distance between them
    b = sx.Plot(300, 30, 160, 130, xlim=(4, 32), ylim=(0, 1))
    b.frame(xt="auto", yt="auto", grid=True)
    F = []
    for name, s, col in routes:
        v = np.sort(s)
        Fv = np.arange(1, v.size + 1) / v.size
        b.steps(np.r_[4, v], Fv, col=col, w=1.1)
        F.append(np.searchsorted(v, d, side="right") / v.size)
    k = np.argmax(np.abs(F[0] - F[1]))
    D = ks_2samp(routes[0][1], routes[1][1]).statistic
    sx.arrow(b.P([d[k]], [F[1][k]])[0], b.P([d[k]], [F[0][k]])[0], "#212529", w=0.8, head=3.5, both=True)
    b.text(rf"Kolmogorov--Smirnov $D = {D:.2f}$", 31, 0.08, size=6.5, anchor="right", bg="#FFFFFF")
    axis_titles(b, "Diameter (nm)", "Cumulative fraction")

    sx.tex(r"\textbf{a}", 8, 18, 10)
    sx.tex(r"\textbf{b}", 262, 18, 10)
