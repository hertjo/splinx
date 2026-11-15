import numpy as np
from splinx import draw as sx

# Revolve, seen from above: one profile point at radius r swept round the axis in n steps becomes a regular n-gon, so
# a round body is as round as its step count. The orange gap is the largest distance between the polygon and the
# true circle, r (1 - cos(pi / n)): 7.6 % of r at 8 steps, 0.12 % at the default 64.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
R = 64

with sx.doc("bg-solid-revolve", 640, 210):
    for k, n in enumerate([6, 8, 16, 64]):
        cx, cy = 86 + 156 * k, 86
        sx.poly([(cx + R * np.cos(a), cy + R * np.sin(a)) for a in np.linspace(0, 2 * np.pi, 181)], closed=True,
                stroke="#C9CCD8", width=0.8, dash=[2, 2])
        ph = 2 * np.pi * np.arange(n) / n
        sx.poly([(cx + R * np.cos(a), cy - R * np.sin(a)) for a in ph], closed=True, fill="#EEF1FB", stroke=BLUE, width=1.3)  # lint-ok: polygon inscribed in its circle
        mid = np.pi / n
        sag = R * np.cos(mid)
        sx.line(cx + sag * np.cos(mid), cy - sag * np.sin(mid), cx + R * np.cos(mid), cy - R * np.sin(mid), stroke=ORANGE, width=2.4)  # lint-ok: the gap between polygon and circle
        sx.circle(cx, cy, 2, fill=INK, stroke=None)
        sx.tex(f"$n = {n}$", cx, cy + R + 26, 13, INK, anchor="center")
        sx.text(f"{100 * (1 - np.cos(np.pi / n)):.2g} %", cx, cy + R + 48, 13, DIM, anchor="center")
