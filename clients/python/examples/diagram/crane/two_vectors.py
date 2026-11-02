"""2-vectors (Discrete Differential Geometry: An Applied Introduction, §4.1, Figures on p. 48), redrawn and animated.
Two vectors u, v span a little parallelogram, the 2-vector u ∧ v. Parallelograms of equal area in the same plane are
the same 2-vector, however skewed or stretched: here they shear and stretch continuously while the area (and the
normal) stay put. Then orientation: u ∧ v = −v ∧ u, the normal flipping from +N to −N.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/crane/two_vectors.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx

W, H = 1200, 720
INK, FILL, SHADE = "#151515", "#D6D9F3", "#000000"
E1, E2 = np.array([1.0, 0.24]), np.array([0.62, -0.92])   # the plane's directions on the page (it lies tilted)
AREA = 6400.0
build, row, morph, orient = (sx.Value(0.0) for _ in range(4))


def to_page(c, a, b):
    return c + a * E1 + b * E2


def parallelogram(c, u, v, alpha=1.0, normal=1.0, labels=None, shadow=True):
    """u ∧ v drawn at c (plane coordinates u, v): shadow, face, normal with its right-angle mark, edge arrows."""
    o = np.zeros(2)
    Q = [o, u, u + v, v]
    centre = (u + v) / 2
    P = np.array([to_page(c, *(q - centre)) for q in Q])
    if alpha <= 0:
        return
    if shadow:
        sx.poly(P + [40, 58], closed=True, fill=SHADE, stroke=None, opacity=9 * alpha, blur=9)
    sx.poly(P, closed=True, fill=FILL, stroke=INK, width=1.3, opacity=100 * alpha)
    m = to_page(c, 0, 0)
    if abs(normal) > 0.02:   # the normal, out of the plane: straight up the page, with its right-angle mark
        tip = m + [0, -78 * normal]
        sx.arrow(m, tip, INK, 1.6, head=8)
        d = E1 / np.linalg.norm(E1) * 9
        up = np.array([0, -9.0 * np.sign(normal)])
        sx.poly(np.array([m + d, m + d + up, m + up]), stroke=INK, width=1.0, opacity=100 * alpha)
    if labels:
        lu, lv = labels
        a0, a1 = to_page(c, *(-centre)) + [-6, 16], to_page(c, *(u - centre)) + [-6, 16]
        sx.arrow(a0, a1, INK, 1.5, head=8)
        b0, b1 = to_page(c, *(-centre)) + [-18, 0], to_page(c, *(v - centre)) + [-18, 0]
        sx.arrow(b0, b1, INK, 1.5, head=8)
        sx.tex(lu, a1[0] + 8, a1[1] + 18, 21, INK)
        sx.tex(lv, b1[0] - 30, b1[1] + 4, 21, INK)


def shape(k, t):
    """Panel k's (u, v) at time t: a family of parallelograms, all of area AREA."""
    a = [90.0, 118.0, 205.0][k] * (1 + 0.28 * np.sin(2 * np.pi * t + k * 2.1))
    s = [16.0, -48.0, 6.0][k] + 38 * np.sin(2 * np.pi * t * 0.5 + k)
    return np.array([a, 0.0]), np.array([s, AREA / a])


def first():
    """The opening figure: u and v, then the parallelogram they span."""
    b = build()
    fade = 1 - min(1, row() * 2)
    if b <= 0 or fade <= 0:
        return
    c = np.array([600.0, 330.0])
    u, v = np.array([150.0, 0.0]), np.array([30.0, 95.0])
    o = to_page(c, -90, -50)
    pu, pv = to_page(c, -90 + u[0] * min(1, b * 2), -50), to_page(c, -90 + v[0] * min(1, b * 2), -50 + v[1] * min(1, b * 2))
    sx.arrow(o, pu, INK, 1.8, head=9)
    sx.arrow(o, pv, INK, 1.8, head=9)
    sx.tex("$u$", pu[0] + 10, pu[1] + 8, 24, INK)
    sx.tex("$v$", pv[0] - 6, pv[1] - 12, 24, INK)
    if b > 0.5:
        k = (b - 0.5) * 2
        P = np.array([o, to_page(c, -90 + u[0] * k, -50), to_page(c, -90 + (u[0] + v[0]) * k, -50 + v[1] * k),
                      to_page(c, -90 + v[0] * k, -50 + v[1] * k)])
        sx.poly(P, closed=True, fill=FILL, stroke=INK, width=1.3, opacity=85 * fade)
        sx.tex(r"$u \wedge v$", *(P.mean(0) + [-26, 8]), 24, INK)


def three():
    r = row()
    if r <= 0:
        return
    fade = min(1, r * 1.5) * (1 - min(1, orient() * 2))
    t = morph()
    for k, cx in enumerate((230.0, 590.0, 960.0)):
        u, v = shape(k, t)
        parallelogram(np.array([cx, 360.0]), u, v, alpha=fade, labels=(f"$u_{k + 1}$", f"$v_{k + 1}$"))
        if fade > 0:
            sx.tex(rf"$|u_{k + 1}\wedge v_{k + 1}| = {abs(u[0] * v[1] - u[1] * v[0]) / 100:.0f}$", cx, 560, 20,
                   "#3B3FA8", anchor="center")
    if fade > 0:
        sx.tex(r"$u_1 \wedge v_1 = u_2 \wedge v_2 = u_3 \wedge v_3$", 600, 640, 26, INK, anchor="center")


def orientation():
    o = orient()
    if o <= 0:
        return
    a = min(1, o * 2)
    u, v = np.array([120.0, 0.0]), np.array([25.0, 70.0])
    parallelogram(np.array([400.0, 380.0]), u, v, alpha=a)
    sx.tex(r"$+N$", 352, 300, 24, INK)
    sx.tex(r"$u\wedge v$", 380, 395, 22, INK)
    flip = np.cos(np.pi * min(1, max(0, (o - 0.45) / 0.45)))   # +1 → −1
    parallelogram(np.array([820.0, 380.0]), u, v, alpha=a, normal=flip)
    sx.tex(r"$-v\wedge u$" if flip < 0 else r"$u\wedge v$", 742 if flip < 0 else 800, 400, 22, INK)
    sx.tex(r"$-N$" if flip < 0 else r"$+N$", 832 if flip < 0 else 772, 470 if flip < 0 else 300, 24, INK)
    if flip < 0:
        sx.tex(r"$u \wedge v = -\,v \wedge u$", 600, 640, 26, INK, anchor="center")


def title():
    sx.text("4.1  Exterior Algebra", 60, 60, 24, INK)


sx.background("#FFFFFF")
sx.add(title, first, three, orientation)
sx.play(build.to(1.0), duration=2.4, ease="in_out_sine", label="u, v, and u ∧ v")
sx.wait(1.0)
sx.play(row.to(1.0), duration=1.2, ease="out_cubic", label="three parallelograms, equal areas")
sx.play(morph.to(2.0), duration=7.0, ease="linear", label="skewed and stretched: the same 2-vector")
sx.play(orient.to(1.0), duration=3.5, ease="in_out_sine", label="orientation: u ∧ v = −v ∧ u")
sx.wait(1.5)
sx.Anim("crane_two_vectors", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
