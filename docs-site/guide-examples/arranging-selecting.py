from splinx import draw as sx

BLUE, ORANGE = "#3B5BDB", "#E8590C"

with sx.doc("arranging-selecting", 460, 130):
    s = sx.session()
    ids = []
    for i in range(7):
        c = BLUE if i % 3 != 1 else ORANGE
        ids.append(s.ex("shape.ellipse", x=20 + 62 * i, y=30, width=50, height=50,
                        appearance={"fill": c, "stroke": None})["id"])
    s.ex("select.set", ids=[ids[0]])                 # one blue disc …
    s.ex("select.same.fillColor")                    # … and every object with the same fill
    s.ex("paint.setStroke", color="#1f2a5c")         # mark the selection with a stroke
    s.ex("stroke.set", weight=3)
    sx.text("Select › Same › Fill Color, then a stroke on the selection", 230, 112, 10, "#55536e", anchor="center")
