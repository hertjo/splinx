# Examples for splinx.params. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% param
import numpy as np
from splinx import draw as sx

waves = sx.param("waves", 3, 1, 12)                  # an int slider in the Script panel
damping = sx.param("damping", 0.12, 0, 0.5)          # a number slider
curve = sx.param("curve", ["sin", "cos"])            # a dropdown
with sx.doc("params-param", 320, 150):
    x = np.linspace(0, 1, 300)
    f = np.sin if curve == "sin" else np.cos
    y = np.exp(-damping * 20 * x) * f(2 * np.pi * waves * x)
    sx.polyline(np.c_[20 + 280 * x, 70 - 45 * y], color="#3B5BDB", width=1.5)
    sx.text(f"waves = {waves}, damping = {damping}, curve = {curve}", 160, 138, 9, anchor="center", color="#6C6A8E")

# %% slider
import numpy as np
from splinx import draw as sx

n = sx.slider("sides", 3, 12, default=7, step=1)     # an int slider
r = sx.slider("radius", 10.0, 60.0, default=45.0)    # a number slider
with sx.doc("params-slider", 220, 140):
    t = np.linspace(0, 2 * np.pi, n + 1)[:-1] - np.pi / 2
    sx.poly(np.c_[110 + r * np.cos(t), 65 + r * np.sin(t)], closed=True, fill="#DDEFFA", stroke="#3B5BDB")
    sx.text(f"sides = {n}, radius = {r:g}", 110, 130, 9, anchor="center", color="#6C6A8E")

# %% checkbox
import numpy as np
from splinx import draw as sx

grid = sx.checkbox("grid", True)                     # a checkbox in the Script panel
with sx.doc("params-checkbox", 240, 160):
    P = sx.Plot(30, 15, 190, 120, (0, 1), (0, 1))
    P.frame(xt="auto", yt="auto", grid=grid)
    x = np.linspace(0, 1, 100)
    P.line(x, x ** 3, col="#3B5BDB")

# %% color
from splinx import draw as sx

fill = sx.color("fill", "#E8862A")                   # a colour well in the Script panel
edge = sx.color("edge", "#16143C")
with sx.doc("params-color", 240, 120):
    sx.rect(30, 20, 80, 80, radius=10, fill=fill, stroke=edge, width=2)
    sx.text(f"fill {fill}\nedge {edge}", 130, 55, 10)

# %% set_overrides
from splinx import draw as sx
from splinx.params import set_overrides

set_overrides({"count": 9, "accent": "#2E9E5B"})     # as the Script panel would pass them
n = sx.param("count", 4, 1, 12)
c = sx.color("accent", "#3B5BDB")
with sx.doc("params-set-overrides", 320, 90):
    for i in range(n):
        sx.circle(30 + 32 * i, 40, 12, fill=c, stroke=None)
    sx.text(f"count = {n} (default 4), accent = {c} (default #3B5BDB)", 20, 78, 9, color="#6C6A8E")

# %% params
from splinx import draw as sx
from splinx.params import params

sx.slider("k", 0.0, 1.0, default=0.5)
sx.checkbox("axes", True)
sx.param("curve", ["sin", "cos", "tan"])
sx.color("ink", "#3B5BDB")
declared = params()                                  # what the Script panel would show controls for
with sx.doc("params-params", 340, 30 + 22 * len(declared)):
    for i, p in enumerate(declared):
        extra = {k: v for k, v in p.items() if k not in ("name", "kind", "value", "default")}
        sx.text(p["name"], 20, 28 + 22 * i, 11, weight="semibold")
        sx.text(f"{p['kind']}  value {p['value']}  {extra or ''}", 80, 28 + 22 * i, 9, color="#6C6A8E")
