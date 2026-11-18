from splinx import draw as sx

INK, DIM = "#16143C", "#6B6F86"

with sx.doc("drawing-symbol-libraries", 400, 220):
    s = sx.session()
    s.ex("symbol.addFromLibrary", library="Circuit Elements",
         names=["Battery", "Resistor", "Lamp", "Switch", "Ground"])               # Window › Symbol Libraries
    wire = {"fill": None, "stroke": INK, "width": 1}
    for a, b in [((60, 40), (120, 40)), ((160, 40), (210, 40)), ((250, 40), (300, 40)), ((300, 40), (300, 80)),
                 ((300, 120), (300, 160)), ((300, 160), (60, 160)), ((60, 160), (60, 120)), ((60, 80), (60, 40))]:
        s.ex("path.create", anchors=[{"x": a[0], "y": a[1]}, {"x": b[0], "y": b[1]}], appearance=wire)
    s.ex("symbol.place", name="Resistor", x=140, y=40)
    s.ex("symbol.place", name="Lamp", x=230, y=40)
    # vertical ones: placed on their lead line, then turned a quarter about it
    bat = s.ex("symbol.place", name="Battery", x=60, y=100)["id"]
    s.ex("select.set", ids=[bat])
    s.ex("object.rotate", angle=90, origin=[60, 100])
    sw = s.ex("symbol.place", name="Switch", x=300, y=97.15)["id"]
    s.ex("select.set", ids=[sw])
    s.ex("object.rotate", angle=-90, origin=[300, 100])
    s.ex("symbol.place", name="Ground", x=180, y=168)
    s.ex("select.none")
    sx.text("R", 140, 26, 11, INK, anchor="center")
    sx.text("L", 230, 22, 11, INK, anchor="center")
    sx.text("V", 36, 104, 11, INK, anchor="center")
    sx.text("S", 322, 104, 11, INK, anchor="center")
    sx.text("Circuit Elements: Battery, Resistor, Lamp, Switch, Ground", 180, 206, 10, DIM, anchor="center")
