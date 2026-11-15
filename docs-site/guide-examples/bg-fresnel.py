import math
from splinx import draw as sx

# The share of unpolarised light reflected at a smooth surface, entering from air, against the angle of incidence:
# a few per cent head-on, all of it at grazing angles.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def fresnel(theta, eta):
    """Reflectance of unpolarised light going from air into a medium of index eta (as in the ray tracer)."""
    ci = math.cos(theta)
    e = 1 / eta  # the side the ray comes from over the far side
    s2 = e * e * (1 - ci * ci)
    ct = math.sqrt(max(0.0, 1 - s2))
    rs = (e * ci - ct) / (e * ci + ct)
    rp = (ci - e * ct) / (ci + e * ct)
    return 0.5 * (rs * rs + rp * rp)

x0, y0, W, H = 70, 20, 380, 160
X = lambda deg: x0 + W * deg / 90
Y = lambda v: y0 + H * (1 - v)

with sx.doc("bg-fresnel", 640, 224):
    sx.line(X(0), Y(0), X(90), Y(0), stroke=INK, width=0.9)
    sx.line(X(0), Y(0), X(0), Y(1), stroke=INK, width=0.9)
    for d in (0, 30, 60, 90):
        sx.line(X(d), Y(0), X(d), Y(0) + 4, stroke=INK, width=0.9)
        sx.tex(rf"${d}^\circ$", X(d), Y(0) + 20, 13, INK, anchor="center")
    for v in (0.5, 1):
        sx.line(X(0) - 4, Y(v), X(0), Y(v), stroke=INK, width=0.9)
        sx.line(X(0), Y(v), X(90), Y(v), stroke=DIM, width=0.6, dash=[1, 2])
        sx.tex(f"${v:g}$", X(0) - 9, Y(v), 13, INK, anchor="right", valign="middle")
    sx.tex(r"$\theta_1$", X(45), Y(0) + 20, 13, INK, anchor="center")
    for eta, col, name in ((1.5, BLUE, "glass"), (1.333, ORANGE, "water")):
        pts = [(X(90 * k / 300), Y(fresnel(math.radians(90 * k / 300 * 0.9999), eta))) for k in range(301)]
        sx.poly(pts, stroke=col, width=1.6)
    for i, (col, name, eta) in enumerate(((BLUE, "glass", r"$\eta = 1.5$"), (ORANGE, "water", r"$\eta = 1.333$"))):
        ly = Y(0.62) + 24 * i
        sx.line(X(90) + 30, ly, X(90) + 50, ly, stroke=col, width=1.6)
        w = sx.text(name + ",", X(90) + 58, ly, 13, INK, valign="middle")
        sx.tex(eta, X(90) + 62 + w, ly, 13, INK, valign="middle")
    sx.text("reflected share", X(0) + 8, Y(1) - 2, 13, DIM, valign="bottom")
