from splinx import draw as sx

with sx.doc("colour-and-look-gradient-mesh", 500, 200):
    s = sx.session()
    # a 2×2 mesh on a rectangle, then one colour per point (row-major, 3×3 points)
    r = s.ex("shape.rectangle", x=20, y=20, width=140, height=140, appearance={"fill": "#3B5BDB", "stroke": None})
    m = s.ex("object.mesh.create", ids=[r["id"]], rows=2, cols=2)["ids"][0]
    for i, c in enumerate(["#1f2a5c", "#3B5BDB", "#1f2a5c", "#3B5BDB", "#F08C00", "#3B5BDB", "#12B886", "#3B5BDB", "#1f2a5c"]):
        s.ex("object.mesh.setPointColor", id=m, index=i, color=c)
    # the centre point moved: the colours follow the bent mesh lines
    r2 = s.ex("shape.rectangle", x=180, y=20, width=140, height=140, appearance={"fill": "#3B5BDB", "stroke": None})
    m2 = s.ex("object.mesh.create", ids=[r2["id"]], rows=2, cols=2)["ids"][0]
    s.ex("object.mesh.setPointColor", id=m2, index=4, color="#F08C00")
    s.ex("object.mesh.movePoint", id=m2, index=4, x=285, y=60)
    # an ellipse with the "to centre" appearance: a highlight in the middle
    e = s.ex("shape.ellipse", x=340, y=20, width=140, height=140, appearance={"fill": "#C2255C", "stroke": None})
    s.ex("object.mesh.create", ids=[e["id"]], rows=4, cols=4, appearance="center", highlight=80)
    for x, label in [(90, "point colours"), (250, "centre point moved"), (410, "appearance: to centre")]:
        sx.text(label, x, 186, 10, "#55536e", anchor="center")
