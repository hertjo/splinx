from splinx import draw as sx

INK = "#16143C"


def ring(x, segments, **look):
    return sx.revolve(sx.circle(x + 58, 100, 24, fill="#1EAAF3", stroke=None), offset=36, x=0, y=0, segments=segments, **look)


with sx.doc("3d-linked-solids", 640, 220):
    a = ring(102, 72, lights="studio", light_angle=60)
    b = ring(322, 28, render="wireframe", wire_hidden="hide", wire_color=INK, wire_width=0.7).follow(a)
    c = ring(542, 9, smooth=False).follow(a, material=True)
    a.turn(-52, 0, 24)                          # one turn for all three
    for s, x in (("source", 100), ("rotation", 320), ("rotation, light, material", 540)):
        sx.text(s, x, 208, 13, "#6B6F86", anchor="center")
