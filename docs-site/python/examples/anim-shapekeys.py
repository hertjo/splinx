# Examples for splinx.anim.shapekeys. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% key
import re

from splinx import draw as sx
from splinx.anim import keys, shapekeys

DIM, BLUE, ORANGE = "#6B6F86", "#4757D6", "#C4701F"
STAR = "M60 4 L72 40 L112 42 L80 64 L92 102 L60 80 L28 102 L40 64 L8 42 L48 40 Z"


def moved(d, k, dx, dy):
    """SVG path data (absolute, as the engine writes it) scaled by k and moved by (dx, dy)."""
    out, xy = [], 0
    for tok in re.findall(r"[A-Za-z]|-?\d*\.?\d+(?:e-?\d+)?", d):
        if tok.isalpha():
            out.append(tok)
            continue
        out.append(f"{float(tok) * k + (dy if xy else dx):.2f}")
        xy ^= 1
    return " ".join(out)


with sx.doc("shapekeys-key", 440, 140):
    blob = sx.circle(60, 56, 46, fill=BLUE, stroke=None)
    shapekeys.key(blob, 0, ease="linear")              # the circle as drawn
    shapekeys.key(blob, 2, STAR)                       # a star at 2 s
    print(len(keys.listing(blob)["tracks"][0]["keys"]))

    # what it does: the outline the engine draws at five times, a key at each end
    shots = [(t, keys.value_at(blob, "path", t)) for t in (0, 0.5, 1, 1.5, 2)]
    sx.session().ex("edit.clear", ids=[blob.id])
    for i, (t, d) in enumerate(shots):
        x0 = 20 + 84 * i
        sx.session().ex("path.create", d=moved(d, 0.62, x0, 14),
                        appearance=sx._look(fill=ORANGE if t in (0, 2) else BLUE, stroke=None))
        sx.text(f"t = {t:g} s" + (" (key)" if t in (0, 2) else ""), x0 + 37, 120, 9, ORANGE if t in (0, 2) else DIM,
                anchor="center")

# %% mask_key
import re

from splinx import draw as sx
from splinx.anim import keys, shapekeys

DIM, ORANGE, HAIR = "#6B6F86", "#C4701F", "#C9CCDA"


def moved(d, dx):
    """SVG path data (absolute) moved right by dx."""
    out, xy = [], 0
    for tok in re.findall(r"[A-Za-z]|-?\d*\.?\d+(?:e-?\d+)?", d):
        if tok.isalpha():
            out.append(tok)
            continue
        out.append(f"{float(tok) + (0 if xy else dx):.2f}")
        xy ^= 1
    return " ".join(out)


with sx.doc("shapekeys-mask", 440, 110):
    s = sx.session()
    card = sx.rect(14, 18, 96, 60, radius=6, fill=ORANGE, stroke=None)
    strip = sx.rect(14, 18, 4, 60, fill="#FFFFFF", stroke=None)           # the mask: white shows the card
    s.ex("transparency.makeOpacityMask", ids=[card.id, strip.id])
    shapekeys.mask_key(card, 0)                                           # the thin strip…
    shapekeys.mask_key(card, 1.5, "M14 18 H110 V78 H14 Z")                # …grown over the whole card: a wipe
    print(keys.value_at(card, "maskPath", 0.75))

    # what it does: the card at four times, each masked by the mask's outline the engine computes then
    shots = [(t, keys.value_at(card, "maskPath", t)) for t in (0, 0.5, 1, 1.5)]
    s.ex("edit.clear", ids=[card.id])
    for i, (t, d) in enumerate(shots):
        dx = 106 * i
        sx.rect(14 + dx, 18, 96, 60, radius=6, fill=None, stroke=HAIR, width=0.6)
        c = sx.rect(14 + dx, 18, 96, 60, radius=6, fill=ORANGE, stroke=None)
        m = s.ex("path.create", d=moved(d, dx), appearance=sx._look(fill="#FFFFFF", stroke=None))["id"]
        s.ex("transparency.makeOpacityMask", ids=[c.id, m])
        sx.text(f"t = {t:g} s", 62 + dx, 96, 9, DIM, anchor="center")

# %% morph_to
from splinx import draw as sx
from splinx.anim import keys, shapekeys

DIM, BLUE, ORANGE, HAIR = "#6B6F86", "#4757D6", "#C4701F", "#C9CCDA"
with sx.doc("shapekeys-morph-to", 440, 130):
    square = sx.rect(24, 24, 60, 60, fill=None, stroke=BLUE, width=1.6)
    ring = sx.circle(380, 54, 34, fill=ORANGE, stroke=None)            # drawn only to give the shape
    print(shapekeys.morph_to(square, ring, 0, 1.5, ease="linear"))    # ring deleted afterwards

    # what it does: the square moving into the ring's outline, where the ring was drawn
    for t in (0.25, 0.5, 0.75, 1, 1.25):
        sx.session().ex("path.create", d=keys.value_at(square, "path", t),
                        appearance=sx._look(fill=None, stroke=HAIR, width=1))
    sx.session().ex("path.create", d=keys.value_at(square, "path", 1.5),
                    appearance=sx._look(fill=None, stroke=ORANGE, width=1.6, dash=[4, 3]))
    sx.text("the square at 0 s", 54, 108, 9, BLUE, anchor="center")
    sx.text("every 0.25 s", 220, 108, 9, DIM, anchor="center")
    sx.text("the ring's outline at 1.5 s", 380, 108, 9, ORANGE, anchor="center")

# %% options
import math

from splinx import draw as sx
from splinx.anim import keys, shapekeys

DIM, BLUE, ORANGE, HAIR = "#6B6F86", "#4757D6", "#C4701F", "#C9CCDA"
ARROW = [(-34, -6), (34, -6), (34, -15), (62, 0), (34, 15), (34, 6), (-34, 6)]


def arrow_d(cx, cy, turn):
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    return "M" + " L".join(f"{cx + c * x - s * y:.2f} {cy + s * x + c * y:.2f}" for x, y in ARROW) + " Z"


with sx.doc("shapekeys-options", 440, 180):
    for cx, linear in ((110, True), (330, False)):
        arrow = sx.poly([(cx + x, 86 + y) for x, y in ARROW], closed=True, fill=None, stroke=BLUE, width=1.4)
        shapekeys.key(arrow, 0, ease="linear")
        shapekeys.key(arrow, 1.5, arrow_d(cx, 86, -150))
        print(shapekeys.options(arrow, linear=linear, bend=100, first_vertex=True, spacing=0))
        # what it does: the in-betweens a third and two thirds of the way, and the second key
        for t in (0.5, 1.0):
            sx.session().ex("path.create", d=keys.value_at(arrow, "path", t),
                            appearance=sx._look(fill=None, stroke=HAIR, width=1))
        sx.session().ex("path.create", d=keys.value_at(arrow, "path", 1.5),
                        appearance=sx._look(fill=None, stroke=ORANGE, width=1.4))
        sx.text("linear=True" if linear else "linear=False, bend=100", cx, 166, 9.5, DIM, anchor="center")

# %% match
import re

from splinx import draw as sx
from splinx.anim import shapekeys

INK, DIM, BLUE, ORANGE, HAIR = "#16143C", "#6B6F86", "#4757D6", "#C4701F", "#C9CCDA"


def anchors(d):
    """The anchors of SVG path data of straight segments (M/L … Z)."""
    nums = [float(v) for v in re.findall(r"-?\d*\.?\d+(?:e-?\d+)?", d)]
    return list(zip(nums[::2], nums[1::2]))


with sx.doc("shapekeys-match", 440, 170):
    square = "M0 0 H70 V70 H0 Z"
    triangle = "M0 100 L35 30 L70 100 Z"                   # lower down, so the lines between them separate
    for dx, first in ((20, False), (240, True)):
        m = shapekeys.match(square, triangle, spacing=0, first_vertex=first)
        print(m["anchors"], m["crossings"])
        a, b = anchors(m["from"]), anchors(m["to"])
        # what it does: both outlines with matching anchors, a line from each anchor to its partner
        for (x0, y0), (x1, y1) in zip(a, b):
            sx.line(x0 + dx, y0 + 16, x1 + dx + 110, y1 + 16, stroke=HAIR, width=0.8)
        sx.poly([(x + dx, y + 16) for x, y in a], closed=True, fill=None, stroke=BLUE, width=1.4)
        sx.poly([(x + dx + 110, y + 16) for x, y in b], closed=True, fill=None, stroke=ORANGE, width=1.4)
        sx.circle(a[0][0] + dx, a[0][1] + 16, 2.6, fill=INK, stroke=None)
        sx.circle(b[0][0] + dx + 110, b[0][1] + 16, 2.6, fill=INK, stroke=None)
        label = "first_vertex=True" if first else "searched (the default)"
        n = m["crossings"]
        sx.text(f"{label}: {n} crossing{'' if n == 1 else 's'}", dx + 90, 150, 9.5, DIM, anchor="center")
