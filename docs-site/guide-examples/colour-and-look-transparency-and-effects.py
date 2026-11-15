from splinx import draw as sx

MODES = ["Normal", "Multiply", "Screen", "Overlay", "Difference"]

with sx.doc("colour-and-look-transparency-and-effects", 520, 140):
    s = sx.session()
    for i, mode in enumerate(MODES):
        x = 20 + 100 * i
        s.ex("shape.rectangle", x=x, y=20, width=80, height=50, appearance={"fill": "#3B5BDB", "stroke": None})
        disc = s.ex("shape.ellipse", x=x + 20, y=40, width=60, height=60, appearance={"fill": "#F08C00", "stroke": None})
        s.ex("transparency.set", ids=[disc["id"]], blend=mode)
        sx.text(mode, x + 40, 125, 10, "#55536e", anchor="center")
