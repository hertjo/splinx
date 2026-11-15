from splinx import draw as sx

INK = "#1f2a5c"

with sx.doc("colour-and-look-fill-and-stroke", 490, 250):
    s = sx.session()

    def line(y, **opts):
        p = s.ex("shape.line", x1=185, y1=y, x2=460, y2=y, appearance={"stroke": INK, "width": 6})
        s.ex("stroke.set", ids=[p["id"]], **opts)

    line(30, cap="butt")
    line(70, cap="round", dash=[0, 14])                    # a zero dash with round caps: dots
    line(110, weight=3, dash=[12, 6])
    line(150, weight=2, endArrow="Triangle", startArrow="Bar")
    # joins on a zigzag
    zig = s.ex("path.create", anchors=[{"x": 185 + 34 * i, "y": 225 - 30 * (i % 2)} for i in range(9)],
               appearance={"fill": None, "stroke": "#3B5BDB", "width": 8})
    s.ex("stroke.set", ids=[zig["id"]], join="round")
    for y, label in [(34, "butt caps, 6 pt"), (74, "dots: dash 0, round caps"), (114, "dash 12, gap 6"),
                     (154, "arrowheads"), (214, "round joins")]:
        sx.text(label, 20, y, 10, "#55536e")
