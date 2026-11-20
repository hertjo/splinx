"""Examples for the layer.* commands."""

FIXTURES = {
    "layer-two": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("back", "layer.new", {"name": "Back"}),
        ("rect", "shape.rectangle", {"x": 70, "y": 40, "width": 120, "height": 100,
                                     "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("front", "layer.new", {"name": "Front"}),
        ("circle", "shape.ellipse", {"x": 140, "y": 60, "width": 110, "height": 110,
                                     "appearance": {"fill": "#1EAAF3", "stroke": None}}),
        (None, "select.set", {"ids": []}),
    ],
    "layer-three": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("back", "layer.new", {"name": "Back"}),
        ("rect", "shape.rectangle", {"x": 40, "y": 40, "width": 110, "height": 100,
                                     "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("middle", "layer.new", {"name": "Middle"}),
        ("circle", "shape.ellipse", {"x": 110, "y": 55, "width": 100, "height": 100,
                                     "appearance": {"fill": "#1EAAF3", "stroke": None}}),
        ("front", "layer.new", {"name": "Front"}),
        ("star", "shape.star", {"cx": 218, "cy": 104, "radius1": 58, "radius2": 26, "points": 5,
                                "appearance": {"fill": "#F08C00", "stroke": None}}),
        (None, "select.set", {"ids": []}),
    ],
    "layer-art": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("art", "layer.new", {"name": "Art"}),
        ("rect", "shape.rectangle", {"x": 70, "y": 40, "width": 180, "height": 120,
                                     "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("circle", "shape.ellipse", {"x": 110, "y": 50, "width": 100, "height": 100,
                                     "appearance": {"fill": "#1EAAF3", "stroke": None}}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {
    "layer-two": "a blue rectangle on the layer “Back”, a sky circle on the layer “Front” above it",
    "layer-art": "a layer “Art” with a blue rectangle and a sky circle on it",
    "layer-three": "three layers, bottom to top: “Back” with a blue rectangle, “Middle” with a sky circle, “Front” with an orange star",
}

EXAMPLES = {
    "layer.new": {"title": "A new layer with a red row colour", "picture": False, "calls": [
        ("layer.new", {"name": "Notes", "color": "#E03131"})]},
    "layer.newSublayer": {"title": "A sublayer inside a layer", "fixture": "layer-two", "picture": False, "calls": [
        ("layer.newSublayer", {"parent": "$back", "name": "Details"})]},
    "layer.delete": {"title": "Delete the front layer and its art", "fixture": "layer-two", "calls": [
        ("layer.delete", {"id": "$front"})]},
    "layer.duplicate": {"title": "Duplicate a layer", "fixture": "layer-two", "picture": False, "calls": [
        ("layer.duplicate", {"id": "$front"})]},
    "layer.setCurrent": {"title": "Make a layer the one new art goes to", "fixture": "layer-two", "picture": False,
                         "calls": [("layer.setCurrent", {"id": "$back"})]},
    "layer.highlight": {"title": "Highlight two rows in the Layers panel", "fixture": "layer-two", "picture": False,
                        "calls": [("layer.highlight", {"ids": ["$back", "$front"]})]},
    "layer.setProps": {"title": "Hide the middle layer", "fixture": "layer-three", "calls": [
        ("layer.setProps", {"id": "$middle", "visible": False})]},
    "layer.collectInNew": {"title": "Collect two objects in a new layer", "fixture": "layer-two", "picture": False,
                           "calls": [("layer.collectInNew", {"ids": ["$rect", "$circle"]})]},
    "layer.selectAll": {"title": "Select the art of a layer", "fixture": "layer-two", "picture": False, "calls": [
        ("layer.selectAll", {"id": "$back"})]},
    "layer.move": {"title": "Move the back layer to the top", "fixture": "layer-three", "calls": [
        ("layer.move", {"ids": ["$back"], "target": "$front", "place": "above"})]},
    "layer.clippingMask.toggle": {"title": "The circle clips the rest of its layer", "fixture": "layer-art", "calls": [
        ("layer.clippingMask.toggle", {"id": "$art"})]},
    "layer.target": {"title": "Target a layer", "fixture": "layer-two", "picture": False, "calls": [
        ("layer.target", {"id": "$front"})]},
    "layer.pasteRemembersLayers": {"title": "Paste back into the original layers", "picture": False, "calls": [
        ("layer.pasteRemembersLayers", {"on": True})]},
    "layer.merge": {"title": "Merge two layers into one", "fixture": "layer-two", "picture": False, "calls": [
        ("layer.merge", {"ids": ["$back", "$front"]})]},
    "layer.flatten": {"title": "Flatten all layers into one", "fixture": "layer-two", "picture": False, "calls": [
        ("layer.flatten", {"id": "$back"})]},
    "layer.releaseToLayers": {"title": "Release each object to a sublayer", "fixture": "layer-art", "picture": False,
                              "calls": [("layer.releaseToLayers", {"id": "$art"})]},
    "layer.releaseToLayersBuild": {"title": "Release to sublayers that build up", "fixture": "layer-art",
                                   "picture": False, "calls": [("layer.releaseToLayersBuild", {"id": "$art"})]},
    "layer.reverse": {"title": "Reverse the order of three layers", "fixture": "layer-three", "calls": [
        ("layer.reverse", {"ids": ["$back", "$middle", "$front"]})]},
    "layer.template": {"title": "Make a layer a template", "fixture": "layer-two", "picture": False, "calls": [
        ("layer.template", {"ids": ["$back"], "on": True})]},
    "layer.hideOthers": {"title": "Hide every layer but the front one", "fixture": "layer-two", "calls": [
        ("layer.hideOthers", {"ids": ["$front"]})]},
    "layer.showAll": {"title": "Show the hidden layers again", "fixture": "layer-two", "calls": [
        ("layer.setProps", {"ids": ["$back", "$front"], "visible": False}),
        ("layer.showAll", {})]},
    "layer.outlineOthers": {"title": "Outline every layer but the front one", "fixture": "layer-two",
                            "picture": False, "calls": [("layer.outlineOthers", {"ids": ["$front"]})]},
    "layer.previewAll": {"title": "Preview every layer again", "fixture": "layer-two", "picture": False, "calls": [
        ("layer.outlineOthers", {"ids": ["$front"]}),
        ("layer.previewAll", {})]},
    "layer.lockOthers": {"title": "Lock every layer but the front one", "fixture": "layer-two", "picture": False,
                         "calls": [("layer.lockOthers", {"ids": ["$front"]})]},
    "layer.unlockAll": {"title": "Unlock every layer", "fixture": "layer-two", "picture": False, "calls": [
        ("layer.lockOthers", {"ids": ["$front"]}),
        ("layer.unlockAll", {})]},
    "layer.locate": {"title": "Find an object's row in the Layers panel", "fixture": "layer-two", "picture": False,
                     "calls": [("layer.locate", {"id": "$circle"})]},
}
