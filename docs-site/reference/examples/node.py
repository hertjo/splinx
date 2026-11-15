"""Examples for the node.* commands."""

FIXTURES = {
    "node-overlap": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("layer", "layer.new", {"name": "Art"}),
        ("rect", "shape.rectangle", {"x": 70, "y": 40, "width": 120, "height": 100,
                                     "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("circle", "shape.ellipse", {"x": 140, "y": 60, "width": 110, "height": 110,
                                     "appearance": {"fill": "#1EAAF3", "stroke": None}}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"node-overlap": "a layer “Art” with a sky circle overlapping a blue rectangle"}

EXAMPLES = {
    "node.move": {"title": "Send the circle to the bottom of its layer", "fixture": "node-overlap", "calls": [
        ("node.move", {"id": "$circle", "parent": "$layer", "index": 0})]},
}
