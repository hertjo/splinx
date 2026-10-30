"""A deep zoom into the Mandelbrot set's Seahorse Valley: ten orders of magnitude at a constant speed, the detail
(iterations) growing with the depth, coloured by the smooth escape count (dark far out, glowing at the edge).

Run from the app's Script panel to watch it on the timeline, or: python examples/math/mandelbrot_zoom.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
C = -0.743643887037151 + 0.13182590420533j        # Seahorse Valley
W0, W1 = 3.2, 3.2e-10
u = sx.Value(0.0)


def view():
    w = sm.zoom_width(W0, W1, u())
    centre = -0.6 + (C - (-0.6)) * min(1.0, 4 * u())   # glide to the target while the zoom starts
    P = sx.Plot(0, 0, W, H, *sm.complex_window(centre, w, W / H))
    sm.fractal(P, "mandelbrot", name="mandelbrot")


SUP = str.maketrans("0123456789", "⁰¹²³⁴⁵⁶⁷⁸⁹")


def counter():
    mag = W0 / sm.zoom_width(W0, W1, u())
    if mag < 1e6:
        label = f"× {mag:,.0f}"
    else:
        e = int(f"{mag:e}".split("e")[1])
        label = f"× {mag / 10 ** e:.1f} · 10{str(e).translate(SUP)}"
    sx.rect(20, H - 64, 190, 44, radius=10, fill=t.panel, stroke=None, opacity=85)
    sx.text(label, 36, H - 36, 18, t.ink)


sx.add(view, counter)
sx.play(u.to(1.0), duration=16, ease="linear", label="zoom")
sx.Anim("mandelbrot_zoom", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
