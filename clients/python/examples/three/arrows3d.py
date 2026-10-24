"""3D arrows: a vector field of shaded arrows (shaft and cone, z-buffered) around a sphere, seen from an orbiting
camera; the arrows behind the sphere are hidden by it and hide each other.

Run from the app's Script panel to watch it on the timeline, or: python examples/three/arrows3d.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx

B = ((-2, 2), (-2, 2), (-2, 2))
STOPS = [(0, "#9C9AE8"), (1, "#1EAAF3")]


def swirl(X, Y, Z):
    return -Y + 0.3 * X, X + 0.3 * Y, 0.5 * np.sin(Z)


def figure(cam):
    S = sx.Scene3D(380, 260, camera=cam, box=B, aspect=(1, 1, 1), fit="sphere", margin=4, zoom=1.25)
    S.floor(col="#3A3878")
    S.sphere((0, 0, 0), 0.8, color="#3B5BDB", n=28)
    S.field(swirl, n=4, stops=STOPS, width=1.8, tip=8, tip_width=6)
    S.arrow((0, 0, 0.8), (0, 0, 2.0), color="#ECE9FF", width=2.2, tip=9, tip_width=7)
    S.place()


sx.background("#08072A")
sx.play(sx.Camera3D(figure, lambda u: sx.orbit(u, az0=-60, el=24)), duration=6, ease="linear")
sx.Anim("arrows3d", 380, 260, fps=25).mp4(bg="#08072A")   # from the app's Script panel: also its timeline
