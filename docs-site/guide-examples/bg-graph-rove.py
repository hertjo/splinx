from splinx import draw as sx
from splinx.anim import keys

# A dot keyed at four points one second apart (pieces of 160, 40 and 120 pt), its position at 24 frames a second
# read from the engine, before and after anim.rove re-times the keys by distance.
INK, DIM, BLUE, ORANGE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#C9CDE4"
POINTS = [(20, 130), (180, 130), (180, 90), (300, 90)]

with sx.doc("bg-graph-rove", 700, 200):
    s = sx.session()
    for panel, rove in enumerate((False, True)):
        ox = 20 + 350 * panel
        sx.text("(b) after Rove" if rove else "(a) keyed at even times", ox, 24, 13, INK)
        sx.poly([(ox + x, y) for x, y in POINTS], stroke=PALE, width=2)
        dot = s.ex("shape.ellipse", x=ox + 16, y=126, width=8, height=8, appearance={"fill": None, "stroke": None})["id"]
        for k, (x, y) in enumerate(POINTS):
            keys.key(dot, "x", k, x - 20, ease="linear")
            keys.key(dot, "y", k, y - 130, ease="linear")
        if rove:
            s.ex("anim.rove", ids=[dot])
        for f in range(0, 73):
            c = s.ex("anim.boundsAt", id=dot, t=f / 24)["center"]
            sx.circle(c[0], c[1], 2.2, fill=BLUE, stroke=None)
        for x, y in POINTS:
            sx.circle(ox + x, y, 4, fill=None, stroke=ORANGE, width=1.5)
        sx.text("dots: one frame each; rings: the keys", ox + 160, 180, 10, DIM, anchor="center")
