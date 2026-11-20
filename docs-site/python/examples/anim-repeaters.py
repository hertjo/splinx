# Examples for splinx.anim.repeaters. Each cell starts with "# %% <name>" and runs on its own; the figure it writes
# is shown.

# %% radial
from splinx import draw as sx
from splinx.anim import repeaters

# a petal repeated twelve times round a centre below it
with sx.doc("repeaters-radial", 240, 200):
    petal = sx.session().ex("shape.ellipse", x=113, y=18, width=14, height=44, appearance={"fill": "#3B5BDB", "stroke": None})["id"]
    print(repeaters.radial(petal, 12, radius=58))

# %% grid
from splinx import draw as sx
from splinx.anim import repeaters

# a dot repeated in four rows of six
with sx.doc("repeaters-grid", 240, 160):
    dot = sx.circle(40, 35, 9, fill="#E8590C", stroke=None)
    repeaters.grid(dot, rows=4, cols=6, h_spacing=14, v_spacing=12)

# %% step
from splinx import draw as sx
from splinx.anim import repeaters

# each copy the one before moved 30 pt right, turned 30° clockwise and scaled 0.9: a spiral
with sx.doc("repeaters-step", 240, 200):
    sq = sx.rect(92, 44, 18, 18, radius=3, fill="#3B5BDB", stroke=None)
    repeaters.step(sq, copies=18, dx=30, rotate=-30, scale=0.9)

# %% options
from splinx import draw as sx
from splinx.anim import repeaters

# a ring of dots fading round from full to 15 %
with sx.doc("repeaters-options", 200, 200):
    dot = sx.circle(100, 40, 10, fill="#3B5BDB", stroke=None)
    ring = repeaters.radial(dot, 10, radius=60)
    repeaters.options(ring, end_opacity=15)

# %% key
from splinx import draw as sx
from splinx.anim import frames, keys, repeaters

# a spiral that grows copy by copy over two seconds, each new copy fading in, then holds
with sx.doc("repeaters-key", 240, 200):
    sq = sx.rect(92, 44, 18, 18, radius=3, fill="#3B5BDB", stroke=None)
    trail = repeaters.step(sq, copies=18, dx=30, rotate=-30, scale=0.9)
    repeaters.key(trail, "copies", 0, 0, ease="linear")
    repeaters.key(trail, "copies", 2, 18)
    keys.settings(duration=3, loop=True)
    print(frames.export("grow.mp4", scale=2))

# %% expression
from splinx import draw as sx
from splinx.anim import frames, keys, repeaters

# a loader: the faded ring's offset hops one place every eighth of a second
with sx.doc("repeaters-expression", 160, 160):
    dot = sx.circle(80, 32, 9, fill="#3B5BDB", stroke=None)
    ring = repeaters.radial(dot, 8, radius=48)
    repeaters.options(ring, end_opacity=12)
    repeaters.expression(ring, "offset", "floor(t * 8)")
    keys.settings(duration=2, loop=True)
    print(frames.export("loader.mp4", scale=2))

# %% NAMES
from splinx.anim import repeaters

print(repeaters.NAMES["step"])
