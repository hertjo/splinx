import numpy as np
from splinx import draw as sx

# one figure function, two looks: a palette with a light and a dark value per colour, for the paper and the talk
pal = sx.Palette({"fg": "#212529", "muted": "#6C757D", "bg": "#FFFFFF", "a": "#3B5BDB", "b": "#E8590C", "c": "#2B8A3E"},
                 dark={"fg": "#ECE9FF", "muted": "#9C9AE8", "bg": "#08072A", "a": "#1EAAF3", "b": "#FFB86B", "c": "#8CE99A"})
x = np.linspace(0, 4 * np.pi, 600)
partial = lambda n: sum(4 / np.pi * np.sin(k * x) / k for k in range(1, 2 * n, 2))   # the first n odd harmonics

def figure(c, x0):
    sx.rect(x0, 0, 250, 176, fill=c.bg, stroke=None)
    p = sx.Plot(x0 + 34, 34, 200, 106, xlim=(0, 4 * np.pi), ylim=(-1.4, 1.4))
    p.frame(xt=[(k * np.pi, s) for k, s in enumerate(["$0$", r"$\pi$", r"$2\pi$", r"$3\pi$", r"$4\pi$"])],
            yt=[(-1, "$-1$"), (0, "$0$"), (1, "$1$")], grid=False, col=c.muted, xl="$t$")
    p.line(x, np.sign(np.sin(x)), col=c.muted, w=0.7, dash=[2, 1.5])
    for n, col in [(1, c.a), (3, c.b), (9, c.c)]:
        p.line(x, partial(n), col=col, w=1.2)
    sx.tex(r"Square wave and its Fourier partial sums $S_n$", x0 + 125, 20, 7.5, c.fg, anchor="center")
    for k, (name, col) in enumerate([("$S_1$", c.a), ("$S_3$", c.b), ("$S_9$", c.c)]):
        sx.line(x0 + 70 + 44 * k, 165, x0 + 82 + 44 * k, 165, color=col, width=1.4)
        sx.tex(name, x0 + 86 + 44 * k, 167.5, 7, c.fg)

with sx.doc("science-figures-looks", 510, 176):
    figure(pal, 0)            # light values: for print
    figure(pal.dark(), 260)   # dark values: for slides and video
