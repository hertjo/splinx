"""The Riemann zeta function on the critical line: the curve ζ(1/2 + it) in the complex plane as t runs from 0 to
50. It passes through the origin at each zero (14.13, 21.02, 25.01, …); below, Hardy's Z(t) is real and changes
sign at the same t.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/zeta_critical_line.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
th = sm.math_theme()
T = 50.0
ts = np.linspace(0.0, T, 4000)
w = sm.zeta(0.5 + 1j * ts)
Z = sm.hardy_z(np.maximum(ts, 1.0))
zeros = sm.zeta_zeros(10, t_max=T + 1)
u = sx.Value(0.0)


def plane():
    P = sx.Plot(330, 30, 600, 340, (-2.0, 4.5), (-1.8, 1.8))
    P.frame(xt="auto", yt="auto", xl=r"$\mathrm{Re}$", yl=r"$\mathrm{Im}$", grid=False)
    n = max(2, int(u() * len(ts)))
    P.line(w[:n].real, w[:n].imag, col=th.sky, w=1.6, decimate=False, glow=True)
    x, y = float(P.X(w[n - 1].real)), float(P.Y(w[n - 1].imag))
    sx.circle(x, y, 4, fill="#FFFFFF", stroke=None, glow={"color": th.sky, "size": 10})
    sx.circle(float(P.X(0)), float(P.Y(0)), 3, fill=th.lilac, stroke=None)


def hardy():
    Q = sx.Plot(330, 410, 600, 100, (0, T), (-4, 4))
    Q.frame(xt="auto", yt=[(-4, "−4"), (0, "0"), (4, "4")], xl="$t$", yl="$Z(t)$", grid="y")
    n = max(2, int(u() * len(ts)))
    Q.line(ts[:n], np.clip(Z[:n], -4, 4), col=th.violet, w=1.3, decimate=False)
    for z0 in zeros[zeros <= ts[n - 1]]:
        sx.circle(float(Q.X(z0)), float(Q.Y(0)), 3.2, fill=th.lilac, stroke=None, glow={"color": th.lilac, "size": 8})


def caption():
    sx.tex(r"$\zeta\!\left(\tfrac12 + it\right)$", 40, 80, 30, th.ink)
    n = max(1, int(u() * len(ts)))
    sx.text(f"t = {ts[n - 1]:5.2f}", 42, 125, 18, th.lilac)
    found = zeros[zeros <= ts[n - 1]]
    if len(found):
        sx.text("zeros: " + ", ".join(f"{z:.2f}" for z in found[-4:]), 42, 155, 13, th.soft)


sx.background(th.bg)
sx.add(plane, hardy, caption)
sx.play(u.to(1.0), duration=18, ease="linear", label="t from 0 to 50")
sx.wait(1.0)
sx.Anim("zeta_critical_line", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
