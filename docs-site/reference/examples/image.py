"""Examples for the image.* commands."""

FIXTURES = {
    "image-raster": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("circle", "shape.ellipse", {"x": 100, "y": 40, "width": 120, "height": 120,
                                     "appearance": {"fill": "#1EAAF3", "stroke": None}}),
        (None, "select.set", {"ids": ["$circle"]}),
        ("img", "object.rasterize", {"ppi": 72}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"image-raster": "a document with an embedded image (a circle rasterized at 72 ppi)"}

EXAMPLES = {
    "image.info": {"title": "The size and resolution of an image", "fixture": "image-raster", "picture": False,
                   "calls": [("image.info", {"id": "$img"})]},
}
