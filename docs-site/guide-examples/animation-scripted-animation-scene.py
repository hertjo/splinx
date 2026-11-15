import numpy as np
from splinx import draw as sx

x = np.linspace(20, 380, 300)

def scene(t):
    """One moment of a travelling wave; t runs from 0 to 1 over the animation and loops."""
    phase = 2 * np.pi * t
    y = 100 - 50 * np.sin(2 * np.pi * (x - 20) / 180 - phase)
    sx.line(20, 100, 380, 100, stroke="#E5E3EC", width=1)
    sx.poly(np.c_[x, y], stroke="#3B5BDB", width=2.5)
    px = 200                                             # a buoy that only moves up and down
    sx.circle(px, 100 - 50 * np.sin(2 * np.pi * (px - 20) / 180 - phase), 7, fill="#E8862A", stroke=None)

sx.Anim("animation-scripted-animation-scene", 400, 200, scene=scene, duration=3, fps=24).mp4()
