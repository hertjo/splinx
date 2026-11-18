# lint-ok: the glyph boxes, the lines through the label and the circle by the label are the subject of the figure
import numpy as np
from splinx import draw as sx

# (a) A text object's glyph area: the ink boxes of its glyphs, read from the engine's own text layout (Create
# Outlines of a twin). Two lines run through the label's box; View › Check Layout (sx.check_layout) reports the one
# that meets a glyph and passes the one that only crosses the box. (b) A label beside a circle: by bounding boxes it
# lies 30 % over the shape; by the circle itself, none of it does, and the check passes it.
INK, DIM, BLUE, ORANGE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#EEF1FB"
SIZE = 40


def area_in_circle(box, c, r, n=720):
    """The area of box ∩ disc, by clipping the disc's polygon (n sides) to the box (Sutherland–Hodgman)."""
    t = np.linspace(0, 2 * np.pi, n, endpoint=False)
    P = [(c[0] + r * np.cos(a), c[1] + r * np.sin(a)) for a in t]
    x0, y0, x1, y1 = box
    for inside, cut in [(lambda p: p[0] >= x0, lambda p, q: (x0, p[1] + (q[1] - p[1]) * (x0 - p[0]) / (q[0] - p[0]))),
                        (lambda p: p[0] <= x1, lambda p, q: (x1, p[1] + (q[1] - p[1]) * (x1 - p[0]) / (q[0] - p[0]))),
                        (lambda p: p[1] >= y0, lambda p, q: (p[0] + (q[0] - p[0]) * (y0 - p[1]) / (q[1] - p[1]), y0)),
                        (lambda p: p[1] <= y1, lambda p, q: (p[0] + (q[0] - p[0]) * (y1 - p[1]) / (q[1] - p[1]), y1))]:
        out = []
        for i, q in enumerate(P):
            p = P[i - 1]
            if inside(q):
                if not inside(p):
                    out.append(cut(p, q))
                out.append(q)
            elif inside(p):
                out.append(cut(p, q))
        P = out
        if not P:
            return 0.0
    x, y = np.array(P).T
    return 0.5 * abs(np.dot(x, np.roll(y, 1)) - np.dot(y, np.roll(x, 1)))


with sx.doc("bg-check-glyph-area", 660, 250):
    s = sx.session()
    text = lambda t, x, y, size: s.ex("text.create", x=x, y=y, text=t, size=size, color=INK)["id"]
    path = lambda pts: s.ex("path.create", anchors=[{"x": x, "y": y} for x, y in pts],
                            appearance={"fill": None, "stroke": INK, "width": 1.4})["id"]

    def glyph_boxes(t, x, y, size):
        """The ink boxes of the glyphs of text t set at (x, y): Create Outlines of a twin, measured, removed."""
        twin = text(t, x, y, size)
        s.ex("select.set", ids=[twin])
        group = s.ex("type.createOutlines")["ids"][0]
        out = [(c["bounds"]["x"], c["bounds"]["y"], c["bounds"]["x"] + c["bounds"]["width"],
                c["bounds"]["y"] + c["bounds"]["height"]) for c in s.ex("document.node", id=group, summary=True)["children"]]
        s.ex("edit.clear", ids=[group])
        return sorted(out)  # left to right (the outlines come topmost first)

    def union(bs):
        return (min(b[0] for b in bs), min(b[1] for b in bs), max(b[2] for b in bs), max(b[3] for b in bs))

    # (a) the glyph area of "Iowa"
    X, B = 70, 120
    label = text("Iowa", X, B, SIZE)
    glyphs = glyph_boxes("Iowa", X, B, SIZE)
    box = union(glyphs)
    # a line into the box between the capital's top and the lower-case letters' tops; one down through the w
    y = (box[1] + min(g[1] for g in glyphs[1:])) / 2
    gap = (glyphs[0][2] + glyphs[1][0]) / 2
    passing = path([(box[2] + 40, y), (gap, y)])
    w = glyphs[2]
    hitting = path([((w[0] + w[2]) / 2 - 6, box[1] - 26), ((w[0] + w[2]) / 2 + 6, box[3] + 26)])
    found = {i for issue in sx.check_layout(ids=[label]) for i in issue["ids"]}
    for lid in (passing, hitting):
        s.ex("paint.setStroke", ids=[lid], color=ORANGE if lid in found else DIM)
    sx.rect(box[0], box[1], box[2] - box[0], box[3] - box[1], fill=None, stroke=DIM, width=0.6, dash=[3, 2])
    for g in glyphs:
        sx.rect(g[0], g[1], g[2] - g[0], g[3] - g[1], fill=None, stroke=BLUE, width=0.8)
    sx.text("reported" if hitting in found else "passes", (w[0] + w[2]) / 2 + 6, box[3] + 46, 13,
            ORANGE if hitting in found else DIM, anchor="center")
    sx.text("reported" if passing in found else "passes", box[2] + 46, y + 4.5, 13,
            ORANGE if passing in found else DIM)
    sx.text("(a)", 30, 30, 13, DIM)

    # (b) a label beside a circle: its ink box's bottom-right corner just off the circle, inside the circle's box
    C, R = (480.0, 150.0), 56.0
    s.ex("shape.ellipse", x=C[0] - R, y=C[1] - R, width=2 * R, height=2 * R, appearance={"fill": PALE, "stroke": None})
    m = union(glyph_boxes("Node", 0, 0, 18))
    corner = (C[0] - R * np.cos(np.pi / 4) - 4, C[1] - R * np.sin(np.pi / 4) - 4)
    x, base = corner[0] - m[2], corner[1] - m[3]
    near = text("Node", x, base, 18)
    lb = union(glyph_boxes("Node", x, base, 18))
    covered = [i for i in sx.check_layout(ids=[near]) if i["kind"] == "covered"]
    cb = (C[0] - R, C[1] - R, C[0] + R, C[1] + R)
    ix, iy = min(lb[2], cb[2]) - max(lb[0], cb[0]), min(lb[3], cb[3]) - max(lb[1], cb[1])
    area = (lb[2] - lb[0]) * (lb[3] - lb[1])
    phi_box = max(ix, 0) * max(iy, 0) / area
    phi = area_in_circle(lb, C, R) / area
    sx.rect(cb[0], cb[1], 2 * R, 2 * R, fill=None, stroke=DIM, width=0.6, dash=[3, 2])
    sx.rect(lb[0], lb[1], lb[2] - lb[0], lb[3] - lb[1], fill=None, stroke=BLUE, width=0.8)
    sx.tex(rf"$\phi_\mathrm{{box}} = {phi_box:.2f}$", 560, 70, 13, DIM)
    sx.tex(rf"$\phi = {phi:.2f}$", 560, 92, 13, ORANGE if covered else INK)
    sx.text("reported" if covered else "passes", 560, 114, 13, ORANGE if covered else DIM)
    sx.text("(b)", 360, 30, 13, DIM)
