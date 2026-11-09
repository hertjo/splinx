"""A lens: depth of field and motion blur. A row of spheres recedes into the distance while the focus racks from the
nearest to the farthest (Scene3D.depth_of_field, blurring by each pixel's depth); a small moon orbits fast, and the
exported video smears it as a film camera's shutter would (sx.Anim(motion_blur=0.5)). A glow finish on top.

Run from the app's Script panel to watch it on the timeline (frames sharp there), or:
python examples/anim/lens_effects.py (writes figs/*.mp4, with the motion blur).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
COLS = [t.sky, t.lilac, t.violet, "#4C7BE0", "#2FD3C9", "#E9E6FF"]
BALLS = [((-2.6 + 1.25 * k, 2.4 - 1.1 * k, 0.0), 0.55) for k in range(6)]   # near (front left) to far
focus = sx.Value(0.0)   # 0: the nearest ball sharp … 5: the farthest
spin = sx.Value(0.0)    # the moon's orbit (turns)


def scene():
    S = sx.Scene3D(W, H, camera=sx.Camera(-62, 14, 1.25), box=((-3.5, 3.5), (-3.5, 3.5), (-1.2, 1.2)),
                   aspect=(1, 1, 0.35), fit="box", res=1.5)
    for (c, r), col in zip(BALLS, COLS):
        S.sphere(c, r, col, n=36, shade=0.75)
    a = 2 * np.pi * spin()
    S.sphere((-1.35 + 1.2 * np.cos(a), 1.3 + 1.2 * np.sin(a), 0.35 * np.sin(2 * a)), 0.18, "#FFFFFF", n=20)
    f = focus()
    i = min(int(f), len(BALLS) - 2)
    p = np.array(BALLS[i][0]) * (1 - (f - i)) + np.array(BALLS[i + 1][0]) * (f - i)
    S.depth_of_field(focus=tuple(p), blur=12.0, depth_range=0.3)
    S.place("lens")


def caption():
    sx.text("depth of field", 40, 64, 24, t.ink)
    sx.text("S.depth_of_field(focus=point, blur=12)", 40, 94, 13, t.sky)
    sx.text("motion blur on export: sx.Anim(motion_blur=0.5)", 40, 116, 13, t.soft)


sx.background(t.bg)
sx.finish("glow", bloom=0.5, vignette=0.35)
sx.add(scene, caption)
sx.play(spin.to(1.5), duration=2.5, ease="linear", label="near")
sx.play(focus.to(5.0), spin.to(5.0), duration=5, ease="smooth", label="rack focus")
sx.play(spin.to(6.5), duration=1.5, ease="linear")
sx.play(focus.to(0.0), spin.to(10.0), duration=3, ease="smooth", label="and back")
sx.Anim("lens_effects", W, H, fps=30, motion_blur=0.5).mp4()   # from the app's Script panel: also its timeline
