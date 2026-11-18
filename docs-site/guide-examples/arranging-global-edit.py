import math

from splinx import draw as sx

INK, BLUE, DIM = "#16143C", "#3B5BDB", "#6B6F86"
DART = [(0, 0), (-26, -10), (-18, 0), (-26, 10)]          # an arrowhead, its tip at the origin
COPIES = [(0, 1.0), (35, 0.8), (-60, 1.3)]                # (rotation in degrees, scale) of each copy


def place(pts, x, y, angle, k):
    c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    return [{"x": x + k * (c * px - s * py), "y": y + k * (s * px + c * py)} for px, py in pts]


def arrows(s, x0):
    ids = []
    for i, (a, k) in enumerate(COPIES):
        ids.append(s.ex("path.create", anchors=place(DART, x0 + 60 + 70 * i, 70, a, k), closed=True,
                        appearance={"fill": BLUE if i == 0 else INK, "stroke": None})["id"])
    return ids


with sx.doc("arranging-global-edit", 520, 150):
    s = sx.session()
    # After: start Global Edit on the first arrowhead and move its tip; the other two follow.
    right = arrows(s, 260)
    s.ex("select.set", ids=[right[0]])
    s.ex("select.globalEdit")                                     # Select › Start Global Edit
    s.ex("path.setAnchors", id=right[0], subpaths=[{"anchors": place([(14, 0), (-26, -7), (-18, 0), (-26, 7)], 320, 70, 0, 1.0),
                                                     "closed": True}])
    s.ex("select.globalEdit", on=False)                           # Select › Stop Global Edit
    # Before: the same three copies, unedited.
    arrows(s, 0)
    s.ex("select.none")
    sx.text("before", 130, 132, 10, DIM, anchor="center")
    sx.text("after editing the blue one", 390, 132, 10, DIM, anchor="center")
