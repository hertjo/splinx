"""Examples for the stroke.* commands (stroke options, arrowheads, variable widths)."""

INK = {"fill": None, "stroke": "#3B5BDB", "width": 2}
WAVE = "M 40 120 C 100 40 160 40 160 100 S 220 160 280 80"

FIXTURES = {
    "stroke-curve": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("curve", "path.create", {"d": WAVE, "appearance": {"fill": None, "stroke": "#3B5BDB", "width": 14}}),
    ],
}
FIXTURE_NOTES = {"stroke-curve": "a document with a 14 pt blue curve, selected"}

EXAMPLES = {
    "stroke.set": {"title": "A thick dashed stroke with round caps", "calls": [
        ("shape.rectangle", {"x": 50, "y": 40, "width": 220, "height": 120, "radius": 16,
                             "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 2}}),
        ("stroke.set", {"weight": 8, "cap": "round", "join": "round", "dash": [16, 12], "alignDashes": True})]},
    "stroke.setAdvanced": {"title": "Arrowheads at different scales", "calls": [
        ("shape.line", {"x1": 50, "y1": 100, "x2": 270, "y2": 100, "appearance": {"stroke": "#3B5BDB", "width": 4}}),
        ("stroke.set", {"startArrow": "Circle", "endArrow": "Arrow"}),
        ("stroke.setAdvanced", {"arrowScale": [60, 160]})]},
    "stroke.widthProfile.set": {"title": "A stroke that swells and tapers", "fixture": "stroke-curve", "calls": [
        ("stroke.widthProfile.set", {"points": [[0, 0.1, 0.1], [0.3, 1.4, 1.4], [0.7, 0.5, 0.5], [1, 0.05, 0.05]]})]},
    "stroke.widthPoint.set": {"title": "Widen one side at the middle", "fixture": "stroke-curve", "calls": [
        ("stroke.widthPoint.set", {"id": "$curve", "t": 0.5, "left": 18, "right": 4})]},
    "stroke.widthPoint.remove": {"title": "Remove a width point", "fixture": "stroke-curve", "calls": [
        ("stroke.widthPoint.set", {"id": "$curve", "t": 0.25, "left": 16, "right": 16}),
        ("w:index", "stroke.widthPoint.set", {"id": "$curve", "t": 0.75, "left": 2, "right": 2}),
        ("stroke.widthPoint.remove", {"id": "$curve", "index": "$w"})]},
    "stroke.widthPoint.copy": {"title": "Copy a width point along the path", "fixture": "stroke-curve", "calls": [
        ("w:index", "stroke.widthPoint.set", {"id": "$curve", "t": 0.2, "left": 16, "right": 16}),
        ("stroke.widthPoint.copy", {"id": "$curve", "index": "$w", "t": 0.8})]},
    "stroke.widthProfile.add": {"title": "Save a width profile", "fixture": "stroke-curve", "calls": [
        ("stroke.widthProfile.set", {"points": [[0, 0.2, 0.2], [0.5, 1.5, 1.5], [1, 0.2, 0.2]]}),
        ("stroke.widthProfile.add", {"name": "Swell"})]},
    "stroke.widthProfile.delete": {"title": "Delete a saved profile", "fixture": "stroke-curve", "picture": False, "calls": [
        ("stroke.widthProfile.set", {"points": [[0, 0.2, 0.2], [0.5, 1.5, 1.5], [1, 0.2, 0.2]]}),
        ("stroke.widthProfile.add", {"name": "Swell"}),
        ("stroke.widthProfile.delete", {"name": "Swell"})]},
    "stroke.widthProfile.reset": {"title": "Remove every saved profile", "fixture": "stroke-curve", "picture": False, "calls": [
        ("stroke.widthProfile.set", {"points": [[0, 0.2, 0.2], [0.5, 1.5, 1.5], [1, 0.2, 0.2]]}),
        ("stroke.widthProfile.add", {"name": "Swell"}),
        ("stroke.widthProfile.reset", {})]},
    "stroke.widthProfile.list": {"title": "The width profiles", "fixture": "stroke-curve", "picture": False, "calls": [
        ("stroke.set", {"profile": "taperEnd"}),
        ("stroke.widthProfile.list", {})]},
}
