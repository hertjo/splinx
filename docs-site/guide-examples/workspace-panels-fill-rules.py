import math

from splinx import draw as sx


def star(cx, cy, r):
    """A five-pointed star as one self-crossing path: every second point of a pentagon."""
    pts = [(cx + r * math.sin(2 * math.pi * k * 2 / 5), cy - r * math.cos(2 * math.pi * k * 2 / 5)) for k in range(5)]
    return "M" + " L".join(f"{x:.2f} {y:.2f}" for x, y in pts) + " Z"


with sx.doc("workspace-panels-fill-rules", 420, 220):
    s = sx.session()
    for cx, rule, name in [(110, "nonZero", "Non-Zero Winding"), (310, "evenOdd", "Even-Odd")]:
        p = s.ex("path.create", d=star(cx, 100, 80), closed=True,
                 appearance={"fill": "#3B5BDB", "stroke": "#13113A", "width": 1.5, "join": "round"})["id"]
        s.ex("path.setFillRule", rule=rule, ids=[p])
        sx.text(name, cx, 205, 11, "#13113A", anchor="center")
