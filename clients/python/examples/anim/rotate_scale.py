"""Rotate and Scale: a wheel spins at even speed, a square turns about its corner, a disc pulses.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/rotate_scale.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx

a = np.linspace(0, 2 * np.pi, 13)[:-1]


def wheel():
    sx.circle(80, 100, 55, fill=None, stroke="#0500B5", width=3)
    for t in a:
        sx.poly([(80, 100), (80 + 55 * np.cos(t), 100 + 55 * np.sin(t))], stroke="#0500B5", width=1.5)
    sx.circle(80 + 55, 100, 6, fill="#6B67EE", stroke=None)


sq = lambda: sx.rect(190, 60, 60, 60, fill="#B9C3F7", stroke="#3B5BDB", width=2)
disc = lambda: sx.circle(320, 100, 25, fill="#6B67EE", stroke=None)

sx.add(wheel, sq, disc)
sx.play(sx.Rotate(wheel, 720, ease="linear"), sx.Rotate(sq, 90, about="bottom right"), sx.Scale(disc, 1.6), duration=3)
sx.play(sx.Rotate(sq, -90, about="bottom right"), sx.Scale(disc, 1 / 1.6), duration=1)
sx.wait(0.3)
sx.Anim("rotate", 380, 200, fps=30).mp4()   # from the app's Script panel: also its timeline
