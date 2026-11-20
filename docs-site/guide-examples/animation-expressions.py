from splinx import draw as sx

INK, DIM, BLUE = "#16143C", "#6C6A8E", "#3B5BDB"

with sx.doc("animation-expressions", 460, 170):
    s = sx.session()
    sx.line(30, 132, 430, 132, stroke="#E5E3EC", width=1)
    # a ball keyed to move 360 pt right in two seconds; an expression on its height adds two bounces
    ball = s.ex("shape.ellipse", x=30, y=110, width=20, height=20, appearance={"fill": BLUE, "stroke": None})["id"]
    s.ex("anim.setKey", ids=[ball], prop="x", t=0, value=0, ease="linear")
    s.ex("anim.setKey", ids=[ball], prop="x", t=2, value=360)
    s.ex("anim.setExpression", ids=[ball], prop="y", expr="-70 * abs(sin(pi * t))")
    # where it is every 0.05 s, as frames draw it
    for k in range(1, 41):
        t = k / 20
        x = s.ex("anim.valueAt", id=ball, prop="x", t=t)
        y = s.ex("anim.valueAt", id=ball, prop="y", t=t)
        sx.circle(40 + x, 120 + y, 4 if k < 40 else 10, fill=BLUE, stroke=None, opacity=30 + k if k < 40 else 100)
    sx.text("x: two keys, linear", 40, 152, 10, DIM)
    sx.text("y: -70 * abs(sin(pi * t))", 430, 152, 10, DIM, anchor="right")
    sx.text("one dot every 0.05 s", 230, 24, 10, DIM, anchor="center")
