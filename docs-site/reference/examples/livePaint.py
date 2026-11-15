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
FIXTURE_NOTES = {"livePaint-circles": "a document with two overlapping unfilled circles"}

EXAMPLES = {
    "livePaint.make": {"title": "Make a Live Paint group and fill the overlap", "fixture": "livePaint-circles", "calls": [
        ("select.set", {"ids": ["$a", "$b"]}),
        ("group", "livePaint.make", {}),
        ("livePaint.fill", {"group": "$group", "point": [160, 95], "color": "#1EAAF3"})]},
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
        ("livePaint.fill", {"group": "$group", "point": [90, 95], "color": "#DDEFFA"}),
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
}
