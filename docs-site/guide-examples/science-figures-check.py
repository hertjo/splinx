import numpy as np
from splinx import draw as sx

# the figure from the report above, with every issue fixed; sx.check() now returns an empty list
t = np.linspace(0, 10, 300)
with sx.doc("science-figures-check", 300, 186):
    p = sx.Plot(40, 34, 230, 120, xlim=(0, 10), ylim=(0, 1.05))
    p.frame(xt="auto", yt="auto", grid="y")
    for tau, col in [(1, "#3B5BDB"), (3, "#E8590C")]:
        p.line(t, np.exp(-t / tau), col=col, w=1.2)
    sx.legend([(r"$\tau = 1$ s", "#3B5BDB", "line"), (r"$\tau = 3$ s", "#E8590C", "line")], 120, 16, row=True)
    p.text(r"$x(t) = e^{-t/\tau}$", 5.2, 0.62, size=8, bg="#FFFFFF")       # on a plate, clear of both curves
    sx.tex("Time (s)", 155, 180, 7.5, anchor="center")
    assert sx.check() == []
