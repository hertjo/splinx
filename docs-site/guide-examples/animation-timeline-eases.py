from splinx import draw as sx

eases = ["linear", "smooth", "in", "out", "cubic-bezier(0.34, 1.56, 0.64, 1)"]
names = ["linear", "smooth", "in", "out", "overshoot"]

with sx.doc("animation-timeline-eases", 460, 230):
    s = sx.session()
    for row, (ease, name) in enumerate(zip(eases, names)):
        y = 30 + 42 * row
        sx.line(110, y, 410, y, stroke="#E5E3EC", width=1)
        sx.text(name, 96, y + 4, 11, "#16143C", anchor="right")
        # a dot keyed to move 300 pt right in one second, with this ease
        dot = s.ex("shape.ellipse", x=104, y=y - 6, width=12, height=12,
                   appearance={"fill": "#3B5BDB", "stroke": None})["id"]
        s.ex("anim.setKey", ids=[dot], prop="x", t=0, value=0, ease=ease)
        s.ex("anim.setKey", ids=[dot], prop="x", t=1, value=300)
        # where it is every tenth of a second: even steps for linear, bunched at the ends for smooth
        for k in range(1, 11):
            x = s.ex("anim.valueAt", id=dot, prop="x", t=k / 10)
            sx.circle(110 + x, y, 4, fill="#3B5BDB", stroke=None, opacity=25 + 6 * k)
    sx.text("one dot every 0.1 s over one second", 260, 222, 10, "#6C6A8E", anchor="center")
