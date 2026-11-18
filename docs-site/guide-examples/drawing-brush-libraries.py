from splinx import draw as sx

INK, DIM = "#16143C", "#6B6F86"


def stroke_path(s, pts, brush, library, color=INK):
    p = s.ex("path.create", anchors=[{"x": x, "y": y} for x, y in pts], appearance={"fill": None, "stroke": color, "width": 1})
    s.ex("select.set", ids=[p["id"]])
    s.ex("brush.addFromLibrary", library=library, name=brush, apply=True)   # click in Window › Brush Libraries
    return p["id"]


with sx.doc("drawing-brush-libraries", 520, 210):
    s = sx.session()
    # a spring between two blocks
    sx.rect(20, 22, 22, 36, fill="#DDE6FF", stroke=INK, width=1)
    sx.rect(198, 22, 22, 36, fill="#DDE6FF", stroke=INK, width=1)
    stroke_path(s, [(42, 40), (198, 40)], "Spring", "science-lines")
    sx.text("Spring", 120, 80, 10, DIM, anchor="center")
    stroke_path(s, [(20, 112), (220, 112)], "Wave", "science-lines", "#3B5BDB")
    sx.text("Wave", 120, 140, 10, DIM, anchor="center")
    stroke_path(s, [(20, 170), (220, 170)], "Hatched Surface", "science-lines")
    sx.text("Hatched Surface", 120, 198, 10, DIM, anchor="center")
    for k, (name, label) in enumerate([("Arrow, Solid Head", "Arrow, Solid Head"), ("Arrow, Open Head", "Arrow, Open Head"),
                                       ("Harpoon", "Harpoon"), ("Arrow, Bar Ends", "Arrow, Bar Ends")]):
        y = 34 + 46 * k
        stroke_path(s, [(290, y), (480, y)], name, "arrows", "#E8590C" if k == 0 else INK)
        sx.text(label, 385, y + 22, 10, DIM, anchor="center")
    s.ex("select.none")
