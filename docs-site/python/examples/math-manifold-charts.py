# Examples for splinx.math.manifold.charts. Each cell starts with "# %% <name>" and runs on its own.

# %% Chart
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
# a chart of the upper hemisphere: forget the height, (x, y, z) -> (x, y)
up = mf.Chart(phi=lambda p: np.asarray(p)[..., :2],
              inv=lambda x: np.concatenate([x, np.sqrt(np.clip(1 - (x ** 2).sum(-1, keepdims=True), 0, 1))], -1),
              contains=lambda p: np.asarray(p)[..., 2] > 0, name="graph chart", color=t.sky)
with sx.doc("manifold-chart", 420, 230):
    sx.background(t.bg)
    S = sx.Scene3D(220, 220, az=-60, el=28, box=((-1.1, 1.1),) * 3, aspect=(1, 1, 1), ox=0, oy=5)
    S.sphere((0, 0, 0), 1.0, color=t.deep, n=48)
    S.place("sphere")
    lines = []
    for k in np.linspace(-0.9, 0.9, 7):
        s = np.linspace(-1, 1, 120)
        for L in (np.c_[s, 0 * s + k], np.c_[0 * s + k, s]):
            L = L[(L ** 2).sum(1) < 0.995]
            p = up.inv(L)
            lines.append((p[:, 0], p[:, 1], p[:, 2]))
    S.lines(lines, t.sky, w=0.8)
    P = sx.Plot(260, 40, 140, 140, (-1.1, 1.1), (-1.1, 1.1))
    th = np.linspace(0, 2 * np.pi, 200)
    sx.poly(P.P(np.cos(th), np.sin(th)), True, fill=t.sky, stroke=t.ink, width=0.8, opacity=12)
    for k in np.linspace(-0.9, 0.9, 7):
        h = np.sqrt(1 - k * k)
        sx.line(P.X(-h), P.Y(k), P.X(h), P.Y(k), stroke=t.sky, width=0.7)
        sx.line(P.X(k), P.Y(-h), P.X(k), P.Y(h), stroke=t.sky, width=0.7)
    sx.arrow((205, 110), (250, 110), t.soft, 1.0, 6)
    sx.tex(r"$\varphi(x, y, z) = (x, y)$ on $z > 0$", 330, 205, 10, t.ink, "center")

# %% stereographic
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
N = mf.stereographic(+1)
with sx.doc("manifold-stereographic", 420, 250):
    sx.background(t.bg)
    S = sx.Scene3D(200, 210, az=-60, el=22, box=((-1.1, 1.1),) * 3, aspect=(1, 1, 1), oy=10)
    S.sphere((0, 0, 0), 1.0, color=t.deep, n=48)
    S.place("sphere")
    P = sx.Plot(220, 15, 190, 190, (-3, 3), (-3, 3))
    u = np.linspace(0, 2 * np.pi, 240)
    for k, lat in enumerate(np.radians([-60, -30, 0, 30, 60])):   # circles of latitude
        p = np.c_[np.cos(lat) * np.cos(u), np.cos(lat) * np.sin(u), np.full_like(u, np.sin(lat))]
        col = t.sky if lat <= 0 else t.violet
        S.lines([(p[:, 0], p[:, 1], p[:, 2])], col, w=1.0)
        x = N.phi(p)
        P.line(x[:, 0], x[:, 1], col=col, w=1.0, decimate=False)
    v = np.linspace(-np.pi / 2 + 0.02, np.pi / 2 - 0.25, 160)
    for lon in np.radians(np.arange(0, 360, 30)):                  # meridians: rays from the origin
        p = np.c_[np.cos(v) * np.cos(lon), np.cos(v) * np.sin(lon), np.sin(v)]
        S.lines([(p[:, 0], p[:, 1], p[:, 2])], t.soft, w=0.5)
        x = N.phi(p)
        P.line(x[:, 0], x[:, 1], col=t.soft, w=0.5, decimate=False)
    S.dots([0], [0], [1], r=3, col=t.ink)
    sx.text("north pole: sent to infinity", 100, 222, 9, t.soft, anchor="center")
    sx.tex(r"$\varphi_N(p) = \dfrac{(p_1, p_2)}{1 - p_3}$", 315, 228, 10, t.ink, "center")

# %% angle_chart
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
A = mf.angle_chart(0.0, 2.2, color=t.sky)          # the arc about θ = 0
B = mf.angle_chart(np.pi, 2.2, color=t.violet)     # the arc about θ = π
cx, cy, r = 110, 115, 70
with sx.doc("manifold-angle-chart", 420, 230):
    sx.background(t.bg)
    sx.circle(cx, cy, r, fill=None, stroke=t.soft, width=0.8)
    for ch, rr in ((A, r + 8), (B, r + 15)):
        c, w = ch.meta["centre"], ch.meta["half_width"]
        s = np.linspace(c - w, c + w, 120)
        sx.polyline(np.c_[cx + rr * np.cos(s), cy - rr * np.sin(s)], stroke=ch.color, width=2.0)
    pts = np.array([0.4, 1.7, 2.9, -1.2])
    P = sx.Plot(230, 40, 170, 140, (-np.pi, np.pi), (-1, 1))
    for y, ch in ((0.5, A), (-0.5, B)):
        sx.line(P.X(-np.pi), P.Y(y), P.X(np.pi), P.Y(y), stroke=ch.color, width=1.0)
        sx.text(ch.name + (" about 0" if ch is A else " about π"), float(P.X(-np.pi)), float(P.Y(y)) - 6, 8, ch.color)
    for th in pts:
        sx.dot(cx + r * np.cos(th), cy - r * np.sin(th), 3, t.ink)
        for y, ch in ((0.5, A), (-0.5, B)):
            if ch.contains(th):
                x = ch.phi(th)[0]
                sx.dot(float(P.X(x)), float(P.Y(y)), 3, t.ink)
    sx.text("each point gets a coordinate in every chart that contains it", 210, 215, 9, t.soft, anchor="center")

# %% Atlas
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
A = mf.Atlas([mf.stereographic(+1), mf.stereographic(-1)])
F = A.transition(0, 1)                     # φ_S ∘ φ_N⁻¹: x ↦ x / |x|²
with sx.doc("manifold-atlas", 420, 240):
    sx.background(t.bg)
    PA = sx.Plot(20, 20, 180, 180, (-2.2, 2.2), (-2.2, 2.2))
    PB = sx.Plot(220, 20, 180, 180, (-2.2, 2.2), (-2.2, 2.2))
    s = np.linspace(-2, 2, 300)
    for k in np.arange(-2, 2.01, 0.5):
        for x, y, col in ((np.full_like(s, k), s, t.sky), (s, np.full_like(s, k), t.violet)):
            PA.line(x, y, col=col, w=0.6, decimate=False)
            u, v = F(x, y)
            PB.line(u, v, col=col, w=0.6, decimate=False)
    for P in (PA, PB):
        sx.rect(P.x0, P.y0, P.w, P.h, fill=None, stroke=t.soft, width=0.6)
    d = A.det(0, 1, np.array([1.0]), np.array([0.5]))[0]
    sx.tex(r"chart $\varphi_N$", 110, 216, 10, t.ink, "center")
    sx.tex(r"the same grid in $\varphi_S$", 310, 216, 10, t.ink, "center")
    sx.tex(rf"$\det D(\varphi_S\circ\varphi_N^{{-1}})(1, 0.5) = {d:.2f}$", 210, 234, 9, t.soft, "center")

# %% ChartPair
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
A = mf.Atlas([mf.stereographic(1, color=t.sky), mf.stereographic(-1, color=t.violet)])
PA = sx.Plot(15, 15, 190, 190, (-2.2, 2.2), (-2.2, 2.2))
PB = sx.Plot(225, 15, 190, 190, (-2.2, 2.2), (-2.2, 2.2))
cp = mf.ChartPair(PA, PB, A, 0, 1, point=(1.4, 0.2), cell=0.28)
readout = lambda: sx.tex(rf"$\det = {cp.det():.2f}$", 215, 225, 10, t.ink, "center")  # noqa: E731
sx.background(t.bg)
sx.add(cp, readout)
sx.play(cp.move((0.2, 1.0)), duration=1.2, ease="in_out")
sx.play(cp.move((-1.2, -0.6)), duration=1.4, ease="in_out")
sx.Anim("manifold-chart-pair", 430, 236, fps=20).mp4()

# %% chart_grid_3d
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
N = mf.stereographic(+1, color=t.sky)
Sth = mf.stereographic(-1, color=t.violet)
with sx.doc("manifold-chart-grid-3d", 300, 260):
    sx.background(t.bg)
    S = sx.Scene3D(300, 240, az=-55, el=18, box=((-1.1, 1.1),) * 3, aspect=(1, 1, 1))
    S.sphere((0, 0, 0), 1.0, color=t.deep, n=56)
    S.place("sphere")
    mf.chart_grid_3d(S, N, radius=1.0, step=0.25)        # the north chart's grid near the south pole
    mf.chart_grid_3d(S, Sth, radius=1.0, step=0.25)      # the south chart's grid near the north pole
    sx.text("two charts' grids on the sphere (each on its unit disc)", 150, 252, 9, t.soft, anchor="center")

# %% IntegralBars
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
bars = mf.IntegralBars(30, 30, 300, 140, [0.9, 1.4, 0.6, 1.1], labels=[r"$\int\rho_1\omega$", r"$\int\rho_2\omega$",
                       r"$\int\rho_3\omega$", r"$\int\rho_4\omega$"], total_label=r"$\int\omega$", size=9)
sx.background(t.bg)
sx.add(bars)
sx.play(bars.fill(), duration=1.6)
sx.play(bars.stack(1), duration=1.0, ease="in_out")
sx.wait(0.4)
sx.Anim("manifold-integral-bars", 360, 200, fps=20).mp4()
