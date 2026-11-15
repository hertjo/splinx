import numpy as np
from splinx import draw as sx

# 300 hard discs, all starting at the same speed, relax to the two-dimensional Maxwell–Boltzmann distribution
g = sx.Gas(n=300, box=(16, 22, 190, 190), radius=3.2, speed=100, seed=4).run(6, fps=30)
early = g.speeds(0.0)
late = np.concatenate([g.speeds(t) for t in np.arange(3, 6, 0.1)])        # pooled over the last 3 s
a = g.temperature(5.0)
v = np.linspace(0, 330, 300)
ORANGE, BLUE = "#E8590C", "#3B5BDB"

with sx.doc("science-figures-physics-gas", 470, 240):
    g.draw(6.0, cold="#3B5BDB", hot="#E8590C", vmax=250)
    sx.colorbar(16, 222, 190, 5, 0, 250, [(0, "#3B5BDB"), (1, "#E8590C")], ticks=[(0, "$0$"), (125, "$125$"),
                (250, "$250$")])
    sx.tex(r"$|v|$ (pt s$^{-1}$)", 210, 227, 6.5, anchor="left", valign="middle")

    p = sx.Plot(290, 26, 165, 160, xlim=(0, 330), ylim=(0, 0.011))
    p.frame(xt="auto", yt=[(0, "$0$"), (0.005, "$0.005$"), (0.01, "$0.01$")], grid="y",
            xl=r"$v$", yl=r"$p(v)$")
    edges = np.arange(0, 331, 12)
    p.steps(edges, np.histogram(late, edges, density=True)[0], col=BLUE, w=0.6, fill=BLUE, fill_op=25)
    p.line(v, sx.Gas.maxwell(v, a), col=ORANGE, w=1.4)
    p.line([early.mean()] * 2, [0, 0.0106], col="#868E96", w=0.8, dash=[3, 2])
    p.text(r"all start at $v_0$", early.mean(), 0.0106, size=6.5, col="#868E96", dx=3, dy=6, bg="#FFFFFF")
    sx.legend([("simulation, $t = 3$--$6$ s", BLUE, "box"), (r"$\frac{v}{a}\,e^{-v^2/2a},\ a = kT/m$", ORANGE, "line")],
              300, 214)
