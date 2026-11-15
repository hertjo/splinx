from splinx import draw as sx

with sx.doc("arranging-transforming", 420, 220):
    s = sx.session()
    # rotate copies about a point: one petal, rotated by 30° with a copy, then Transform Again
    s.ex("shape.ellipse", x=95, y=30, width=30, height=80, appearance={"fill": "#3B5BDB", "stroke": None, "opacity": 45})
    s.ex("object.rotate", angle=30, origin=[110, 110], copy=True)
    for _ in range(10):
        s.ex("object.transformAgain")
    # an arbitrary affine map: [a, b, c, d, e, f] sends (x, y) to (a x + c y + e, b x + d y + f)
    sq = s.ex("shape.rectangle", x=260, y=70, width=80, height=80, appearance={"fill": "#c9d4f6", "stroke": "#1f2a5c"})
    s.ex("select.set", ids=[sq["id"]])
    s.ex("object.transform", matrix=[1, 0, -0.5, 1, 55, 0], copy=True)   # a horizontal shear, as a copy
    sx.text("rotate 30° with a copy, then Transform Again", 110, 210, 9, "#55536e", anchor="center")
    sx.text("shear by a matrix", 320, 210, 9, "#55536e", anchor="center")
