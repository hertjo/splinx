import numpy as np
from splinx import draw as sx

# A glass ball (index 1.5) held above a table, in cross-section, lit from above at 25 degrees. Photons are traced from the
# light through both surfaces of the ball by Snell's law and collected where they land; the curve below is the light
# on the table: direct light outside the shadow, and inside it the photons, gathered with the cone filter.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
ETA = 1.5
C, R, FLOOR = np.array([250.0, 70.0]), 40.0, 150.0
th = np.radians(25)
d0 = np.array([np.sin(th), np.cos(th)])  # y down

def refract(d, n, eta):
    ci = -d @ n
    s2 = eta * eta * (1 - ci * ci)
    if s2 >= 1:
        return None
    return eta * d + (eta * ci - np.sqrt(1 - s2)) * n

def circle_hit(o, d, inside):
    oc = o - C
    b = oc @ d
    c = oc @ oc - R * R
    disc = b * b - c
    if disc < 0:
        return None
    t = -b + np.sqrt(disc) if inside else -b - np.sqrt(disc)
    return o + t * d if t > 1e-6 else None

def trace(s):
    perp = np.array([d0[1], -d0[0]])
    o = C + perp * s
    o = o - d0 * ((o[1] - 4) / d0[1])
    p = circle_hit(o, d0, False)
    if p is None:
        return None
    d1 = refract(d0, (p - C) / R, 1 / ETA)
    q = circle_hit(p, d1, True)
    d2 = refract(d1, -(q - C) / R, ETA)
    if d2 is None or d2[1] <= 0.2:
        return None
    t = (FLOOR - q[1]) / d2[1]
    return o, p, q, q + t * d2

paths = [trace(s) for s in np.linspace(-R * 0.999, R * 0.999, 4001)]
paths = [p for p in paths if p is not None]
land = np.array([p[3][0] for p in paths])
# irradiance on the table: photons gathered with a cone filter of radius r, normalised (3 / (pi r^2) in 3D; in 2D 1/r)
r = 3.0
xs = np.linspace(60, 600, 541)
per = (2 * R * 0.999 / 4000) * np.cos(th)  # the light each photon carries, per unit of table length when spread evenly
E = np.array([np.sum(np.clip(1 - np.abs(land - x) / r, 0, None)) for x in xs]) * per / r
# direct light: blocked in the ball's shadow
sh = [C[0] + (FLOOR - C[1]) * np.tan(th) - R / np.cos(th), C[0] + (FLOOR - C[1]) * np.tan(th) + R / np.cos(th)]
direct = np.where((xs > sh[0]) & (xs < sh[1]), 0.0, np.cos(th))
total = direct + E

top = max(total)
print("peak", top)
with sx.doc("bg-rt-caustic", 640, 330):
    sx.poly([tuple(C + R * np.array([np.cos(a), np.sin(a)])) for a in np.linspace(0, 2 * np.pi, 97)], closed=True,
            fill="#EEF1FB", stroke=BLUE, width=1.2)
    for k, (o, p, q, f) in enumerate(paths[80::170]):
        for a, b2 in ((o, p), (p, q), (q, f)):
            sx.line(a[0], a[1], b2[0], b2[1], stroke=ORANGE, width=0.7)  # lint-ok: the rays cross the ball
    sx.line(60, FLOOR, 600, FLOOR, stroke=INK, width=1.2)
    base, scale = 314, 140 / top
    sx.line(60, base, 600, base, stroke="#C9CCD8", width=0.8)
    sx.poly([(x, base - scale * e) for x, e in zip(xs, total)], stroke=INK, width=1.4)
    peak = xs[np.argmax(total)]
    sx.text("caustic", peak + 12, base - 130, 13, ORANGE)
    sx.text("shadow", sh[1] + 8, base - 8, 13, DIM)
    sx.text("direct light", 600, base - scale * np.cos(th) - 8, 13, DIM, anchor="right")
