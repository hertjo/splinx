import numpy as np
from splinx import draw as sx
from splinx.client import Session

# Grid repeats of 4 by 3 under three grid types, made and expanded by the engine. The tile is the source's box
# plus the spacing. A plain grid steps (w, h); Brick by Row shifts row j by frac(j/2) w; Hex by Column steps the
# columns by 3w/4 and moves odd columns down by h/2, so a flat-topped hexagon (here with 3 pt spacing) tiles.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
W, H = 30, 22


RECT = f"M0,0 L{W},0 L{W},{H} L0,{H} Z"
A = 18
HEX = "M" + " L".join(f"{A + A * np.cos(t):.4f},{A * 0.866 + A * np.sin(t):.4f}" for t in np.arange(6) * np.pi / 3) + " Z"


def instances(gtype, d, hs, vs):
    s = Session()
    s.sources = False
    r = s.ex("file.new", width=640, height=300)
    try:
        a = s.ex("path.create", d=d, closed=True)["id"]
        s.ex("select.set", ids=[a])
        rep = s.ex("object.repeat.grid", hSpacing=hs, vSpacing=vs, rows=3, cols=4)["id"]
        s.ex("select.set", ids=[rep])
        s.ex("object.repeat.options", gridType=gtype)
        g = s.ex("object.repeat.expand")["ids"][0]
        node = s.ex("document.node", id=g)
    finally:
        s.ex("file.close", index=r["index"])
        s.close()
    out = []
    for inst in node["kind"]["children"]:
        while "path" not in inst["kind"]:
            inst = inst["kind"]["children"][0]
        out.append(np.array([a["p"] for a in inst["kind"]["path"]["subpaths"][0]["anchors"]], float))
    return out


PANELS = [("grid", "Grid", RECT, 8, 6), ("brickByRow", "Brick by Row", RECT, 8, 6),
          ("hexByColumn", "Hex by Column", HEX, 3, 3)]
with sx.doc("bg-repeat-grid", 640, 190):
    for k, (gid, name, d, hs, vs) in enumerate(PANELS):
        ox, oy = 30 + k * 210, 20
        for i, P in enumerate(instances(gid, d, hs, vs)):
            sx.poly(P + (ox, oy), closed=True, fill=ORANGE if i == 0 else "#EEF1FB", stroke=BLUE, width=1.0)
        sx.text(name, ox + 78, 175, 14, INK, anchor="center")
