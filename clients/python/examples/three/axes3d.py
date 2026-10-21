"""3D axes with ticks (Manim's ThreeDAxes): numbered axes with cone tips and an xy grid plane through a shaded
sphere, with a helix winding around it, seen from a moving camera. The numbers stay upright and face the viewer;
the parts of the axes, the grid and the helix inside or behind the sphere are hidden.

Run from the app's Script panel to watch it on the timeline, or: python examples/three/axes3d.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx

T = np.linspace(-2.2, 2.2, 400)
HELIX = (1.5 * np.cos(4 * T), 1.5 * np.sin(4 * T), T)


def figure(cam):
    S = sx.ThreeDAxes(400, 280, x_range=(-3, 3, 1), y_range=(-3, 3, 1), z_range=(-2.5, 2.5, 1), camera=cam, margin=6)
    S.sphere((0, 0, 0), 1.2, color="#3B5BDB", n=32)
    S.place()
    S.axes(planes="xy", color="#ECE9FF", grid_color="#3A3878", size=7.5)
    S.lines([HELIX], "#1EAAF3", 1.4)


sx.background("#08072A")
sx.play(sx.Camera3D(figure, [(0, sx.Camera(-60, 22, 1.25)), (0.5, sx.Camera(-10, 38, 1.35)), (1, sx.Camera(40, 15, 1.25))]),
        duration=6)
sx.Anim("axes3d", 400, 280, fps=25).mp4(bg="#08072A")   # from the app's Script panel: also its timeline
