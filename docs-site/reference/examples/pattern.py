"""Examples for the pattern.* commands (pattern swatches)."""

FIXTURES = {
    "pattern-dots": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "shape.ellipse", {"x": 0, "y": 0, "width": 10, "height": 10, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        (None, "object.pattern.make", {"name": "Dots", "width": 20, "height": 20, "edit": False}),
        (None, "edit.clear", {}),
        ("rect", "shape.rectangle", {"x": 30, "y": 40, "width": 260, "height": 120, "radius": 12,
                                     "appearance": {"stroke": "#3B5BDB", "width": 2}}),
        (None, "paint.setFill", {"swatch": "Dots"}),
    ],
}
FIXTURE_NOTES = {"pattern-dots": "a rounded rectangle filled with the pattern swatch “Dots”, selected"}

EXAMPLES = {
    "pattern.options": {"title": "Space the dots out in a brick layout", "fixture": "pattern-dots", "calls": [
        ("pattern.options", {"name": "Dots", "tileType": "brickByRow", "width": 28, "height": 22})]},
    "pattern.transform": {"title": "Scale and rotate the pattern only", "fixture": "pattern-dots", "calls": [
        ("pattern.transform", {"matrix": [1.06, 1.06, -1.06, 1.06, 0, 0]})]},
    "pattern.list": {"title": "The pattern swatches", "fixture": "pattern-dots", "picture": False, "calls": [
        ("pattern.list", {})]},
    "pattern.delete": {"title": "Delete a pattern swatch", "fixture": "pattern-dots", "picture": False, "calls": [
        ("pattern.delete", {"name": "Dots"})]},
}
