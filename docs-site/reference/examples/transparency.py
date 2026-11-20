"""Examples for the transparency.* commands."""

FIXTURES = {
    "transparency-overlap": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("rect", "shape.rectangle", {"x": 70, "y": 40, "width": 120, "height": 100,
                                     "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("circle", "shape.ellipse", {"x": 140, "y": 60, "width": 110, "height": 110,
                                     "appearance": {"fill": "#1EAAF3", "stroke": None}}),
        (None, "select.set", {"ids": []}),
    ],
    "transparency-masked": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("rect", "shape.rectangle", {"x": 60, "y": 40, "width": 200, "height": 120,
                                     "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("mask", "shape.ellipse", {"x": 100, "y": 40, "width": 120, "height": 120,
                                   "appearance": {"fill": "#FFFFFF", "stroke": None}}),
        (None, "paint.setFill", {"gradient": {"kind": "radial", "stops": [{"offset": 0, "color": "#FFFFFF"},
                                                                          {"offset": 1, "color": "#000000"}]}}),
        ("masked", "transparency.makeOpacityMask", {"ids": ["$rect", "$mask"]}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {
    "transparency-overlap": "a document with a sky circle overlapping a blue rectangle",
    "transparency-masked": "a blue rectangle with a circle, white in the middle fading to black, as its opacity mask",
}

M = {"fixture": "transparency-masked"}

EXAMPLES = {
    "transparency.set": {"title": "Multiply the circle at 70% opacity", "fixture": "transparency-overlap", "calls": [
        ("transparency.set", {"ids": ["$circle"], "opacity": 70, "blend": "multiply"})]},
    "transparency.makeOpacityMask": {"title": "A white star masks the rectangle", "calls": [
        ("rect", "shape.rectangle", {"x": 60, "y": 40, "width": 200, "height": 120,
                                     "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("mask", "shape.star", {"cx": 160, "cy": 102, "radius1": 62, "radius2": 26, "points": 5,
                                "appearance": {"fill": "#FFFFFF", "stroke": None}}),
        ("transparency.makeOpacityMask", {"ids": ["$rect", "$mask"]})]},
    "transparency.releaseOpacityMask": {**M, "title": "Release the mask back to art", "calls": [
        ("transparency.releaseOpacityMask", {"id": "$masked"})]},
    "transparency.disableOpacityMask": {**M, "title": "Stop applying the mask", "calls": [
        ("transparency.disableOpacityMask", {"id": "$masked"})]},
    "transparency.enableOpacityMask": {**M, "title": "Apply a disabled mask again", "calls": [
        ("transparency.disableOpacityMask", {"id": "$masked"}),
        ("transparency.enableOpacityMask", {"id": "$masked"})]},
    "transparency.unlinkOpacityMask": {**M, "title": "Unlink the mask from its object", "picture": False, "calls": [
        ("transparency.unlinkOpacityMask", {"id": "$masked"})]},
    "transparency.linkOpacityMask": {**M, "title": "Link the mask again", "picture": False, "calls": [
        ("transparency.unlinkOpacityMask", {"id": "$masked"}),
        ("transparency.linkOpacityMask", {"id": "$masked"})]},
    "transparency.setOpacityMask": {**M, "title": "Invert the mask", "calls": [
        ("transparency.setOpacityMask", {"id": "$masked", "invert": True})]},
    "transparency.toggleNewMasksClipping": {"title": "New masks don't clip", "picture": False, "calls": [
        ("transparency.toggleNewMasksClipping", {"value": False})]},
    "transparency.toggleNewMasksInverted": {"title": "New masks are inverted", "picture": False, "calls": [
        ("transparency.toggleNewMasksInverted", {"value": True})]},
    "transparency.opacityMaskInfo": {**M, "title": "The options of a mask", "picture": False, "calls": [
        ("transparency.opacityMaskInfo", {"id": "$masked"})]},
    "transparency.info": {"title": "The Transparency panel's values", "fixture": "transparency-overlap",
                          "picture": False, "calls": [
        ("transparency.set", {"ids": ["$circle"], "opacity": 70, "blend": "multiply"}),
        ("transparency.info", {"id": "$circle"})]},
    "transparency.togglePageIsolatedBlending": {"title": "Isolate the page's blending", "picture": False, "calls": [
        ("transparency.togglePageIsolatedBlending", {"value": True})]},
    "transparency.togglePageKnockoutGroup": {"title": "Make the page a knockout group", "picture": False, "calls": [
        ("transparency.togglePageKnockoutGroup", {"value": True})]},
    "transparency.editOpacityMask": {**M, "title": "Edit the mask art in place", "picture": False, "calls": [
        ("transparency.editOpacityMask", {"id": "$masked"})]},
    "transparency.stopEditingOpacityMask": {**M, "title": "Leave mask editing", "picture": False, "calls": [
        ("transparency.editOpacityMask", {"id": "$masked"}),
        ("transparency.stopEditingOpacityMask", {})]},
    # the canvas shows the mask in grey; an export draws the artwork, so there is no picture to show
    "transparency.viewOpacityMask": {**M, "title": "Show only the mask", "picture": False, "calls": [
        ("transparency.viewOpacityMask", {"on": True, "id": "$masked"})]},
}
