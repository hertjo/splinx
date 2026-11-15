import numpy as np
from splinx import draw as sx

# In the Script panel each of these is a control in the Parameters strip;
# changing one runs the script again. Run headless, they take their defaults.
a = sx.slider("a", 1, 7, default=3, step=1)
b = sx.slider("b", 1, 7, default=2, step=1)
phase = sx.slider("phase", 0.0, 1.0, default=0.1)
ink = sx.color("ink", "#3B5BDB")

t = np.linspace(0, 2 * np.pi, 1200)
with sx.doc("automate-script-panel", 260, 200):
    x = 130 + 100 * np.sin(a * t + phase * np.pi)
    y = 95 - 80 * np.sin(b * t)
    sx.poly(np.c_[x, y], stroke=ink, width=1.6, fill=None)
    sx.text(f"a = {a},  b = {b},  phase = {phase:.2f}π", 130, 192, 9, color="#16143C", anchor="center")
