"""Julia sets as c travels a circle around the Mandelbrot set's edge: every c gives its own fractal, connected while
c is inside the Mandelbrot set and dust once it leaves. An inset shows where c is on the Mandelbrot set.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/julia_morph.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
u = sx.Value(0.0)


def c_at():
    return 0.7885 * np.exp(2j * np.pi * u())


def julia():
    P = sx.Plot(0, 0, W, H, *sm.complex_window(0, 3.4, W / H))
    sm.fractal(P, "julia", c=c_at(), iters=180, name="julia")


def inset():
    x0, y0, w, h = W - 252, 18, 234, 156
    sx.rect(x0 - 6, y0 - 6, w + 12, h + 12, radius=10, fill=t.panel, stroke=None, shadow={"blur": 14, "opacity": 60})
    M = sx.Plot(x0, y0, w, h, *sm.complex_window(-0.55, 3.0, w / h))
    sm.fractal(M, "mandelbrot", name="mandelbrot")
    th = np.linspace(0, 2 * np.pi, 200)
    M.line(0.7885 * np.cos(th), 0.7885 * np.sin(th), col=t.lilac, w=0.8, dash=[2, 2])
    c = c_at()
    px, py = float(M.X(c.real)), float(M.Y(c.imag))
    sx.circle(px, py, 3.5, fill="#FFFFFF", stroke=None, glow={"color": t.sky, "size": 9})


def caption():
    sx.rect(18, 18, 300, 100, radius=10, fill=t.panel, stroke=None, opacity=88, shadow={"blur": 14, "opacity": 60})
    sx.tex(r"$z \mapsto z^2 + c$", 34, 58, 30, t.ink)
    c = c_at()
    sx.text(f"c = {c.real:+.3f} {'+' if c.imag >= 0 else '−'} {abs(c.imag):.3f} i", 36, 96, 17, t.lilac)


sx.add(julia, inset, caption)
sx.play(u.to(1.0), duration=12, ease="linear", label="c around the circle")
sx.Anim("julia_morph", W, H, fps=30, loop=True).mp4()   # from the app's Script panel: also its timeline
