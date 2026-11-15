from splinx import draw as sx

OPS = [("unite", "Unite"), ("minusFront", "Minus Front"), ("intersect", "Intersect"), ("exclude", "Exclude")]

with sx.doc("drawing-combining-shapes", 560, 170):
    s = sx.session()
    for i, (op, label) in enumerate(OPS):
        x = 20 + 135 * i
        a = s.ex("shape.ellipse", x=x, y=30, width=75, height=75, appearance={"fill": "#3B5BDB", "stroke": None})
        b = s.ex("shape.ellipse", x=x + 40, y=30, width=75, height=75, appearance={"fill": "#3B5BDB", "stroke": None})
        s.ex("select.set", ids=[a["id"], b["id"]])
        s.ex(f"object.pathfinder.{op}")
        # the two operands, outlined, for comparison
        sx.circle(x + 37.5, 67.5, 37.5, fill=None, stroke="#9C9AE8", width=0.8, dash=[3, 2])
        sx.circle(x + 77.5, 67.5, 37.5, fill=None, stroke="#9C9AE8", width=0.8, dash=[3, 2])
        sx.text(label, x + 57.5, 140, 11, "#1f2a5c", anchor="center")
