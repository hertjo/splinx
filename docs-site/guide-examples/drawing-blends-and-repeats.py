from splinx import draw as sx

with sx.doc("drawing-blends-and-repeats", 520, 230):
    s = sx.session()
    # a blend: a small blue circle to a large orange one, six steps between them
    a = s.ex("shape.ellipse", x=20, y=95, width=24, height=24, appearance={"fill": "#3B5BDB", "stroke": None})["id"]
    b = s.ex("shape.ellipse", x=190, y=70, width=74, height=74, appearance={"fill": "#E8590C", "stroke": None})["id"]
    s.ex("select.set", ids=[a, b])
    s.ex("object.blend.make", steps=6)
    # a radial repeat: one petal, twelve copies round a centre
    petal = s.ex("shape.ellipse", x=383, y=30, width=22, height=60, appearance={"fill": "#2B8A3E", "stroke": None})["id"]
    s.ex("select.set", ids=[petal])
    s.ex("object.repeat.radial", instances=12, radius=46)
    sx.text("Object › Blend › Make, 6 steps", 140, 215, 9, "#55536e", anchor="center")
    sx.text("Object › Repeat › Radial, 12 instances", 395, 215, 9, "#55536e", anchor="center")
