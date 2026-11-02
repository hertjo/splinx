"""Parallel transport (Discrete Differential Geometry: An Applied Introduction, §8.3, Figure on p. 152), redrawn and
animated. A sphere, the tangent planes at f(p) and f(q) and the map P_pq taking u to v. Then, as in the book's
exercise with a piece of cardboard, the tangent plane rolls from p to q carrying u, arriving as v, and on round a
geodesic triangle: back at p the vector has turned, by the area the loop encloses (holonomy, ∫ K dA on the unit
sphere).

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/crane/parallel_transport.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx

W, H = 1200, 720
INK, ACCENT = "#151515", "#3B3FA8"
C, R = np.array([760.0, 400.0]), 230.0          # the sphere on the page: centre and radius (points)

# the view: the sphere turned so the loop faces us
_a, _b = np.radians(-24), np.radians(28)
VIEW = np.array([[1, 0, 0], [0, np.cos(_a), -np.sin(_a)], [0, np.sin(_a), np.cos(_a)]]) @ \
    np.array([[np.cos(_b), 0, np.sin(_b)], [0, 1, 0], [-np.sin(_b), 0, np.cos(_b)]])


def proj(x):
    """A point of space (the unit sphere's frame) on the page; and its depth (towards us positive)."""
    y = VIEW @ x
    return C + R * np.array([y[0], -y[1]]), y[2]


def unit(v):
    return v / np.linalg.norm(v)


def sphere_image(n=460):
    """The shaded sphere, as in the book: slate at the rim and lower left, light towards the upper right."""
    t = np.linspace(-1, 1, n)
    X, Y = np.meshgrid(t, -t)
    r2 = X * X + Y * Y
    Z = np.sqrt(np.clip(1 - r2, 0, 1))
    L = unit(np.array([0.55, 0.62, 0.56]))
    lam = np.clip(X * L[0] + Y * L[1] + Z * L[2], 0, 1)
    rim = np.clip(Z, 0, 1) ** 0.35
    k = np.clip(0.15 + 0.85 * lam ** 0.9 * rim, 0, 1)[..., None]
    dark, light = np.array([52, 58, 86]), np.array([234, 236, 247])
    rgb = dark + (light - dark) * k
    alpha = np.clip((1 - np.sqrt(r2)) * n / 2, 0, 1) * 255
    return np.dstack([rgb, alpha]).astype(np.uint8)


SPHERE = sphere_image()
# the loop: p → q → r → p along great circles
# chosen as seen (view coordinates: x right, y up, z towards us), so the loop faces us
P0, Q0, R0 = (VIEW.T @ unit(np.array(v)) for v in ((-0.55, 0.42, 0.72), (0.52, 0.46, 0.72), (0.02, -0.52, 0.85)))


def arc(a, b, n):
    th = np.arccos(np.clip(a @ b, -1, 1))
    return [unit(np.sin((1 - s) * th) * a + np.sin(s * th) * b) for s in np.linspace(0, 1, n)]


def transport(points, w):
    """w carried along points on the sphere (each step: projected to the new tangent plane, length kept)."""
    out = [w]
    for x in points[1:]:
        w = unit(w - (w @ x) * x)
        out.append(w)
    return out


LEG = 90
PATH = arc(P0, Q0, LEG) + arc(Q0, R0, LEG)[1:] + arc(R0, P0, LEG)[1:]
U0 = VIEW.T @ np.array([0.15, 1.0, 0.0])   # u: pointing up the page at p
U0 = unit(U0 - (U0 @ P0) * P0)
WS = transport(PATH, U0)
V0 = WS[LEG - 1]                                  # u carried to q: v = P_pq(u)

show, roll, loop = (sx.Value(0.0) for _ in range(3))


def plane(x, w, alpha=1.0, size=0.42):
    """The tangent plane at x, a card with the vector w drawn on it from x."""
    e1 = unit(w)
    e2 = unit(np.cross(x, e1))
    corners = [x + size * (a * e1 * 1.25 + b * e2) for a, b in ((-0.7, -1), (1.1, -1), (1.1, 1), (-0.7, 1))]
    Q = np.array([proj(c)[0] for c in corners])
    sx.poly(Q, closed=True, fill="#FFFFFF", stroke=INK, width=1.4, opacity=100 * alpha)
    o, tip = proj(x)[0], proj(x + 0.34 * w)[0]
    sx.arrow(o, tip, INK, 2.2, head=10)
    sx.circle(o[0], o[1], 4.2, fill=INK, stroke=None)
    return o, tip


def figure():
    a = show()
    sx.image(SPHERE, C[0] - R, C[1] - R, 2 * R, 2 * R, smooth=True, opacity=100 * min(1, a * 2))
    if a < 0.5:
        return
    k = roll()
    if k <= 0:   # the page's figure: the two planes and the map between them
        o, t = plane(P0, U0)
        sx.tex("$u$", t[0] + 6, t[1] - 4, 24, INK)
        sx.tex("$f(p)$", o[0] - 62, o[1] + 22, 24, INK)
        o2, t2 = plane(Q0, V0)
        sx.tex("$v$", t2[0] - 22, t2[1] - 4, 24, INK)
        sx.tex("$f(q)$", o2[0] - 18, o2[1] + 38, 24, INK)
        a0, a1 = o + (o2 - o) * 0.3 + [0, -140], o + (o2 - o) * 0.7 + [0, -140]
        sx.arrow(a0, a1, INK, 1.6, head=9, bend=-30)
        sx.tex(r"$P_{pq}$", (a0[0] + a1[0]) / 2 - 18, a0[1] - 34, 24, INK)
        return
    # rolling: the card carried along the path (to q, then round the loop when loop() > 0)
    end = (LEG - 1) * min(k, 1.0) + (len(PATH) - LEG) * loop()
    i = int(min(end, len(PATH) - 1))
    trail = PATH[:i + 1:6]
    for n, x in enumerate(trail):   # the vectors left behind
        o, t = proj(x)[0], proj(x + 0.2 * WS[6 * n])[0]
        sx.arrow(o, t, ACCENT, 1.4, head=6)
    line = np.array([proj(x)[0] for x in PATH[:i + 1]])
    if len(line) > 1:
        sx.poly(line, stroke=ACCENT, width=2.0)
    plane(PATH[i], WS[i])
    if loop() > 0.999:   # back at p: where u pointed, and the turn
        o, t0 = proj(P0)[0], proj(P0 + 0.34 * U0)[0]
        sx.arrow(o, t0, "#777777", 2.0, head=10, dash=[5, 4])
        sx.tex("$u$", t0[0] - 22, t0[1] - 6, 22, "#777777")
        t1 = proj(P0 + 0.34 * WS[-1])[0]
        a0, a1 = np.arctan2(*(t0 - o)[::-1]), np.arctan2(*(t1 - o)[::-1])
        ts = np.linspace(a0, a0 + (a1 - a0 + np.pi) % (2 * np.pi) - np.pi, 24)
        sx.poly(o + 38 * np.c_[np.cos(ts), np.sin(ts)], stroke=ACCENT, width=1.8)
    if k >= 1 and loop() <= 0:
        sx.tex("$v = P_{pq}(u)$", *(proj(Q0)[0] + [10, 46]), 24, INK)


def text():
    sx.text("8.3  Connections and Parallel Transport", 60, 70, 24, INK)
    if roll() > 0:
        sx.text("roll the tangent plane along the path:", 60, 150, 17, INK)
        sx.text("the arrow on it stays parallel", 60, 176, 17, INK)
    if loop() > 0.999:
        ang = np.degrees(np.arccos(np.clip(WS[-1] @ U0, -1, 1)))
        sx.tex(r"back at $p$ the vector has turned:", 60, 250, 22, INK)
        sx.tex(rf"holonomy $= \int_\Omega K\,dA = {ang:.0f}^\circ$", 60, 292, 24, ACCENT)


sx.background("#FFFFFF")
sx.add(figure, text)
sx.play(show.to(1.0), duration=1.5, ease="in_out_sine", label="the sphere, two tangent planes")
sx.wait(2.0)
sx.play(roll.to(1.0), duration=3.5, ease="in_out_sine", label="roll the plane from p to q")
sx.wait(0.8)
sx.play(loop.to(1.0), duration=6.0, ease="linear", label="on round the loop")
sx.wait(2.0)
sx.Anim("crane_parallel_transport", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
