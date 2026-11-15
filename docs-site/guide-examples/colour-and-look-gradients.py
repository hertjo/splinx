from splinx import draw as sx

STOPS = [{"offset": 0, "color": "#1f2a5c"}, {"offset": 0.5, "color": "#3B5BDB"}, {"offset": 1, "color": "#F08C00"}]

with sx.doc("colour-and-look-gradients", 500, 190):
    s = sx.session()
    lin = s.ex("shape.rectangle", x=20, y=20, width=140, height=130, radius=8, appearance={"stroke": None})
    s.ex("paint.setFill", ids=[lin["id"]], gradient={"kind": "linear", "stops": STOPS, "angle": 30})
    rad = s.ex("shape.ellipse", x=180, y=20, width=130, height=130, appearance={"stroke": None})
    s.ex("paint.setFill", ids=[rad["id"]], gradient={"kind": "radial", "stops": STOPS[::-1]})
    # a gradient along a stroke: from the start of the path to its end
    path = s.ex("shape.spiral", cx=410, cy=85, radius=62, decay=78, segments=8, appearance={"fill": None, "width": 9})
    s.ex("paint.setStroke", ids=[path["id"]], gradient={"kind": "linear", "stops": STOPS})
    s.ex("paint.editGradient", ids=[path["id"]], stroke=True, strokeMode="along")
    for x, label in [(90, "linear, 30°"), (245, "radial"), (410, "along a stroke")]:
        sx.text(label, x, 178, 10, "#55536e", anchor="center")
