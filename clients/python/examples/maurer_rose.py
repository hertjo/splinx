"""A Maurer rose: the rose r = sin 6θ walked in steps of 71° (the README's click-to-source recording)."""
import numpy as np
from splinx import draw as sx

N, D, R = 6, 71, 150
CX, CY = 180, 205
LABEL = r"$r = \sin 6\theta,\quad \theta_k = 71^\circ k$"


def point(deg):
    th = np.radians(deg)
    r = R * np.sin(N * th)
    return np.c_[CX + r * np.cos(th),
                 CY - r * np.sin(th)]


def tip(j, col):
    x, y = point(15 + 30 * j)[0]
    sx.circle(x, y, 5.5, fill=col, stroke="#FFF")


def draw():
    sx.circle(CX, CY, R + 8, fill="#F3F4FB", stroke=None)
    walk = point(np.arange(361) * D)
    sx.poly(walk, stroke="#9AA5F2", width=0.6)
    rose = point(np.linspace(0, 360, 1500))
    sx.poly(rose, stroke="#0500B5", width=1.8)
    for j in range(0, 12, 2):
        tip(j, "#E8862A")
    for j in range(1, 12, 2):
        tip(j, "#3B5BDB")
    sx.tex(LABEL, CX, 24, 13, anchor="center")


sx.single("maurer-rose", 2 * CX, 2 * CY, draw)
