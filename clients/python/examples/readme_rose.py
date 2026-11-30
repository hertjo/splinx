"""The README's Python example: a Maurer rose, r = sin 6θ walked in steps of 71°, with its formula."""
import numpy as np
from splinx import draw as sx

def rose():
    th = np.radians(np.arange(361) * 71)     # walk r = sin 6θ in steps of 71°
    r = 150 * np.sin(6 * th)
    sx.poly(np.c_[180 + r * np.cos(th), 200 - r * np.sin(th)], stroke="#0500B5", width=0.8)
    sx.tex(r"$r = \sin 6\theta,\quad \theta_k = 71^\circ k$", 180, 380, 13, anchor="center")

sx.single("rose", 360, 400, rose)            # writes figs/rose.pdf
