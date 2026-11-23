# Examples for splinx.math.dynamics. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% fractal
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-dynamics-fractal", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, *sm.complex_window(-0.6 + 0j, 3.2, 480 / 270))
    sm.fractal(P, "mandelbrot")   # smooth "glow" colouring towards the set's edge, at the output's pixels

# %% fractal_rgb
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-dynamics-fractal_rgb", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 240, 270, *sm.complex_window(0j, 3.2, 240 / 270))
    Q = sx.Plot(240, 0, 240, 270, *sm.complex_window(0j, 3.2, 240 / 270))
    a = sm.fractal_rgb(P, "julia", c=-0.8 + 0.156j)                  # the pixels, uint8
    b = sm.fractal_rgb(Q, "julia", c=-0.8 + 0.156j, coloring="bands", cycle=12)
    sx.image(a, 0, 0, 240, 270, "julia-glow")
    sx.image(b, 240, 0, 240, 270, "julia-bands")
    sx.text("glow", 12, 258, 10, t.ink, bg=t.bg); sx.text("bands", 252, 258, 10, t.ink, bg=t.bg)

# %% complex_window
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-dynamics-complex_window", 480, 270):
    sx.background(t.bg)
    big = sm.complex_window(-0.6 + 0j, 3.2, 480 / 270)
    sm.fractal(sx.Plot(0, 0, 480, 270, *big))
    c, w = -0.745 + 0.113j, 0.06                               # a window w wide round c, same aspect
    (xa, xb), (ya, yb) = sm.complex_window(c, w, 160 / 90)
    P = sx.Plot(0, 0, 480, 270, *big)
    sx.rect(P.X(xa), P.Y(yb), P.X(xb) - P.X(xa), P.Y(ya) - P.Y(yb), fill=None, stroke=t.ink, width=1)
    sx.rect(10, 10, 160, 90, fill=t.bg, stroke=t.ink, width=1)
    sm.fractal(sx.Plot(10, 10, 160, 90, (xa, xb), (ya, yb)), name="zoom")

# %% zoom_width
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
u = sx.Value(0.0)
c = -0.743643887 + 0.131825904j


def frame():
    w = sm.zoom_width(3.0, 0.002, u())    # exponential: every second magnifies by the same factor
    sm.fractal(sx.Plot(0, 0, W, H, *sm.complex_window(c, w, W / H)))   # at the video's pixels
    sx.text(f"width {w:.4f}", 14, H - 14, 12, t.ink, bg=t.bg)


sx.background(t.bg)
sx.add(frame)
sx.play(u.to(1.0), duration=3.0, ease="linear")
sx.Anim("math-dynamics-zoom_width", W, H, fps=15).mp4(scale=4)   # 1920 × 1080

# %% escape_time
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-dynamics-escape_time", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(40, 20, 420, 200, (-2.0, 0.5), (0, 200))
    x = np.linspace(-2.0, 0.5, 600)
    k = sm.escape_time(0, x + 0.05j, iters=200)    # smooth escape counts along a line just above the real axis
    inside = np.isnan(k)
    P.line(x[~inside], k[~inside], col=t.sky, w=1.2)
    P.dots(x[inside], np.zeros(inside.sum()), r=1.2, col=t.lilac)
    sx.line(P.X(-2), P.Y(0), P.X(0.5), P.Y(0), stroke=t.major, width=0.8)
    sx.text("escape count of z ↦ z² + c,  c = x + 0.05i   (lilac: bounded)", 40, 248, 10, t.soft)

# %% logistic
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-dynamics-logistic", 480, 270):
    sx.background(t.bg)
    for k, (r, col, what) in enumerate(((2.8, t.lilac, "a fixed point"), (3.5, t.sky, "a 4-cycle"), (3.9, t.violet, "chaos"))):
        f = sm.logistic(r)           # x ↦ r x (1 − x)
        xs = [0.2]
        for _ in range(40):
            xs.append(f(xs[-1]))
        P = sx.Plot(40, 15 + 85 * k, 330, 70, (0, 40), (0, 1))
        sx.line(P.X(0), P.Y(0), P.X(40), P.Y(0), stroke=t.major, width=0.6)
        P.line(np.arange(41), xs, col=col, w=1.2)
        P.dots(np.arange(41), xs, r=1.4, col=col)
        sx.text(f"r = {r}: {what}", 385, P.y0 + 40, 10, col)

# %% Cobweb
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-dynamics-Cobweb", 480, 270):
    sx.background(t.bg)
    for k, r in enumerate((3.2, 3.83)):
        P = sx.Plot(30 + 240 * k, 20, 200, 200, (0, 1), (0, 1))
        sm.Cobweb(P, sm.logistic(r), 0.12, steps=40).draw()
        sx.text(f"r = {r}", P.x0, 248, 11, t.lilac)

# %% bifurcation
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-dynamics-bifurcation", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(20, 20, 440, 220, (2.8, 4.0), (0, 1))
    sm.bifurcation(P)    # the logistic map's settled orbits for each r
    sx.text("r = 2.8", 20, 258, 10, t.soft); sx.text("r = 4", 460, 258, 10, t.soft, anchor="right")

# %% bifurcation_rgb
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-dynamics-bifurcation_rgb", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(20, 20, 440, 220, (1.0, 3.0), (-1.0, 1.4))
    # any map f(r, x): here the sine map x ↦ r sin(πx)/2 … shifted, as raw pixels
    rgb = sm.bifurcation_rgb(P, f=lambda r, x: r * np.sin(np.pi * x) / 2.2, gamma=0.4)
    sx.image(rgb, P.x0, P.y0, P.w, P.h, "sine-map")
    sx.tex(r"$x \mapsto \frac{r}{2.2}\sin \pi x$", 20, 258, 11, t.ink)

# %% trajectories
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
path = sm.trajectories("lorenz", np.array([[0.1, 0, 20], [0.101, 0, 20]]), dt=0.005, steps=6000)   # (6001, 2, 3)
with sx.doc("math-dynamics-trajectories", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(20, 20, 210, 230, (-22, 22), (0, 52))        # x against z
    for i, col in ((0, t.sky), (1, t.violet)):
        P.line(path[:, i, 0], path[:, i, 2], col=col, w=0.5)
    Q = sx.Plot(250, 40, 220, 190, (0, 30), (-22, 22))        # x(t) of both: close, then apart
    tt = np.arange(len(path)) * 0.005
    for i, col in ((0, t.sky), (1, t.violet)):
        Q.line(tt, path[:, i, 0], col=col, w=0.9)
    sx.text("x(t) from starts 0.001 apart", 250, 248, 10, t.soft)

# %% attractor_trails
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
starts = np.array([[0.1, 0.0, 20.0], [0.101, 0.0, 20.0], [0.1, 0.001, 20.0]])
path = sm.trajectories("lorenz", starts, dt=0.005, steps=5000)
with sx.doc("math-dynamics-attractor_trails", 480, 270):
    sx.background(t.bg)
    S = sx.Scene3D(480, 270, camera=sx.orbit(0.0, az0=-95, el=10, zoom=1.4), box=((-24, 24), (-30, 30), (0, 54)),
                   aspect=(1, 1, 1.15), res=0.25)
    sm.attractor_trails(S, path, length=1600, w=1.4)   # each particle's last 1600 steps, fading to the tail

# %% ODEParticles
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
mu = 1.5                                                      # Van der Pol: every start winds onto one cycle
f = lambda x, y: (y, mu * (1 - x * x) * y - x)
with sx.doc("math-dynamics-ODEParticles", 560, 300):
    sx.background(t.bg)
    P = sx.Plot(20, 15, 520, 270, (-4.2, 4.2), (-4.4, 4.4))
    fl = sm.ODEParticles(P, f, n=1500, seed=2, dt=0.01, duration=6.0, trail=0.8, pieces=6, width=0.6)
    fl.draw(2.4)                                              # the cloud 2.4 time units on, coloured by speed

# %% ifs
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-dynamics-ifs", 480, 270):
    sx.background(t.bg)
    for k, (name, col, lim) in enumerate([("fern", t.sky, ((-2.8, 2.8), (0, 10))),
                                          ("sierpinski", t.violet, ((-0.05, 1.05), (-0.05, 0.95))),
                                          ("dragon", t.lilac, ((-0.45, 1.25), (-0.45, 0.85)))]):
        pts = sm.ifs(name, n=30000)     # the chaos game
        P = sx.Plot(10 + 157 * k, 20, 145, 220, *lim)
        P.dots(pts[:, 0], pts[:, 1], r=0.35, col=col)
        sx.text(name, P.x0 + 72, 258, 10, t.soft, anchor="center")
