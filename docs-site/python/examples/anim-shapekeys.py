# Examples for splinx.anim.shapekeys. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% key
from splinx import draw as sx
from splinx.anim import frames, keys, shapekeys

STAR = "M160 22 L180 68 L230 72 L192 104 L204 154 L160 128 L116 154 L128 104 L90 72 L140 68 Z"

with sx.doc("shapekeys-key", 320, 180):
    blob = sx.circle(160, 92, 58, fill="#3B5BDB", stroke=None)
    shapekeys.key(blob, 0)                      # the circle as drawn
    shapekeys.key(blob, 1.2, STAR)              # a star at 1.2 s
    shapekeys.key(blob, 2.4)                    # and the circle again
    keys.settings(duration=2.4, loop=True)
    print(frames.export("shapekeys-key.mp4", end=2.4, scale=2))

# %% mask_key
from splinx import draw as sx
from splinx.anim import frames, shapekeys

with sx.doc("shapekeys-mask", 320, 180):
    s = sx.session()
    card = sx.rect(40, 40, 240, 100, radius=12, fill="#E8590C", stroke=None)
    strip = sx.rect(40, 40, 6, 100, fill="#FFFFFF", stroke=None)            # the mask: white shows the card
    s.ex("transparency.makeOpacityMask", ids=[card.id, strip.id])
    shapekeys.mask_key(card, 0)                                             # the strip…
    shapekeys.mask_key(card, 1.5, "M40 40 H280 V140 H40 Z")                 # …grown over the whole card: a wipe
    print(frames.export("shapekeys-mask.mp4", end=2.0, scale=2))

# %% morph_to
from splinx import draw as sx
from splinx.anim import frames, shapekeys

with sx.doc("shapekeys-morph-to", 320, 180):
    square = sx.rect(50, 50, 80, 80, fill="#3B5BDB", stroke=None)
    ring = sx.circle(230, 90, 50, fill="#3B5BDB", stroke=None)           # drawn only to give the shape
    shapekeys.morph_to(square, ring, 0, 1.5)                               # ring deleted afterwards
    print(frames.export("shapekeys-morph-to.mp4", end=2.0, scale=2))

# %% options
import math

from splinx import draw as sx
from splinx.anim import frames, shapekeys

# the same arrow keyed again turned 150°: linear in-betweens shrink it through its centre (left), rigid ones turn it
ARROW = [(-34, -6), (34, -6), (34, -15), (62, 0), (34, 15), (34, 6), (-34, 6)]


def arrow_d(cx, cy, turn):
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    return "M" + " L".join(f"{cx + c * x - s * y:.2f} {cy + s * x + c * y:.2f}" for x, y in ARROW) + " Z"


with sx.doc("shapekeys-options", 360, 180):
    for cx, linear in ((95, True), (265, False)):
        arrow = sx.poly([(cx + x, 90 + y) for x, y in ARROW], closed=True, fill="#3B5BDB", stroke=None)
        shapekeys.key(arrow, 0)
        shapekeys.key(arrow, 1.5, arrow_d(cx, 90, -150))
        shapekeys.options(arrow, linear=linear, bend=100, first_vertex=True, spacing=0)
        sx.text("linear" if linear else "rigid", cx, 170, 11, "#6C6A8E", anchor="center")
    print(frames.export("shapekeys-options.mp4", end=2.0, scale=2))

# %% match  [no picture]
from splinx import draw as sx
from splinx.anim import shapekeys

sx.session().ex("file.new", width=200, height=200)
square, triangle = "M0 0 H40 V40 H0 Z", "M100 40 L120 0 L140 40 Z"
good = shapekeys.match(square, triangle, spacing=0)
as_drawn = shapekeys.match(square, triangle, spacing=0, first_vertex=True)
print(good["anchors"], good["crossings"], as_drawn["crossings"])   # 4 anchors each; crossings of each matching
