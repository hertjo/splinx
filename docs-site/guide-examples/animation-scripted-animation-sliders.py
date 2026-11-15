import numpy as np
from splinx import draw as sx

# In the Script panel these become a slider and a checkbox; dragging one runs the script again.
damping = sx.slider("damping", 0.0, 1.0, 0.25)
envelope = sx.checkbox("envelope", True)

t = np.linspace(0, 10, 400)
with sx.doc("animation-scripted-animation-sliders", 420, 180):
    P = sx.Plot(40, 20, 360, 130, (0, 10), (-1.1, 1.1))
    P.line(t, np.exp(-damping * t) * np.cos(2 * np.pi * 0.6 * t), "#3B5BDB", 2)
    if envelope:
        for sign in (1, -1):
            P.line(t, sign * np.exp(-damping * t), "#E8862A", 1)
    sx.text(f"damping = {damping:.2f}", 220, 172, 11, "#16143C", anchor="center")
