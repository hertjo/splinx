from splinx import draw as sx

INK, DIM = "#16143C", "#6B6F86"
# A house sketched as separate lines that stop about 4 pt short of each other.
HOUSE = [((0, 60), (96, 60)), ((100, 56), (100, 4)), ((100, 0), (54, -38)), ((46, -38), (0, -4)), ((0, 0), (0, 56)),
         ((4, 0), (96, 0))]


def house(s, ox, oy, gaps):
    ids = []
    for (ax, ay), (bx, by) in HOUSE:
        ids.append(s.ex("path.create", anchors=[{"x": ox + ax, "y": oy + ay}, {"x": ox + bx, "y": oy + by}],
                        appearance={"fill": None, "stroke": INK, "width": 1.4})["id"])
    s.ex("select.set", ids=ids)
    g = s.ex("livePaint.make", gapDetection=gaps)            # Object › Live Paint › Make, then Gap Options
    if g["faces"]:                                             # without detection the lines enclose nothing
        # click the roof and the walls with the Live Paint Bucket
        s.ex("livePaint.fill", group=g["id"], point=[ox + 50, oy - 14], color="#E8590C")
        s.ex("livePaint.fill", group=g["id"], point=[ox + 50, oy + 30], color="#DDE6FF")


with sx.doc("drawing-live-paint-gaps", 400, 190):
    s = sx.session()
    for ox, gaps, label in [(50, False, "no gap detection"), (250, "medium", "Medium Gaps (6 pt)")]:
        house(s, ox, 70, gaps)
        sx.text(label, ox + 50, 172, 10, DIM, anchor="center")
    s.ex("select.none")
