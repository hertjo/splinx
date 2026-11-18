from splinx import draw as sx

# What View > Snap to Glyph snaps to, read from the layout (text.glyphGuides): the five heights of a line of type,
# across the line, and the ink box of every glyph (dashed). Its corners and edges are targets as well.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

with sx.doc("bg-glyph-guides", 560, 200):
    s = sx.session()
    t = s.ex("text.create", x=40, y=125, text="Hxgdy", size=96, appearance={"fill": "#C9D1F5", "stroke": None})["id"]
    g = s.ex("text.glyphGuides", id=t)
    line = g["lines"][0]
    x1 = line["x1"] + 24
    for key, name, colour in (("ascender", "ascender", DIM), ("capHeight", "cap height", BLUE), ("xHeight", "x-height", BLUE),
                              ("baseline", "baseline", ORANGE), ("descender", "descender", DIM)):
        y = line[key]
        sx.line((line["x0"] - 16, y), (x1, y), stroke=colour, width=1.0)
        sx.text(name, x1 + 8, y + 4, 11, colour)
    for gl in g["glyphs"]:
        sx.rect(gl["x"], gl["y"], gl["width"], gl["height"], fill=None, stroke=INK, width=0.6, dash=[2, 2])
