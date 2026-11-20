import math

from splinx import draw as sx

# (a) A compound path of three strokes trimmed to 50 %: "each" halves every stroke, "sequence" draws the strokes in
# turn as one route. (b) A quarter of a circle's length, its offset turned by 0°, 45°, … : the stretch runs round
# the loop, through the start point in one piece. All drawn with the engine's Trim Path.
INK, DIM, BLUE, ORANGE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#E7E9F4"


def strokes(ox, oy):
    """Three strokes of different lengths: 60, 100 and 140 pt."""
    return [[(ox, oy + 20 * k), (ox + 60 + 40 * k, oy + 20 * k)] for k in range(3)]


with sx.doc("bg-trim-modes", 700, 200):
    s = sx.session()
    sx.text("(a)", 20, 24, 13, INK)
    for j, mode in enumerate(("each", "sequence")):
        ox, oy = 50 + 170 * j, 60
        for seg in strokes(ox, oy):
            sx.poly(seg, stroke=PALE, width=6)
        d = " ".join(f"M{a[0]},{a[1]} L{b[0]},{b[1]}" for a, b in strokes(ox, oy))
        cp = s.ex("path.create", d=d, appearance={"fill": None, "stroke": BLUE, "width": 6})["id"]
        s.ex("effect.apply", effect="path.trim", ids=[cp], params={"end": 50, "mode": mode})
        sx.text(f'mode "{mode}", end 50 %', ox, oy + 76, 11, DIM)
    sx.text("(b)", 390, 24, 13, INK)
    # a circle whose path starts at its right (0°) and runs counter-clockwise on the page
    r = 28
    for k, off in enumerate((0, 90, 180, 315)):
        cx, cy = 420 + 76 * k, 100
        ring = [{"x": round(cx + r * math.cos(math.tau * j / 96), 3), "y": round(cy - r * math.sin(math.tau * j / 96), 3)} for j in range(96)]
        sx.circle(cx, cy, r, fill=None, stroke=PALE, width=6)
        c = s.ex("path.create", anchors=ring, closed=True, appearance={"fill": None, "stroke": ORANGE if off == 315 else BLUE, "width": 6})["id"]
        s.ex("effect.apply", effect="path.trim", ids=[c], params={"end": 25, "offset": off})
        sx.circle(cx + r, cy, 3.2, fill=INK, stroke="#FFFFFF", width=1)
        sx.text(f"offset {off}°", cx, cy + r + 24, 10, DIM, anchor="center")
    sx.text("end 25 %; the dot is where the path starts", 534, 180, 10, DIM, anchor="center")
