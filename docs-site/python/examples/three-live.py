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

# %% plane
from splinx import draw as sx

# flat art turned in space: a label card leaning back, and the same card turned the other way
with sx.doc("three-live-plane", 340, 170):
    card = sx.rect(30, 40, 120, 80, radius=10, fill="#3B5BDB", stroke=None)
    sx.plane(card, turn=(-35, 25, 0))
    sx.plane(sx.star(250, 85, 50, 5, inner=0.45, fill="#E8862A", stroke=None), turn=(0, -55, 0))

# %% material_presets
import math
from splinx import draw as sx

# the preset list, then a few of them on one shape each, named under it
presets = sx.material_presets()
names = [p["id"] for p in presets][:4]
with sx.doc("three-live-material_presets", 460, 110):
    for k, name in enumerate(names):
        ball = [(34 * math.sin(math.pi * i / 24), 34 - 34 * math.cos(math.pi * i / 24)) for i in range(25)]
        sx.revolve(ball, x=60 + 110 * k, y=14, preset=name, segments=48)
        sx.text(name, 60 + 110 * k, 100, 11, "#16143C", anchor="center")

# %% splat_scene
import numpy as np
from splinx import draw as sx

# a small capture written here (a ring of 1,200 soft splats as a .splat file), then seen from two cameras
rng = np.random.default_rng(3)
a = rng.uniform(0, 2 * np.pi, 1200)
rec = np.zeros(a.size, dtype=[("p", "<f4", 3), ("s", "<f4", 3), ("c", "u1", 4), ("q", "u1", 4)])
rec["p"] = np.c_[np.cos(a), rng.normal(0, 0.05, a.size), np.sin(a)]
rec["s"], rec["q"] = 0.05, [255, 128, 128, 128]
rec["c"] = np.where((a < np.pi)[:, None], [59, 91, 219, 230], [232, 134, 42, 230])
rec.tofile("ring.splat")
with sx.doc("three-live-splat_scene", 340, 170):
    sx.splat_scene("ring.splat", 10, 10, 150, 150, camera={"azimuth": 0, "elevation": 20}, crop="none")
    sx.splat_scene("ring.splat", 180, 10, 150, 150, camera={"azimuth": 60, "elevation": 70}, crop="none")

# %% export_3d
from splinx import draw as sx

# a solid written to a glTF file for other 3D applications, in millimetres; the result says what was written
with sx.doc("three-live-export_3d", 300, 170):
    vase = sx.revolve([(0, 0), (20, 0), (16, 14), (34, 60), (30, 110), (0, 110)], x=40, y=20, fill="#E8590C",
                      segments=48, turn=(-15, 0, 0))
    info = sx.export_3d("vase.glb", vase, units="mm")
    sx.text(f"vase.glb: {info['triangles']} triangles", 180, 90, 12, "#16143C", anchor="center")

# %% union
from splinx import draw as sx
from splinx import three

with sx.doc("three-live-union", 260, 170):
    a = sx.extrude(sx.rect(60, 50, 80, 80, fill="#3B5BDB", stroke=None), depth=80)
    b = sx.extrude(sx.rect(110, 40, 80, 80, fill="#E8862A", stroke=None), depth=80)
    three.union(a, b, turn=(-25, 30, 0))    # one live solid, in the backmost one's colour

# %% subtract
from splinx import draw as sx
from splinx import three

with sx.doc("three-live-subtract", 260, 170):
    block = sx.extrude(sx.rect(60, 45, 140, 90, fill="#3B5BDB", stroke=None), depth=60)   # the base: drawn first
    slot = sx.extrude(sx.rect(110, 30, 40, 120, fill="#E8862A", stroke=None), depth=30)   # cut out of it
    three.subtract(block, slot, turn=(-30, 35, 0))

# %% intersect
from splinx import draw as sx
from splinx import three

with sx.doc("three-live-intersect", 260, 170):
    a = sx.extrude(sx.rect(70, 40, 100, 100, fill="#3B5BDB", stroke=None), depth=100)
    b = sx.extrude(sx.poly([(120, 30), (190, 150), (50, 150)], fill="#E8862A", stroke=None), depth=100)
    three.intersect(a, b, turn=(-25, 30, 0))   # only what both fill

# %% expand_wireframes
import numpy as np
from splinx import draw as sx

turn = (-24, 34, 0)
with sx.doc("three-live-expand_wireframes", 440, 176):
    # the same extruded hexagon three times: as a solid, then as its edges in vector (one path per run of edges)
    shapes = [sx.extrude(sx.poly([(70 + 140 * k + 50 * np.cos(a), 85 + 50 * np.sin(a)) for a in np.arange(6) * np.pi / 3],
                                  closed=True, fill="#3B5BDB", stroke=None), depth=60, turn=turn) for k in range(3)]
    sx.expand_wireframes(shapes[1], edges="all", hidden="hide", color="#16143C", width=1)
    sx.expand_wireframes(shapes[2], edges="outline", hidden="dash", color="#16143C", width=1)
    for k, label in enumerate(["the solid", "all edges, hidden left out", "outline, hidden dashed"]):
        sx.text(label, 70 + 140 * k, 164, 10, "#6C6A8E", anchor="center")

# %% detail
from splinx import draw as sx

with sx.doc("three-live-detail", 440, 210):
    ball = sx.inflate(sx.circle(105, 105, 80, fill="#3B5BDB", stroke=None), depth=70, turn=(-20, 0, 0), lights="studio")
    sx.detail(ball, at=(130, 85), rect=(250, 30, 150, 150), zoom=5, stroke="#16143C", label_size=11)
    ball.turn(-20, 24, 0)                     # the region goes with the surface, and the frame with both

# %% Detail
from splinx import draw as sx

with sx.doc("three-live-detail-class", 440, 210):
    ring = sx.revolve(sx.circle(150, 105, 26, fill="#1EAAF3"), offset=34, turn=(-55, 0, 12), segments=44)
    d = ring.detail(rect=(270, 30, 140, 140), zoom=4, shape="circle", look="shaded", stroke="#16143C")
    d.look_at(92, 152, zoom=5)                # another part of it, closer
