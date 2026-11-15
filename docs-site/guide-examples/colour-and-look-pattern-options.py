from splinx import draw as sx

with sx.doc("colour-and-look-pattern-options", 460, 230):
    s = sx.session()
    for i, (tile, label) in enumerate([("grid", "Grid"), ("brickByRow", "Brick by Row, offset 1/2"), ("hexByColumn", "Hex by Column")]):
        # one dot, made into a pattern swatch with its tile type (without entering pattern editing mode)
        dot = s.ex("shape.ellipse", x=600, y=40 + 40 * i, width=8, height=8, appearance={"fill": "#3B5BDB", "stroke": None})["id"]
        name = s.ex("object.pattern.make", ids=[dot], name=f"Dots {label}", tileType=tile, width=16, height=16, edit=False)["name"]
        s.ex("select.set", ids=[dot])
        s.ex("edit.clear")
        x = 20 + 145 * i
        box = s.ex("shape.rectangle", x=x, y=20, width=130, height=160, appearance={"fill": "#FFFFFF", "stroke": "#13113A", "width": 1})["id"]
        s.ex("paint.setFill", ids=[box], swatch=name)
        sx.text(label, x + 65, 205, 10, "#13113A", anchor="center")
