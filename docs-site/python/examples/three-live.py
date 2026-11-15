# Examples for splinx.three.live. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% extrude
from splinx import draw as sx

with sx.doc("three-live-extrude", 360, 180):
    sx.extrude(sx.rect(30, 50, 80, 80, fill="#3B5BDB", stroke=None), depth=40, turn=(-20, 30, 0))
    sx.extrude(sx.star(180, 90, 45, 5, fill="#E8862A", stroke=None), depth=25, bevel="round", turn=(-25, -20, 0))
    sx.extrude(sx.circle(290, 90, 38, fill="#6B67EE", stroke=None), depth=60, cap=False, turn=(-35, 25, 0))

# %% revolve
from splinx import draw as sx

# an open profile from the axis out and back: a vase turned like on a lathe
profile = [(0, 0), (30, 0), (38, 30), (24, 70), (20, 95), (30, 120), (0, 120)]
with sx.doc("three-live-revolve", 300, 180):
    sx.revolve(profile, x=60, y=30, fill="#3B5BDB", segments=64, turn=(-15, 0, 0))
    sx.revolve(profile, angle=270, x=180, y=30, fill="#E8862A", segments=64, turn=(-15, 30, 0))   # cut open

# %% inflate
from splinx import draw as sx

with sx.doc("three-live-inflate", 320, 170):
    sx.inflate(sx.star(80, 85, 60, 5, inner=0.5, fill="#E8862A", stroke=None), depth=25, turn=(-20, 25, 0))
    sx.inflate(sx.rect(180, 35, 110, 100, radius=30, fill="#3B5BDB", stroke=None), depth=30, turn=(-25, -25, 0))

# %% model
import numpy as np
from splinx import draw as sx

# a torus mesh made with numpy, placed as a 3D model fitted in a box
u, v = np.meshgrid(np.linspace(0, 2 * np.pi, 40, endpoint=False), np.linspace(0, 2 * np.pi, 20, endpoint=False))
V = np.c_[((1 + 0.4 * np.cos(v)) * np.cos(u)).ravel(), ((1 + 0.4 * np.cos(v)) * np.sin(u)).ravel(), (0.4 * np.sin(v)).ravel()]
idx = np.arange(800).reshape(20, 40)
a, b, c, d = idx, np.roll(idx, -1, 1), np.roll(np.roll(idx, -1, 1), -1, 0), np.roll(idx, -1, 0)
F = np.r_[np.c_[a.ravel(), b.ravel(), c.ravel()], np.c_[a.ravel(), c.ravel(), d.ravel()]]

with sx.doc("three-live-model", 300, 200):
    sx.model((V, F), 20, 20, 260, 160, fill="#6B67EE", turn=(-55, 0, 20))

# %% solids
import numpy as np
from splinx import draw as sx

a = np.linspace(0, np.pi, 24)
half_circle = np.c_[30 * np.sin(a), 30 - 30 * np.cos(a)]       # revolved: a ball
with sx.doc("three-live-solids", 260, 180):
    box = sx.extrude(sx.rect(40, 60, 90, 90, fill="#3B5BDB", stroke=None), depth=90, material="plastic")
    ball = sx.revolve(half_circle, x=150, y=90, fill="#E8862A", material="metal", segments=48)
    # one scene: shared camera and light, ray traced at a low sample count
    sx.solids(box, ball, turn=(-20, 25, 0), render="raytraced", samples=16, denoise=True)

# %% Solid
from splinx import draw as sx

with sx.doc("three-live-solid", 320, 170):
    s = sx.extrude(sx.rect(40, 40, 90, 90, fill="#3B5BDB", stroke=None), depth=50)   # a Solid
    t = sx.extrude(sx.rect(190, 40, 90, 90, fill="#3B5BDB", stroke=None), depth=50)
    t.set(bevel="classic", bevel_width=8, depth=25)   # change options later
    t.turn(-25, 35)                                           # and the rotation
    sx.text("as drawn", 85, 160, 9, "#6C6A8E", anchor="center")
    sx.text("after .set() and .turn()", 235, 160, 9, "#6C6A8E", anchor="center")

# %% checker
from splinx import draw as sx

with sx.doc("three-live-checker", 300, 180):
    sx.extrude(sx.rect(30, 40, 100, 100, fill="#FFFFFF", stroke=None), depth=60, turn=(-25, 35, 0),
               maps=[sx.checker(12, colors=("#16143C", "#FFFFFF"))])
    sx.inflate(sx.circle(220, 90, 55, fill="#FFFFFF", stroke=None), depth=30, turn=(-20, -20, 0),
               maps=[sx.checker(10, colors=("#3B5BDB", "#FFFFFF"))])

# %% decal
import numpy as np
from splinx import draw as sx

a = np.radians(90 + 36 * np.arange(10))
r = np.where(np.arange(10) % 2, 12, 30)
star = np.c_[r * np.cos(a), -r * np.sin(a)]                     # points about their own centre
label = sx.decal([(star, "#E8862A"), ("M-40,40 L40,40 L40,46 L-40,46 Z", "#16143C")], island="front")

with sx.doc("three-live-decal", 220, 200):
    sx.extrude(sx.rect(40, 40, 140, 120, fill="#DDEFFA", stroke=None), depth=50, turn=(-20, 30, 0), maps=[label])

# %% obj_text
from splinx import draw as sx

V = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)]
F = [(0, 2, 1), (0, 1, 3), (0, 3, 2), (1, 2, 3)]
obj = sx.obj_text(V, F, colors=[(59, 91, 219), (232, 134, 42), (107, 103, 238), (22, 20, 60)])

with sx.doc("three-live-obj-text", 420, 190):
    sx.code(obj, 10, 10, 9, language="plain")                   # the Wavefront OBJ text
    sx.model(obj.encode(), 270, 30, 140, 130, turn=(-60, 0, 30))  # and the same mesh placed from it
