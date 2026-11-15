import numpy as np
from scipy.special import gamma, jv
import splinx.math as sm
from splinx import draw as sx

with sx.doc("science-figures-plots-functions", 480, 200):
    # (a) Γ(x) and 1/Γ(x): fplot samples adaptively and cuts the graph at every pole
    a = sx.Plot(36, 26, 190, 140, xlim=(-4.5, 4.5), ylim=(-6, 6))
    a.frame(xt="auto", yt="auto", grid=True, xl="$x$")
    for k in range(-4, 1):
        a.line([k, k], [-6, 6], col="#ADB5BD", w=0.5, dash=[2, 2])              # the poles at 0, −1, −2, …
    sm.fplot(a, gamma, color="#3B5BDB", width=1.3)
    sm.fplot(a, lambda x: 1 / gamma(x), color="#E8590C", width=1.1, dash=[3, 1.5])
    sx.legend([(r"$\Gamma(x)$", "#3B5BDB", "line"), (r"$1/\Gamma(x)$", "#E8590C", "dash")], 60, 14, row=True)

    # (b) Bessel functions of the first kind and their first zeros
    b = sx.Plot(276, 26, 190, 140, xlim=(0, 15), ylim=(-0.5, 1.05))
    b.frame(xt="auto", yt="auto", grid=True, xl="$x$")
    cols = ["#3B5BDB", "#E8590C", "#2B8A3E", "#7048E8"]
    for n, col in enumerate(cols):
        sm.fplot(b, lambda x, n=n: jv(n, x), color=col, width=1.1)
    z = [2.4048, 5.5201, 8.6537, 11.7915, 14.9309]                              # zeros of J0
    b.dots(z, np.zeros(5), r=1.6, col="#3B5BDB")
    b.text(r"$j_{0,1}$", z[0], 0, size=6, dx=-3, dy=9, anchor="right")
    sx.legend([(rf"$J_{n}$", c, "line") for n, c in enumerate(cols)], 300, 14, row=True)
    sx.tex(r"\textbf{a}", 6, 16, 10)
    sx.tex(r"\textbf{b}", 248, 16, 10)
