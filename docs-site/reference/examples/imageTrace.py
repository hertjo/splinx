"""Examples for the imageTrace.* commands."""

COLOR = {"mode": "color", "colors": 4}

FIXTURES = {
    "imageTrace-raster": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("rect", "shape.rectangle", {"x": 60, "y": 50, "width": 120, "height": 100,
                                     "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("circle", "shape.ellipse", {"x": 150, "y": 40, "width": 110, "height": 110,
                                     "appearance": {"fill": "#1EAAF3", "stroke": None}}),
        (None, "select.set", {"ids": ["$rect", "$circle"]}),
        ("img", "object.rasterize", {"ppi": 24, "background": "white"}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"imageTrace-raster": "a document with a coarse 24 ppi image of a rectangle and a circle"}

EXAMPLES = {
    "imageTrace.make": {"title": "Trace an image in four colours", "fixture": "imageTrace-raster", "calls": [
        ("imageTrace.make", {"id": "$img", "params": COLOR})]},
    "imageTrace.makeAndExpand": {"title": "Trace an image and keep the paths", "fixture": "imageTrace-raster",
                                 "calls": [("imageTrace.makeAndExpand", {"id": "$img", "params": COLOR})]},
    "imageTrace.release": {"title": "Put the source image back", "fixture": "imageTrace-raster", "calls": [
        ("trace", "imageTrace.make", {"id": "$img", "params": COLOR}),
        ("imageTrace.release", {"id": "$trace"})]},
    "imageTrace.expand": {"title": "Keep only the traced paths", "fixture": "imageTrace-raster", "calls": [
        ("trace", "imageTrace.make", {"id": "$img", "preset": "Logo"}),
        ("imageTrace.expand", {"id": "$trace"})]},
    "imageTrace.presets": {"title": "The tracing presets", "picture": False, "calls": [("imageTrace.presets", {})]},
}
