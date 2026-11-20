"""Examples for the paint.* commands (fill, stroke, gradients, freeform gradients)."""

WIDE = {"x": 30, "y": 50, "width": 260, "height": 100}
SUNSET = [{"offset": 0, "color": "#3B5BDB"}, {"offset": 0.5, "color": "#E64980"}, {"offset": 1, "color": "#FAB005"}]
LINE = {"fill": "#1EAAF3", "stroke": "#3B5BDB", "width": 6}

FIXTURES = {
    "paint-gradient": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("rect", "shape.rectangle", WIDE),
        (None, "paint.setStroke", {"none": True}),
        (None, "paint.setFill", {"gradient": {"kind": "linear", "stops": SUNSET}}),
    ],
    "paint-freeform": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("rect", "shape.rectangle", WIDE),
        (None, "paint.setStroke", {"none": True}),
        (None, "paint.setFill", {"gradient": {"kind": "freeform", "stops": [
            {"offset": 0, "color": "#3B5BDB"}, {"offset": 1, "color": "#DDEFFA"}]}}),
    ],
}
# a dark, a mid and a light colour: inverting flips light and dark, complementing keeps each colour's lightness
SWATCHES = ["#1B2A6B", "#F08C00", "#FFC9C9"]
FIXTURES["paint-swatches"] = [
    (None, "file.new", {"width": 320, "height": 200}),
    (None, "text.create", {"x": 20, "y": 62, "text": "before", "size": 13, "color": "#868E96"}),
    (None, "text.create", {"x": 20, "y": 152, "text": "after", "size": 13, "color": "#868E96"}),
    *[(None, "shape.rectangle", {"x": 90 + 75 * i, "y": 25, "width": 60, "height": 60,
                                 "appearance": {"fill": c, "stroke": None}}) for i, c in enumerate(SWATCHES)],
    *[(f"s{i}", "shape.rectangle", {"x": 90 + 75 * i, "y": 115, "width": 60, "height": 60,
                                    "appearance": {"fill": c, "stroke": None}}) for i, c in enumerate(SWATCHES)],
    (None, "select.set", {"ids": []}),
]
FIXTURE_NOTES = {
    "paint-swatches": "navy, orange and pale pink squares in two rows; the lower row is the one to change",
    "paint-gradient": "a wide rectangle with a blue, pink and amber linear gradient",
    "paint-freeform": "a wide rectangle with a blue freeform gradient",
}

EXAMPLES = {
    "paint.setFill": {"title": "Fill a rectangle", "calls": [
        ("shape.rectangle", {"x": 60, "y": 50, "width": 200, "height": 100}),
        ("paint.setFill", {"color": "#F08C00"})]},
    "paint.setStroke": {"title": "A thick orange stroke", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("paint.setStroke", {"color": "#E8590C"}),
        ("stroke.set", {"weight": 6})]},
    "paint.swap": {"title": "Swap fill and stroke", "calls": [
        ("shape.rectangle", {"x": 60, "y": 50, "width": 200, "height": 100, "appearance": LINE}),
        ("paint.swap", {})]},
    "paint.default": {"title": "Back to white fill, black stroke", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("paint.default", {})]},
    "paint.toggleActive": {"title": "Bring the stroke proxy forward", "picture": False, "calls": [
        ("paint.toggleActive", {"fill": False})]},
    "paint.none": {"title": "Remove the fill, keep the stroke", "calls": [
        ("shape.ellipse", {"x": 90, "y": 30, "width": 140, "height": 140, "appearance": LINE}),
        ("paint.toggleActive", {"fill": True}),
        ("paint.none", {})]},
    "paint.editGradient": {"title": "Turn a gradient into a conic colour wheel", "fixture": "paint-gradient", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("paint.editGradient", {"kind": "conic", "method": "hue-counterclockwise", "angle": 90,
                                "stops": [{"offset": 0, "color": "#FF0000"}, {"offset": 0.5, "color": "#00FFFF"},
                                          {"offset": 1, "color": "#FF0000"}]})]},
    "paint.setGradientGeom": {"title": "An off-centre radial gradient", "calls": [
        ("rect", "shape.rectangle", WIDE),
        ("paint.setStroke", {"none": True}),
        ("paint.setFill", {"gradient": {"kind": "radial", "stops": [
            {"offset": 0, "color": "#FFF3BF"}, {"offset": 1, "color": "#E8590C"}]}}),
        ("paint.setGradientGeom", {"start": [90, 80], "end": [290, 150], "focal": [80, 75]})]},
    "paint.sampleColor": {"title": "Sample a colour into the circle", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("paint.sampleColor", {"color": "#E8590C"})]},
    "paint.invert": {"title": "Invert the fills: dark turns light", "fixture": "paint-swatches", "calls": [
        ("select.set", {"ids": ["$s0", "$s1", "$s2"]}),
        ("paint.invert", {"stroke": False})]},
    "paint.complement": {"title": "Complement the fills: the hue turns, the lightness stays", "fixture": "paint-swatches",
                         "calls": [
        ("select.set", {"ids": ["$s0", "$s1", "$s2"]}),
        ("paint.complement", {"stroke": False})]},
    "paint.lastColor": {"title": "Reuse the last colour", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("paint.setFill", {"color": "#E64980"}),
        ("select.set", {"ids": ["$circle"]}),
        ("paint.lastColor", {"stroke": False})]},
    "paint.lastGradient": {"title": "Reuse the last gradient", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("paint.setFill", {"gradient": {"kind": "linear", "stops": SUNSET}}),
        ("select.set", {"ids": ["$circle"]}),
        ("paint.lastGradient", {"stroke": False})]},
    "paint.recent": {"title": "The recent colours", "picture": False, "fixture": "shapes", "calls": [
        ("paint.recent", {})]},
    "paint.proxies": {"title": "What the Fill and Stroke proxies show", "picture": False, "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("paint.proxies", {})]},
    "paint.freeform.addPoint": {"title": "Add a warm point to a freeform gradient", "fixture": "paint-freeform", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("paint.freeform.addPoint", {"at": [220, 100], "color": "#FAB005", "spread": 0.2})]},
    "paint.freeform.setPoint": {"title": "Move and recolour a point", "fixture": "paint-freeform", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("paint.freeform.addPoint", {"at": [160, 100], "color": "#FAB005"}),
        ("paint.freeform.setPoint", {"at": [240, 120], "color": "#E64980", "spread": 0.3})]},
    "paint.freeform.deletePoint": {"title": "Delete a point", "fixture": "paint-freeform", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("paint.freeform.addPoint", {"at": [100, 100], "color": "#FAB005"}),
        ("paint.freeform.addPoint", {"at": [220, 100], "color": "#E64980"}),
        ("paint.freeform.deletePoint", {})]},
    "paint.freeform.addLine": {"title": "Join three points with a line", "fixture": "paint-freeform", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("p1:index", "paint.freeform.addPoint", {"at": [70, 130], "color": "#FAB005"}),
        ("p2:index", "paint.freeform.addPoint", {"at": [160, 70], "color": "#E64980", "line": False}),
        ("p3:index", "paint.freeform.addPoint", {"at": [250, 130], "color": "#FAB005", "line": False}),
        ("paint.freeform.addLine", {"points": ["$p1", "$p2", "$p3"]})]},
    "paint.freeform.splitLine": {"title": "Add a point on a line", "fixture": "paint-freeform", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("p1:index", "paint.freeform.addPoint", {"at": [70, 100], "color": "#FAB005"}),
        ("p2:index", "paint.freeform.addPoint", {"at": [250, 100], "color": "#E64980", "line": False}),
        ("l:line", "paint.freeform.addLine", {"points": ["$p1", "$p2"]}),
        ("paint.freeform.splitLine", {"line": "$l", "segment": 0, "t": 0.5}),
        ("paint.freeform.setPoint", {"color": "#3B5BDB"})]},
    "paint.freeform.selectPoint": {"title": "Select a point, then recolour it", "fixture": "paint-freeform", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("p:index", "paint.freeform.addPoint", {"at": [90, 100], "color": "#FAB005"}),
        ("paint.freeform.addPoint", {"at": [230, 100], "color": "#E64980", "line": False}),
        ("paint.freeform.selectPoint", {"index": "$p"}),
        ("paint.freeform.setPoint", {"color": "#12B886"})]},
    "paint.freeform.get": {"title": "Read a freeform gradient", "picture": False, "fixture": "paint-freeform", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("paint.freeform.get", {})]},
}
