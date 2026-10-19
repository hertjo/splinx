"""Shaded solids seen from an orbiting camera: a sphere, a torus, a cylinder, a cone and a cube.

Run from the app's Script panel to watch it on the timeline, or: python examples/three/solids.py (writes figs/*.mp4).
"""
from splinx import draw as sx

B = ((-2, 2), (-2, 2), (0, 1.6))


def figure(cam):
    S = sx.Scene3D(380, 230, camera=cam, box=B, aspect=(1, 1, 0.4), fit="sphere")
    S.floor()
    S.sphere((-1.1, -1.1, 0.5), 0.5, color="#3B5BDB")
    S.torus((1.1, -1.0, 0.25), 0.55, 0.22, color="#E8862A")
    S.cylinder((-1.1, 1.0, 0.0), 0.45, 1.1, color="#0500B5")
    S.cone((1.1, 1.1, 0.0), 0.5, 1.2, color="#7A3EB1")
    S.cuboid((0, 0, 0.35), 0.7, color="#2E7D32")
    S.place()


sx.play(sx.Camera3D(figure, lambda u: sx.orbit(u, az0=-60, el=28)), duration=6, ease="linear")
sx.Anim("solids", 380, 230, fps=20).mp4()   # from the app's Script panel: also its timeline
