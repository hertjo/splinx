import numpy as np
from splinx import draw as sx

u = np.linspace(0, 2 * np.pi, 240)
orbit = np.c_[200 + 140 * np.cos(u), 110 + 60 * np.sin(u)]       # an elliptical orbit
sun = lambda: sx.circle(235, 110, 14, fill="#E8862A", stroke=None)
path = lambda: sx.poly(orbit, closed=True, stroke="#3B5BDB", width=1.5, dash=[4, 3], fill=None)
planet = lambda: sx.circle(340, 110, 7, fill="#3B5BDB", stroke=None)

sx.add(sun)
sx.play(sx.Create(path), duration=1.2)                            # the orbit drawn on, from its start
sx.add(planet)
sx.play(sx.MoveAlongPath(planet, orbit), duration=3.0, ease="linear")   # then travelled at even speed
sx.Anim("animation-motion-path", 400, 220, fps=24).mp4()
