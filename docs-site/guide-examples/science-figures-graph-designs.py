from splinx import draw as sx

INK, BLUE, ORANGE = "#16143C", "#3B5BDB", "#E8590C"

with sx.doc("science-figures-graph-designs", 560, 250):
    s = sx.session()
    # a small flask: body and neck, drawn off the canvas and saved as a design (Object › Graph › Design…)
    body = s.ex("path.create", anchors=[{"x": 700, "y": 30}, {"x": 712, "y": 30}, {"x": 718, "y": 46}, {"x": 694, "y": 46}],
                closed=True, appearance={"fill": BLUE, "stroke": None})["id"]
    neck = s.ex("shape.rectangle", x=703, y=22, width=6, height=9, appearance={"fill": BLUE, "stroke": None})["id"]
    s.ex("graph.design", name="Flask", ids=[body, neck])
    star = s.ex("shape.star", cx=760, cy=40, radius1=8, radius2=3.5, points=5, appearance={"fill": ORANGE, "stroke": None})["id"]
    s.ex("graph.design", name="Star", ids=[star])
    for i in (body, neck, star):
        s.ex("select.set", ids=[i])
        s.ex("edit.clear")
    yields = ",Yield (g)\nA,42\nB,65\nC,30\nD,78"
    col = s.ex("graph.create", type="column", x=50, y=30, width=200, height=170, csv=yields)["id"]
    s.ex("graph.column", id=col, design="Flask", style="repeat", unit=10, chop=True)   # Object › Graph › Column…
    temps = ",Mean,Peak\nMon,12,18\nTue,14,21\nWed,11,16\nThu,15,23\nFri,17,25"
    line = s.ex("graph.create", type="line", x=330, y=30, width=180, height=170, csv=temps)["id"]
    s.ex("graph.marker", id=line, series=1, design="Star")                                # Object › Graph › Marker…
    s.ex("select.none")
