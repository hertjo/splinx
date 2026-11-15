from splinx import draw as sx

INK, FILL = "#1f2a5c", "#c9d4f6"
look = {"fill": FILL, "stroke": INK, "width": 1.2}
line = {"fill": None, "stroke": INK, "width": 1.5}

with sx.doc("drawing-shapes", 560, 250):
    s = sx.session()
    # top row: closed shapes, each in a 120 pt cell
    s.ex("shape.rectangle", x=25, y=25, width=90, height=70, radius=12, appearance=look)
    s.ex("shape.ellipse", x=155, y=25, width=90, height=70, appearance=look)
    s.ex("shape.polygon", cx=330, cy=60, radius=40, sides=6, appearance=look)
    s.ex("shape.star", cx=470, cy=62, radius1=42, radius2=18, points=5, appearance=look)
    # bottom row: open paths and grids
    s.ex("shape.arc", x1=25, y1=210, x2=115, y2=140, appearance=line)
    s.ex("shape.spiral", cx=200, cy=175, radius=38, decay=80, segments=10, appearance=line)
    s.ex("shape.rectangularGrid", x=290, y=140, width=80, height=70, rows=4, columns=4, appearance=line)
    s.ex("shape.polarGrid", x=430, y=140, width=80, height=70, concentric=3, radial=6, appearance=line)
    for x, name in [(70, "rectangle"), (200, "ellipse"), (330, "polygon"), (470, "star")]:
        sx.text(name, x, 115, 10, "#55536e", anchor="center")
    for x, name in [(70, "arc"), (200, "spiral"), (330, "rectangular grid"), (470, "polar grid")]:
        sx.text(name, x, 234, 10, "#55536e", anchor="center")
