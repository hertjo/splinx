"""Examples for the shape.* commands. Each: a fixture to start from and the calls to make (see scripts/reference.py)."""

LOOK = {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 2}

EXAMPLES = {
    "shape.rectangle": {"title": "A rounded rectangle", "calls": [
        ("shape.rectangle", {"x": 60, "y": 50, "width": 200, "height": 100, "radius": 14, "appearance": LOOK})]},
    "shape.ellipse": {"title": "An ellipse", "calls": [
        ("shape.ellipse", {"x": 60, "y": 50, "width": 200, "height": 100, "appearance": LOOK})]},
    "shape.polygon": {"title": "A hexagon", "calls": [
        ("shape.polygon", {"cx": 160, "cy": 100, "radius": 70, "sides": 6, "appearance": LOOK})]},
    "shape.star": {"title": "A five-pointed star", "calls": [
        ("shape.star", {"cx": 160, "cy": 104, "radius1": 75, "radius2": 32, "points": 5, "appearance": LOOK})]},
    "shape.flare": {"title": "A lens flare on a dark page", "calls": [
        ("shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 200, "appearance": {"fill": "#0B0A1F", "stroke": None}}),
        ("shape.flare", {"cx": 110, "cy": 80, "diameter": 60, "x2": 240, "y2": 150, "seed": 7})]},
    "shape.line": {"title": "A dashed line", "calls": [
        ("shape.line", {"x1": 40, "y1": 150, "x2": 280, "y2": 50,
                        "appearance": {"stroke": "#3B5BDB", "width": 3, "dash": [8, 6]}})]},
    "shape.spiral": {"title": "A spiral", "calls": [
        ("shape.spiral", {"cx": 160, "cy": 100, "radius": 80, "decay": 85, "segments": 14,
                          "appearance": {"stroke": "#3B5BDB", "width": 2, "fill": None}})]},
    "shape.arc": {"title": "A closed arc", "calls": [
        ("shape.arc", {"x1": 60, "y1": 160, "x2": 260, "y2": 40, "closed": True, "appearance": LOOK})]},
    "shape.rectangularGrid": {"title": "A 4 × 6 grid", "calls": [
        ("shape.rectangularGrid", {"x": 40, "y": 30, "width": 240, "height": 140, "rows": 4, "columns": 6,
                                   "appearance": {"stroke": "#3B5BDB", "width": 1, "fill": None}})]},
    "shape.polarGrid": {"title": "A polar grid", "calls": [
        ("shape.polarGrid", {"x": 85, "y": 25, "width": 150, "height": 150, "concentric": 4, "radial": 8,
                             "appearance": {"stroke": "#3B5BDB", "width": 1, "fill": None}})]},
}
