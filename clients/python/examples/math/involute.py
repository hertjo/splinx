"""An involute: a taut string wound round a circle and unwound from one point. Its end traces the involute, always
leaving the circle along the tangent, with the length of string unwound so far.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/involute.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
th = sm.math_theme()
f = lambda t: (np.cos(t), np.sin(t))  # noqa: E731
TS = np.linspace(0, 4 * np.pi, 900)
INV = sm.involute(f, TS, 0.0)
u = sx.Value(0.0)
P = sx.Plot(300, 20, 640, 500, (-14.5, 14.5), (-11.3, 11.3))


def figure():
    k = max(2, int(u() * len(TS)))
    a = np.linspace(0, 2 * np.pi, 120)
    P.line(np.cos(a), np.sin(a), col=th.violet, w=2.4, decimate=False, glow=True)
    P.line(INV[:k, 0], INV[:k, 1], col=th.sky, w=1.8, decimate=False, glow=True)
    t = TS[k - 1]
    p, q = np.array(f(t)), INV[k - 1]
    P.line([p[0], q[0]], [p[1], q[1]], col=th.lilac, w=1.4, decimate=False)
    sx.circle(float(P.X(q[0])), float(P.Y(q[1])), 4.5, fill="#FFFFFF", stroke=None, glow={"color": th.sky, "size": 10})


def caption():
    k = max(1, int(u() * len(TS)))
    sx.tex(r"\text{involute of a circle}", 40, 80, 24, th.ink)
    sx.text(f"string unwound: {TS[k - 1]:.2f}", 42, 122, 16, th.lilac)


sx.background(th.bg)
sx.add(figure, caption)
sx.play(u.to(1.0), duration=12, ease="linear", label="unwind")
sx.wait(1.0)
sx.Anim("involute", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
