import numpy as np
from splinx import draw as sx

def scene(t):
    """A pendulum, one swing back and forth over the animation."""
    a = 0.6 * np.cos(2 * np.pi * t)
    bob = (200 + 110 * np.sin(a), 30 + 110 * np.cos(a))
    sx.line(150, 30, 250, 30, stroke="#16143C", width=2)
    sx.line(200, 30, *bob, stroke="#16143C", width=1.5)
    sx.circle(*bob, 12, fill="#3B5BDB", stroke=None)

anim = sx.Anim("animation-export-video-formats", 400, 170, scene=scene, duration=2, fps=24)
anim.gif(scale=1)            # an animated GIF, looping, for slides and chat
anim.webm(bg="#ffffff")      # VP9 WebM (transparent without bg), for web pages
anim.mp4(scale=2)            # H.264 MP4 at twice the size in points: 800 x 340 px
