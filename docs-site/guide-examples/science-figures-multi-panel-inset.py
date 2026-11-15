import numpy as np
from splinx import draw as sx

# a Raman spectrum of a strained silicon film: the main phonon line, two weak features, and a zoom on the
# shoulder of the main line, where the strained layer shows as a second peak
k = np.linspace(100, 1000, 4000)
lor = lambda x0, w, a: a * w ** 2 / ((k - x0) ** 2 + w ** 2)
rng = np.random.default_rng(9)
clean = (lor(520.7, 3.0, 1.0) + lor(514.5, 3.4, 0.16) + lor(302, 18, 0.05) + lor(960, 30, 0.035)
         + 0.012 * np.exp(-(k - 100) / 400))
spec = clean + rng.normal(0, 0.004, k.size)

BLUE, ORANGE, GREEN, GREY = "#3B5BDB", "#E8590C", "#2B8A3E", "#868E96"

with sx.doc("science-figures-multi-panel-inset", 440, 230):
    p = sx.Plot(48, 22, 370, 170, xlim=(100, 1000), ylim=(-0.02, 1.08))
    p.frame(xt="auto", yt=[(0, "$0$"), (0.5, "$0.5$"), (1, "$1$")], grid=False)
    p.line(k, spec, col="#343A40", w=0.7)
    p.text(r"2TA", 302, 0.1, size=6.5, anchor="center")
    p.text(r"2TO", 960, 0.09, size=6.5, anchor="center")
    sx.tex(r"Raman shift (cm$^{-1}$)", 233, 222, 7.5, anchor="center")
    sx.rotate(lambda: sx.tex("Intensity (norm.)", 16, 107, 7.5, anchor="center", valign="middle"), -90)()

    # the zoom: the same data in a second plot, its region marked and joined to it
    x0, x1, y0, y1 = 498, 536, -0.01, 0.3
    r = (float(p.X(x0)), float(p.Y(y1)), float(p.X(x1)), float(p.Y(y0)))
    z = sx.Plot(272, 30, 140, 90, xlim=(x0, x1), ylim=(y0, y1))
    sx.rect(r[0], r[1], r[2] - r[0], r[3] - r[1], fill=None, stroke=GREY, width=0.6)
    for (ax, ay), (bx, by) in [((r[0], r[1]), (z.x0, z.y0 + z.h)), ((r[2], r[1]), (z.x0 + z.w, z.y0 + z.h))]:
        sx.line(ax, ay, bx, by, color=GREY, width=0.5, dash=[2, 1.5])     # drawn first: the panel covers their ends
    sx.rect(z.x0 - 24, z.y0 - 8, z.w + 30, z.h + 48, fill="#FFFFFF", stroke=None)
    z.frame(xt=[(500, "$500$"), (510, "$510$"), (520, "$520$"), (530, "$530$")],
            yt=[(0.1, "$0.1$"), (0.2, "$0.2$")], grid=False, box=True)
    kk = k[(k > x0) & (k < x1)]
    z.dots(kk[::3], spec[(k > x0) & (k < x1)][::3], r=0.8, col="#343A40", opacity=70)
    z.line(k, lor(520.7, 3.0, 1.0), col=BLUE, w=1.0)
    z.line(k, lor(514.5, 3.4, 0.16), col=ORANGE, w=1.0)
    z.line(k, clean, col=GREEN, w=0.8, dash=[3, 1.5])
    sx.legend([("Si", BLUE, "line"), ("strained Si", ORANGE, "line"), ("sum", GREEN, "dash")], 262, 146, size=6,
              row=True)
