# Examples for splinx.anim.export. Each cell starts with "# %% <name>" and runs on its own; the video it writes is
# shown.

# %% Anim
import numpy as np
from splinx import draw as sx


def scene(t):                                               # an animation is a scene of t in [0, 1] ...
    a = 2 * np.pi * t
    sx.circle(150, 80, 50, fill=None, stroke="#C9CCDA", width=1.5)
    sx.circle(150 + 50 * np.cos(a), 80 + 50 * np.sin(a), 8, fill="#3B5BDB", stroke=None)


anim = sx.Anim("orbit", 300, 160, scene=scene, duration=2.0, fps=12)
print(anim.n_frames(), "frames")
anim.gif(scale=0.5)                                         # ... exported as GIF, WebP, PNG frames, a web player ...
anim.mp4()                                                  # ... or an H.264 MP4 (2x the size in pt)
