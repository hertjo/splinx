"""Examples for the livePaint.* commands."""

RING = {"fill": None, "stroke": "#3B5BDB", "width": 2}

FIXTURES = {
    "livePaint-circles": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("a", "shape.ellipse", {"x": 60, "y": 30, "width": 130, "height": 130, "appearance": RING}),
        ("b", "shape.ellipse", {"x": 130, "y": 30, "width": 130, "height": 130, "appearance": RING}),
        (None, "select.set", {"ids": []}),
    ],
}
LINE = {"fill": None, "stroke": "#16143C", "width": 2}


def seg(a, b):
    return {"anchors": [{"x": a[0], "y": a[1]}, {"x": b[0], "y": b[1]}], "appearance": LINE}


FIXTURES["livePaint-sketch"] = [
    (None, "file.new", {"width": 320, "height": 200}),
    ("l1", "path.create", seg((80, 160), (237, 160))),
    ("l2", "path.create", seg((240, 156), (162, 45))),
    ("l3", "path.create", seg((158, 45), (80, 155))),
    (None, "select.set", {"ids": []}),
]

FIXTURE_NOTES = {"livePaint-circles": "a document with two overlapping unfilled circles",
                 "livePaint-sketch": "three lines that almost make a triangle, each stopping 4–5 pt short of the next"}

EXAMPLES = {
    "livePaint.make": {"title": "Make a Live Paint group and fill its two outer faces", "fixture": "livePaint-circles",
                       "calls": [
        ("select.set", {"ids": ["$a", "$b"]}),
        ("group", "livePaint.make", {}),
        ("livePaint.fill", {"group": "$group", "point": [90, 95], "color": "#1EAAF3"}),
        ("livePaint.fill", {"group": "$group", "point": [230, 95], "color": "#F08C00"})]},
    "livePaint.merge": {"title": "Add a line to a Live Paint group", "fixture": "livePaint-circles", "calls": [
        ("group", "livePaint.make", {"ids": ["$a", "$b"]}),
        ("line", "shape.line", {"x1": 40, "y1": 95, "x2": 280, "y2": 95, "appearance": RING}),
        ("select.set", {"ids": ["$group", "$line"]}),
        ("livePaint.merge", {}),
        ("livePaint.fill", {"group": "$group", "point": [160, 70], "color": "#1EAAF3"})]},
    "livePaint.release": {"title": "Release a Live Paint group to its paths", "fixture": "livePaint-circles", "calls": [
        ("group", "livePaint.make", {"ids": ["$a", "$b"]}),
        ("livePaint.fill", {"group": "$group", "point": [160, 95], "color": "#1EAAF3"}),
        ("livePaint.release", {"id": "$group"})]},
    "livePaint.expand": {"title": "Expand a Live Paint group into plain shapes", "fixture": "livePaint-circles", "calls": [
        ("group", "livePaint.make", {"ids": ["$a", "$b"]}),
        ("livePaint.fill", {"group": "$group", "point": [90, 95], "color": "#1B2A6B"}),
        ("livePaint.fill", {"group": "$group", "point": [160, 95], "color": "#1EAAF3"}),
        ("livePaint.expand", {"id": "$group"})]},
    "livePaint.fill": {"title": "Fill the face where two circles overlap", "fixture": "livePaint-circles", "calls": [
        ("livePaint.fill", {"ids": ["$a", "$b"], "point": [160, 95], "color": "#1EAAF3"})]},
    "livePaint.strokeEdge": {"title": "Paint one edge red", "fixture": "livePaint-circles", "calls": [
        ("group", "livePaint.make", {"ids": ["$a", "$b"]}),
        ("livePaint.strokeEdge", {"group": "$group", "point": [125, 31], "color": "#E03131", "width": 5})]},
    "livePaint.info": {"title": "The faces and edges of a Live Paint group", "fixture": "livePaint-circles",
                       "picture": False, "calls": [
        ("group", "livePaint.make", {"ids": ["$a", "$b"]}),
        ("livePaint.info", {"group": "$group"})]},
    "livePaint.gapOptions": {"title": "Close the gaps of a sketch and fill it", "fixture": "livePaint-sketch", "calls": [
        ("group", "livePaint.make", {"ids": ["$l1", "$l2", "$l3"]}),
        ("livePaint.gapOptions", {"id": "$group", "gapDetection": "medium"}),
        ("livePaint.fill", {"group": "$group", "point": [160, 120], "color": "#1EAAF3"})]},
}
