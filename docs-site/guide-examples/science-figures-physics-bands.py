import numpy as np
from splinx import draw as sx

# graphene in the tight-binding model: E(k) = ±t|f(k)| − t'|f(k)|², nearest-neighbour bond length 1;
# E_F = 0 at the Dirac point, where f(K) = 0
t, tp = 2.8, 0.15
a1, a2 = np.array([1.5, np.sqrt(3) / 2]), np.array([1.5, -np.sqrt(3) / 2])
def bands(K):
    f = np.abs(1 + np.exp(1j * K @ a1) + np.exp(1j * K @ a2))
    return t * f - tp * f ** 2, -t * f - tp * f ** 2

# the path Γ → K → M → Γ through the Brillouin zone, sampled evenly in |k|
G, Kp, M = np.zeros(2), np.array([2 * np.pi / 3, 2 * np.pi / (3 * np.sqrt(3))]), np.array([2 * np.pi / 3, 0.0])
corners = [G, Kp, M, G]
seg = [np.linalg.norm(b - a) for a, b in zip(corners, corners[1:])]
ticks = np.r_[0, np.cumsum(seg)]
ks, s = [], []
for (a, b), s0, L in zip(zip(corners, corners[1:]), ticks, seg):
    u = np.linspace(0, 1, 200)
    ks.append(a + u[:, None] * (b - a))
    s.append(s0 + u * L)
ks, s = np.concatenate(ks), np.concatenate(s)
up, down = bands(ks)

# density of states from a fine grid over the zone, broadened
g = np.linspace(-np.pi, np.pi, 700)
KX, KY = np.meshgrid(g, g)
Ku, Kd = bands(np.c_[KX.ravel(), KY.ravel()])
E = np.linspace(-10.5, 8.5, 400)
dos = np.histogram(np.r_[Ku, Kd], np.r_[E, E[-1] + E[1] - E[0]] - (E[1] - E[0]) / 2, density=True)[0]
dos = np.convolve(dos, np.exp(-np.linspace(-3, 3, 13) ** 2) / 4.4, mode="same")

BLUE, ORANGE, GREY = "#3B5BDB", "#E8590C", "#868E96"
with sx.doc("science-figures-physics-bands", 420, 240):
    p = sx.Plot(48, 20, 250, 190, xlim=(0, ticks[-1]), ylim=(-10.5, 8.5))
    p.frame(xt=[(v, lab) for v, lab in zip(ticks, [r"$\Gamma$", "$K$", "$M$", r"$\Gamma$"])], yt="auto", grid="x")
    p.line([0, ticks[-1]], [0, 0], col=GREY, w=0.6, dash=[3, 2])
    p.line(s, up, col=ORANGE, w=1.4)
    p.line(s, down, col=BLUE, w=1.4)
    p.text(r"$E_F$", ticks[-1], 0, size=7, col=GREY, dx=-3, dy=-3, anchor="right")
    p.text(r"$\pi^*$", 0.3, 4.6, size=8, col=ORANGE)
    p.text(r"$\pi$", 0.6, -6.6, size=8, col=BLUE)
    sx.arrow((float(p.X(ticks[1])) - 22, float(p.Y(0))), (float(p.X(ticks[1])) - 3, float(p.Y(0))), "#212529",
             w=0.7, head=3.5)
    p.text("Dirac point", ticks[1], 0, size=6.5, dx=-24, dy=2.3, anchor="right", bg="#FFFFFF")
    sx.rotate(lambda: sx.tex(r"$E - E_F$ (eV)", 16, 115, 7.5, anchor="center", valign="middle"), -90)()

    # the density of states on its side, sharing the energy axis
    q = sx.Plot(316, 20, 90, 190, xlim=(0, dos.max() * 1.1), ylim=(-10.5, 8.5))
    q.frame(xt=[], yt=[(v, "") for v, _ in sx.nice_ticks(-10.5, 8.5)], grid=False)
    sx.poly(np.r_[q.P(dos, E), q.P([0, 0], [E[-1], E[0]])], closed=True, fill="#ADB5BD", stroke=None, opacity=60)
    q.line(dos, E, col="#343A40", w=1.0)
    q.line([0, dos.max() * 1.1], [0, 0], col=GREY, w=0.6, dash=[3, 2])
    q.text("van Hove", dos[np.argmax(dos * (E > 0))], E[np.argmax(dos * (E > 0))], size=6.5, dx=-2, dy=-5,
           anchor="right", bg="#FFFFFF")
    sx.tex("DOS (arb. units)", 361, 226, 7.5, anchor="center")
