import math

from splinx import draw as sx

# (a) How much an object following a rounded square turns, against the distance travelled: read from the engine (a
# probe parented 20 pt ahead of the follower shows its direction), with the exact tangent's turn dashed. (b) A dot
# following an S-curve with Smooth keys on "along", at 24 equal steps of time, then the same dot after the curve
# was reshaped (path.setAnchors): the live follow puts it on the new route.
INK, DIM, BLUE, ORANGE, PALE, GRID = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#C9CDE4", "#E7E9F4"

SQUARE = ("M60 70 H100 C111.05 70 120 78.95 120 90 V130 C120 141.05 111.05 150 100 150 H60 "
          "C48.95 150 40 141.05 40 130 V90 C40 78.95 48.95 70 60 70 Z")
SIDE, ARC = 40.0, math.pi * 20 / 2
TOTAL = 4 * SIDE + 4 * ARC


def exact_turn(d):
    """The tangent's turn (degrees, clockwise positive here) after distance d on the rounded square."""
    k, r = divmod(d, SIDE + ARC)
    return 90 * k + (0 if r <= SIDE else 90 * (r - SIDE) / ARC)


def centre(s, oid, t):
    c = s.ex("anim.boundsAt", id=oid, t=t)["center"]
    return c[0], c[1]


with sx.doc("bg-follow-live", 700, 280):
    s = sx.session()
    sx.text("(a)", 20, 24, 13, INK)
    route = s.ex("path.create", d=SQUARE, appearance={"fill": None, "stroke": PALE, "width": 3})["id"]
    bar = s.ex("shape.rectangle", x=50, y=40, width=20, height=8, appearance={"fill": BLUE, "stroke": None})["id"]
    probe = s.ex("shape.rectangle", x=79, y=43, width=2, height=2, appearance={"fill": None, "stroke": None})["id"]
    s.ex("anim.followPath", ids=[bar], path=route, **{"from": 0, "to": 1, "orient": True})
    s.ex("anim.parent", ids=[probe], parent=bar)
    # the plot: turn (0 to 360°, downwards) against distance (0 to the perimeter)
    px, py, pw, ph = 170, 50, 160, 180
    sx.poly([(px, py), (px, py + ph), (px + pw, py + ph)], stroke=DIM, width=1)
    for k in range(1, 5):
        y = py + ph * k / 4
        sx.line(px, y, px + pw, y, stroke=GRID, width=0.6)
        sx.text(f"{90 * k}°", px - 6, y + 3, 9, DIM, anchor="right")
    sx.text("distance along", px + pw / 2, py + ph + 18, 10, DIM, anchor="center")
    exact = [(px + pw * d / TOTAL, py + ph * exact_turn(d) / 360) for d in (TOTAL * j / 400 for j in range(401))]
    sx.poly(exact, stroke=ORANGE, width=1.2, dash=[3, 3])
    pts = []
    prev = 0.0
    for j in range(0, 121):
        t = j / 120
        (bx, by), (qx, qy) = centre(s, bar, t), centre(s, probe, t)
        a = -math.degrees(math.atan2(qy - by, qx - bx))       # counter-clockwise on the page
        turn = prev + ((-a - prev + 180) % 360 - 180)          # clockwise turn, unwrapped
        prev = turn
        pts.append((px + pw * t, py + ph * turn / 360))
    sx.poly(pts, stroke=BLUE, width=2)
    s.ex("select.set", ids=[bar, probe])
    s.ex("edit.clear")
    sx.circle(60, 70, 3.5, fill=INK, stroke="#FFFFFF", width=1)                    # where the journey starts
    sx.text("start", 60, 60, 9, DIM, anchor="center")
    sx.text("a side: no turn", px + 4, py - 8, 9, DIM)

    sx.text("(b)", 360, 24, 13, INK)
    S = "M390 230 C420 90 520 80 540 160 S 620 250 680 120"
    s.ex("path.create", d=S, appearance={"fill": None, "stroke": PALE, "width": 3})      # the curve as it was
    curve = s.ex("path.create", d=S, appearance={"fill": None, "stroke": "#F6D3BE", "width": 3})["id"]
    dot = s.ex("shape.ellipse", x=386, y=226, width=8, height=8, appearance={"fill": BLUE, "stroke": None})["id"]
    s.ex("anim.followPath", ids=[dot], path=curve, **{"from": 0, "to": 2})
    s.ex("anim.setEase", ids=[dot], prop="along", t=0, ease="smooth")
    times = [2 * k / 23 for k in range(24)]
    before = [centre(s, dot, t) for t in times]
    # reshape the curve: its middle anchor moved up and its handles changed
    s.ex("path.setAnchors", id=curve, subpaths=[{"closed": False, "anchors": [
        {"x": 390, "y": 230, "out": [420, 90]},
        {"x": 540, "y": 100, "in": [520, 20], "out": [560, 180]},
        {"x": 680, "y": 120, "in": [620, 250]}]}])
    after = [centre(s, dot, t) for t in times]
    s.ex("select.set", ids=[dot])
    s.ex("edit.clear")
    for (x, y) in before:
        sx.circle(x, y, 3, fill=BLUE, stroke=None)
    for (x, y) in after:
        sx.circle(x, y, 3, fill=ORANGE, stroke=None)
    sx.text("before the edit", 600, 262, 10, BLUE, anchor="center")
    sx.text("after", 470, 40, 10, ORANGE, anchor="center")
