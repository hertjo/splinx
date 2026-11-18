# Examples for splinx.math.domain. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% domain_color
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-domain-domain_color", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-2.4, 2.4), (-1.35, 1.35))
    # phase picks the colour, modulus lines |f| = 2^k on top: two zeros (±1) and two poles (±i)
    sm.domain_color(P, lambda z: (z**2 - 1) / (z**2 + 1))
    sx.tex(r"$f(z) = \frac{z^2-1}{z^2+1}$", 14, 30, 13, t.ink, bg=t.bg)

# %% domain_rgb
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-domain-domain_rgb", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(20, 35, 200, 200, (-1.5, 1.5), (-1.5, 1.5))
    rgb = sm.domain_rgb(P, lambda z: z**3 - 1, res=0.5)    # just the pixels: rows top to bottom, uint8
    sm.domain_color(P, lambda z: z**3 - 1, res=0.5)
    # work with the array itself: the mean colour of each column, as a strip chart
    mean = rgb.mean(axis=0)
    Q = sx.Plot(250, 35, 210, 200, (0, mean.shape[0] - 1), (0, 255))
    for ch, col in zip(range(3), ("#FF6B6B", "#6BDB8F", t.sky)):
        Q.line(np.arange(mean.shape[0]), mean[:, ch], col=col, w=1.2)
    sx.text(f"array {rgb.shape[0]}×{rgb.shape[1]}×{rgb.shape[2]}, column means of R, G, B", 250, 252, 9, t.soft)

# %% domain_color_vector
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-domain-domain_color_vector", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-2.0, 2.0), (-1.125, 1.125))
    # 16 crisp phase sectors as paths (sharp at any zoom in a PDF), modulus lines on top
    out = sm.domain_color_vector(P, lambda z: (z - 0.7) * (z + 0.6 - 0.3j) ** 2 / (z - 0.2 - 0.9j), n=16)
    sx.text(f"{len(out['sectors'])} sectors", 14, 258, 10, t.ink, bg=t.bg)

# %% phase_sectors
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda z: z**2 - 0.5
with sx.doc("math-domain-phase_sectors", 480, 292):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-2.0, 2.0), (-1.125, 1.125))
    sectors = sm.phase_sectors(P, f, n=6)            # per sector: (data points, triangle faces)
    cols = sm.phase_colors(-np.pi + 2 * np.pi * (np.arange(6) + 0.5) / 6)
    for k, (pts, faces) in enumerate(sectors):
        tris = [[(P.X(pts[i][0]), P.Y(pts[i][1])) for i in face] for face in faces]
        if tris:
            sx.multi(tris, closed=True, fill=cols[k], stroke=cols[k], width=0.3)
    sx.text("6 phase sectors of z² − 1/2, drawn from their triangles", 240, 285, 10, t.soft, anchor="center")

# %% phase_net
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda z: (z - 0.7) * (z + 0.6 - 0.3j) ** 2 / (z - 0.2 - 0.9j)
with sx.doc("math-domain-phase_net", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-2.0, 2.0), (-1.125, 1.125))
    # isochromatic lines (each in its phase colour) and modulus circles, crossing at right angles
    sm.phase_net(P, f, n=16, width=0.9, opacity=90)

# %% colouring
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
look = sm.colouring(modulus="shade", phase_lines=12, brightness=0.85)   # one spec shared by several pictures
f = lambda z: z**2 + 0.3j
with sx.doc("math-domain-colouring", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(10, 25, 220, 220, (-1.6, 1.6), (-1.6, 1.6))
    sm.domain_color(P, f, colouring=look)
    # lint-ok: the 0 / ∞ pole marks are drawn by the sphere itself, right where its net and phase lines meet
    sm.SphereMap(250, 15, 220, 240, f, net=False, colouring=look, grid=False)()
    sx.text("the same colouring in the plane and on the sphere", 240, 262, 9, t.soft, anchor="center")

# %% phase_wheel
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-domain-phase_wheel", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 330, 270, (-1.6, 1.6), (-1.309, 1.309))
    sm.domain_color(P, lambda z: z**3 - 1)
    # the key: a conic gradient through the same phase colours, arg 0 to the right, growing counter-clockwise
    sm.phase_wheel(405, 105, 50, hole=22)
    sm.phase_wheel(405, 215, 26, hue=True)          # the plain hue wheel, for HSV-style colourings
    sx.text("arg f", 405, 170, 10, t.ink, anchor="center")

# %% phase_wheel_stops
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-domain-phase_wheel_stops", 480, 120):
    sx.background(t.bg)
    stops = sm.phase_wheel_stops()                   # offsets follow the OKLab distance round the loop
    sx.rect(20, 30, 440, 40, fill=sx.gradient(stops, method="perceptual"))
    for s in stops:
        sx.line(20 + 440 * s["offset"], 74, 20 + 440 * s["offset"], 82, stroke=t.ink, width=1)
