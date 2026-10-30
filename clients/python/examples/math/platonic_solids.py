"""The five Platonic solids, turning; then each makes one turn about its highest-order axis (by 360/k degrees) and
lands on itself: tetrahedron and cube about 3- and 4-fold axes, octahedron 4-fold, dodecahedron and icosahedron
5-fold.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/platonic_solids.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
NAMES = ["tetrahedron", "cube", "octahedron", "dodecahedron", "icosahedron"]
COLS = [t.sky, t.violet, t.deep, t.violet, t.sky]
AXES = {n: max(sm.rotation_axes(n).items()) for n in NAMES}     # (k, axes) for the highest k
spin = sx.Value(0.0)
snap = sx.Value(0.0)


def solids():
    S = sx.Scene3D(W, H, az=-60, el=18, box=((-5.5, 5.5), (-1.2, 1.2), (-1.2, 1.2)), aspect=(1, 0.22, 0.22), res=0.25)
    for i, (name, col) in enumerate(zip(NAMES, COLS)):
        V, F = sm.PLATONIC[name]
        k, axes = AXES[name]
        base = sm.rotate_about([0.3, 1, 0.2], 2 * np.pi * spin() + i)
        turn = sm.rotate_about(base @ axes[0], 2 * np.pi / k * sx.ease("smooth")(snap()))
        sm.draw_polyhedron(S, V, F, R=turn @ base, center=(-4.4 + 2.2 * i, 0, 0), size=0.85, col=col, w=1.0)
        sx.text(name, 96 + 192 * i, 430, 14, t.lilac, anchor="center")
        sx.text(f"{k}-fold axis", 96 + 192 * i, 452, 12, t.soft, anchor="center")


sx.background(t.bg)
sx.add(solids)
sx.play(spin.to(0.5), duration=6, ease="linear", label="turning")
sx.play(snap.to(1.0), duration=2.5, label="one turn about the axis: the same solid")
sx.wait(1.0)
sx.Anim("platonic_solids", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
