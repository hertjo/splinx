import numpy as np
from splinx import draw as sx

# The Navigator's slider (crates/ui-egui/src/panels/navigator.rs): position t in [0, 1] gives the zoom
# z = 3.13 (64000 / 3.13)^t percent, a straight line on a logarithmic zoom axis. The dots are the preset zoom
# steps of Zoom In and Zoom Out (ZOOM_STOPS in crates/ui-egui/src/state.rs) at the slider positions that give them.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
STOPS = [3.13, 4.17, 6.25, 8.33, 12.5, 16.67, 25.0, 33.33, 50.0, 66.67, 100.0, 150.0, 200.0, 300.0, 400.0, 600.0,
         800.0, 1200.0, 1600.0, 2400.0, 3200.0, 4800.0, 6400.0, 12800.0, 25600.0, 64000.0]
LO, HI = np.log(3.13), np.log(64000.0)


def slider_to_zoom(t):
    return np.exp(LO + np.clip(t, 0, 1) * (HI - LO))


def zoom_to_slider(z):
    return (np.log(np.clip(z, 3.13, 64000.0)) - LO) / (HI - LO)


with sx.doc("bg-navigator-zoom", 640, 280):
    x0, y0, Wd, Ht = 110, 230, 470, 200
    X = lambda t: x0 + Wd * t
    Y = lambda z: y0 - Ht * (np.log10(z) - np.log10(1)) / (np.log10(100000) - np.log10(1))
    sx.rect(x0, y0 - Ht, Wd, Ht, fill=None, stroke=DIM, width=0.8)
    for z, lab in [(10, "10 %"), (100, "100 %"), (1000, "1 000 %"), (10000, "10 000 %")]:
        sx.line(x0, Y(z), x0 + Wd, Y(z), stroke="#E3E5EE", width=0.7)
        sx.text(lab, x0 - 10, Y(z) + 5, 14, DIM, anchor="right")
    t = np.linspace(0, 1, 200)
    sx.poly(np.c_[X(t), Y(slider_to_zoom(t))], stroke=BLUE, width=1.8)
    for z in STOPS:
        sx.circle(X(zoom_to_slider(z)), Y(z), 3.4, fill=ORANGE, stroke="#FFFFFF", width=0.8)
    for tv in (0, 0.5, 1):
        sx.tex(f"${tv:g}$", X(tv), y0 + 20, 14, DIM, anchor="center")
    sx.text("slider position t", X(0.5), y0 + 42, 14, DIM, anchor="center")
    tm = zoom_to_slider(100.0)
    sx.text(f"100 % at t = {tm:.3f}", X(tm) + 12, Y(100) + 26, 14, INK)
