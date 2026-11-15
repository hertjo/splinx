from splinx import draw as sx

with sx.doc("drawing-paths", 540, 200):
    s = sx.session()
    for i, joins in enumerate(["miter", "round", "bevel"]):
        cx = 90 + 180 * i
        star = s.ex("shape.star", cx=cx, cy=95, radius1=55, radius2=26, points=5,
                    appearance={"fill": "#3B5BDB", "stroke": None})
        s.ex("select.set", ids=[star["id"]])
        out = s.ex("object.path.offsetPath", offset=10, joins=joins)       # new paths above the star
        s.ex("paint.setFill", ids=out["ids"], color="#c9d4f6")
        s.ex("select.set", ids=out["ids"])
        s.ex("object.arrange.sendToBack")                                  # the offset behind the star
        sx.text(f"offset 10 pt, {joins} joins", cx, 185, 10, "#55536e", anchor="center")
