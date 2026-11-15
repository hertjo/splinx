"""Examples for the shapeBuilder.* commands."""

LOOK = {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 2}

FIXTURES = {
    "shapeBuilder-circles": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("a", "shape.ellipse", {"x": 60, "y": 30, "width": 130, "height": 130, "appearance": LOOK}),
        ("b", "shape.ellipse", {"x": 130, "y": 30, "width": 130, "height": 130, "appearance": LOOK}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"shapeBuilder-circles": "a document with two overlapping circles"}

EXAMPLES = {
    "shapeBuilder.merge": {"title": "Merge the left circle with the overlap", "fixture": "shapeBuilder-circles", "calls": [
        ("shapeBuilder.merge", {"ids": ["$a", "$b"], "points": [[90, 95], [160, 95]], "fill": "#1EAAF3"})]},
    "shapeBuilder.regions": {"title": "The regions two circles make", "fixture": "shapeBuilder-circles",
                             "picture": False, "calls": [
        ("shapeBuilder.regions", {"ids": ["$a", "$b"]})]},
}
