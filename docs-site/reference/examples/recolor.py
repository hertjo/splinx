"""Examples for the recolor.* commands (Recolor Artwork)."""

ROW = ["#3b5bdb", "#1eaaf3", "#4dabf7", "#fab005", "#e8590c"]

FIXTURES = {
    "recolor-row": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "shape.ellipse", {"x": 20, "y": 70, "width": 50, "height": 50, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        (None, "shape.ellipse", {"x": 80, "y": 70, "width": 50, "height": 50, "appearance": {"fill": "#1EAAF3", "stroke": None}}),
        (None, "shape.ellipse", {"x": 140, "y": 70, "width": 50, "height": 50, "appearance": {"fill": "#4DABF7", "stroke": None}}),
        (None, "shape.ellipse", {"x": 200, "y": 70, "width": 50, "height": 50, "appearance": {"fill": "#FAB005", "stroke": None}}),
        (None, "shape.ellipse", {"x": 260, "y": 70, "width": 50, "height": 50, "appearance": {"fill": "#E8590C", "stroke": None}}),
        (None, "select.all", {}),
    ],
}
FIXTURE_NOTES = {"recolor-row": "five selected circles: two blues, a light blue, amber and orange"}

EXAMPLES = {
    "recolor.colors": {"title": "The colours of the selection", "fixture": "recolor-row", "picture": False, "calls": [
        ("recolor.colors", {})]},
    "recolor.apply": {"title": "Swap the blues for greens", "fixture": "recolor-row", "calls": [
        ("recolor.apply", {"map": {"#3b5bdb": "#2B8A3E", "#1eaaf3": "#40C057", "#4dabf7": "#8CE99A"}})]},
    "recolor.reduce": {"title": "Group the colours into two rows", "fixture": "recolor-row", "picture": False, "calls": [
        ("recolor.reduce", {"colors": 2})]},
    "recolor.randomize": {"title": "Shuffle the colours, then apply them", "fixture": "recolor-row", "calls": [
        ("shuffled:map", "recolor.randomize", {"map": [{"from": [c], "to": c} for c in ROW], "seed": 4}),
        ("recolor.apply", {"map": "$shuffled"})]},
}
