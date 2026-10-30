"""Lighting for Scene3D: three Stanford bunnies in ceramic, gold and glass on a floor, lit by lights that move with
the camera (key, fill and a back light for rims), each casting a soft shadow, with ambient occlusion darkening the
creases and contacts and a film finish over the frame. The camera circles once.

Run from the app's Script panel to watch it on the timeline, or: python examples/three/scene_lighting.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
V0, F = sm.stanford_bunny()
V0 = V0 @ np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float).T * 0.62   # y-up scan → z-up, a little smaller
V0[:, 2] -= V0[:, 2].min()
BUNNIES = [(-1.45, "ceramic", "#E9E6FF"), (0.0, "metal", "#D4A84B"), (1.45, "glass", "#A8DCFF")]
spin = sx.Value(0.0)


def scene():
    S = sx.Scene3D(W, H, camera=sx.orbit(spin(), az0=-75, el=16, zoom=1.85), box=((-2.6, 2.6), (-2.6, 2.6), (0, 1.6)),
                   aspect=(1, 1, 0.31), fit="sphere", res=1.5)
    gx, gy = np.meshgrid(np.linspace(-2.6, 2.6, 40), np.linspace(-2.6, 2.6, 40))
    S.surface(gx, gy, np.zeros_like(gx), colors=np.full(gx.shape + (3,), [44, 42, 78], float), material="matte")
    placed = [(V0 + [x, 0, 0], mat, col) for x, mat, col in BUNNIES]
    for V, _, _ in placed:
        S.floor_shadow(V, F, z=0.0, light=(0.35, 0.3, 1.0), blur=9, darkness=0.55)
    for V, mat, col in placed:
        rgb = np.tile([int(col[i:i + 2], 16) for i in (1, 3, 5)], (len(V), 1)).astype(float)
        sm.draw_mesh(S, V, F, colors=rgb, material=mat, place=False)
    S.ambient_occlusion(radius=12, reach=0.12, strength=0.6)
    S.place("bunnies")


def caption():
    sx.text("ceramic · metal · glass", 40, 60, 22, t.ink)
    sx.text("camera lights, soft shadows, ambient occlusion", 40, 88, 13, t.soft)


sx.background(t.bg)
sx.finish("film", grain=0.12, vignette=0.4)
sx.add(scene, caption)
sx.play(spin.to(1.0), duration=10, ease="linear", label="turn")
sx.Anim("scene_lighting", W, H, fps=30, loop=True).mp4()   # from the app's Script panel: also its timeline
