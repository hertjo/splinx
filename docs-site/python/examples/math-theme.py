# Examples for splinx.math.theme. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% math_theme
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()                     # the current colour roles
roles = ["bg", "panel", "ink", "soft", "sky", "violet", "lilac", "deep", "grid", "major", "ghost"]
with sx.doc("math-theme-math_theme", 480, 200):
    sx.background(t.bg)
    for k, r in enumerate(roles):
        x, y = 20 + 112 * (k % 4), 24 + 58 * (k // 4)
        sx.rect(x, y, 30, 30, radius=4, fill=getattr(t, r), stroke=t.soft, width=0.5)
        sx.text(r, x + 38, y + 13, 10, t.ink)
        sx.text(getattr(t, r), x + 38, y + 27, 8, t.soft)

# %% Theme
import numpy as np
from splinx import draw as sx
import splinx.math as sm

light = sm.Theme(bg="#FFFFFF", ink="#1F1F1F", soft="#6C6A8E", grid="#E4E3F5", major="#C9C6FF", panel="#F5F5FA")
t = sm.math_theme(light)                # set it: everything drawn after uses these roles
with sx.doc("math-theme-Theme", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-4.8, 4.8), (-2.7, 2.7))
    # lint-ok: î, ĵ and det are drawn by LinearMap itself on the full-window grid it bends; the grid running under them is the design
    sm.LinearMap(P, [[1.5, 0.5], [0.3, 1.1]])()
sm.math_theme(sm.Theme())               # back to the dark lecture palette

# %% phase_colors
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-theme-phase_colors", 480, 270):
    sx.background(t.bg)
    n = 72
    cols = sm.phase_colors(np.linspace(-np.pi, np.pi, n, endpoint=False))   # the cyclic loop
    for k, c in enumerate(cols):
        a0, a1 = -np.pi + 2 * np.pi * k / n, -np.pi + 2 * np.pi * (k + 1.05) / n
        pts = [(240 + 110 * np.cos(a), 135 - 110 * np.sin(a)) for a in np.linspace(a0, a1, 4)]
        pts += [(240 + 60 * np.cos(a), 135 - 60 * np.sin(a)) for a in np.linspace(a1, a0, 4)]
        sx.poly(pts, closed=True, fill=c, stroke=None)
    for a, lab in ((0, "arg 0"), (np.pi / 2, "π/2"), (np.pi, "±π"), (-np.pi / 2, "−π/2")):
        sx.text(lab, 240 + 128 * np.cos(a), 139 - 124 * np.sin(a), 10, t.ink, anchor="center")

# %% density_lut
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
lut = sm.density_lut(256)                # n × 3 uint8, from the background to the densest
with sx.doc("math-theme-density_lut", 480, 200):
    sx.background(t.bg)
    sx.image(np.repeat(lut[None, :, :], 24, axis=0), 20, 30, 440, 40, "lut")
    x, y = np.meshgrid(np.linspace(-3, 3, 220), np.linspace(-1.2, 1.2, 60))
    d = np.exp(-((x - 1) ** 2 + y**2)) + 0.7 * np.exp(-((x + 1.3) ** 2 + 2 * y**2))
    img = lut[np.clip((d / d.max() * 255).astype(int), 0, 255)]
    sx.image(img, 20, 90, 440, 100, "density")
    sx.text("density_lut(256)", 20, 22, 9, t.soft)

# %% density_colors
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
v = np.linspace(0, 1, 11)
cols = sm.density_colors(v)              # hex colours for values in [0, 1]
with sx.doc("math-theme-density_colors", 480, 140):
    sx.background(t.bg)
    for k, (val, c) in enumerate(zip(v, cols)):
        sx.circle(30 + 42 * k, 60, 16, fill=c, stroke=t.ghost, width=0.6)
        sx.text(f"{val:.1f}", 30 + 42 * k, 98, 9, t.soft, anchor="center")
        sx.text(c, 30 + 42 * k, 114, 6.5, t.soft, anchor="center")
