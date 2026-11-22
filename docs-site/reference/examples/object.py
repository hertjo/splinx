"""Examples for the object.* commands. Each: a fixture to start from and the calls to make (see scripts/reference.py)."""

import math

LOOK = {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 2}
GHOST = {"fill": None, "stroke": "#ADB5BD", "width": 1, "dash": [4, 3]}
NEW = (None, "file.new", {"width": 320, "height": 200})
ARROW = [{"x": 105, "y": 85}, {"x": 175, "y": 85}, {"x": 175, "y": 62}, {"x": 215, "y": 100},
         {"x": 175, "y": 138}, {"x": 175, "y": 115}, {"x": 105, "y": 115}]

NOISY = [{"x": 30 + 10 * i, "y": round(100 - 50 * math.sin(i / 4) + (4 if i % 2 else -4))} for i in range(27)]


def solid(color):
    return {"fill": color, "stroke": None}


FIXTURES = {
    "wide": [(None, "file.new", {"width": 540, "height": 200})],
    # a dashed outline marks where the arrow started, so a transform reads at a glance
    "object-arrow": [
        NEW,
        ("ghost", "path.create", {"anchors": ARROW, "closed": True, "appearance": GHOST}),
        ("arrow", "path.create", {"anchors": ARROW, "closed": True, "appearance": LOOK}),
        (None, "select.set", {"ids": ["$arrow"]}),
    ],
    "object-row": [
        NEW,
        ("a", "shape.rectangle", {"x": 30, "y": 40, "width": 60, "height": 50, "appearance": solid("#3B5BDB")}),
        ("b", "shape.ellipse", {"x": 120, "y": 80, "width": 70, "height": 70, "appearance": solid("#1EAAF3")}),
        ("c", "shape.polygon", {"cx": 260, "cy": 110, "radius": 35, "sides": 6, "appearance": solid("#F08C00")}),
        (None, "select.set", {"ids": ["$a", "$b", "$c"]}),
    ],
    "object-stack": [
        NEW,
        ("a", "shape.rectangle", {"x": 70, "y": 40, "width": 90, "height": 90, "appearance": solid("#E03131")}),
        ("b", "shape.rectangle", {"x": 115, "y": 60, "width": 90, "height": 90, "appearance": solid("#FAB005")}),
        ("c", "shape.rectangle", {"x": 160, "y": 80, "width": 90, "height": 90, "appearance": solid("#3B5BDB")}),
        (None, "select.set", {"ids": []}),
    ],
    # a red bar at the back and a navy bar in front, three upright bars between: each crossing shows which is on top
    "object-bars": [
        NEW,
        ("red", "shape.rectangle", {"x": 40, "y": 55, "width": 240, "height": 30, "appearance": solid("#E03131")}),
        ("b", "shape.rectangle", {"x": 70, "y": 25, "width": 40, "height": 150, "appearance": solid("#FAB005")}),
        ("c", "shape.rectangle", {"x": 140, "y": 25, "width": 40, "height": 150, "appearance": solid("#3B5BDB")}),
        ("d", "shape.rectangle", {"x": 210, "y": 25, "width": 40, "height": 150, "appearance": solid("#2F9E44")}),
        ("navy", "shape.rectangle", {"x": 40, "y": 115, "width": 240, "height": 30, "appearance": solid("#1B2A6B")}),
        (None, "select.set", {"ids": []}),
    ],
    "object-overlap": [
        NEW,
        ("rect", "shape.rectangle", {"x": 60, "y": 50, "width": 120, "height": 100, "appearance": solid("#3B5BDB")}),
        ("circle", "shape.ellipse", {"x": 130, "y": 40, "width": 120, "height": 120, "appearance": solid("#1EAAF3")}),
        (None, "select.set", {"ids": ["$rect", "$circle"]}),
    ],
    "object-pair": [
        NEW,
        ("left", "shape.ellipse", {"x": 30, "y": 70, "width": 50, "height": 50, "appearance": solid("#E03131")}),
        ("right", "shape.rectangle", {"x": 220, "y": 50, "width": 80, "height": 80, "appearance": solid("#3B5BDB")}),
        (None, "select.set", {"ids": ["$left", "$right"]}),
    ],
    "object-grid": [
        NEW,
        ("grid", "shape.rectangularGrid", {"x": 70, "y": 40, "width": 180, "height": 120, "rows": 4, "columns": 6,
                                           "appearance": {"fill": None, "stroke": "#3B5BDB", "width": 1.5}}),
        (None, "select.set", {"ids": ["$grid"]}),
    ],
    "object-image": [
        NEW,
        (None, "shape.rectangle", {"x": 60, "y": 30, "width": 200, "height": 140, "appearance": solid("#74C0FC")}),
        (None, "shape.ellipse", {"x": 180, "y": 45, "width": 50, "height": 50, "appearance": solid("#FAB005")}),
        (None, "path.create", {"d": "M60 170 L60 120 C110 95 160 105 200 135 L200 170 Z",
                               "appearance": solid("#2F9E44")}),
        (None, "path.create", {"d": "M120 170 C160 125 220 115 260 125 L260 170 Z", "appearance": solid("#66A80F")}),
        (None, "select.all", {}),
        ("photo", "object.rasterize", {"ppi": 72}),
    ],
    "object-mask": [
        NEW,
        (None, "shape.rectangle", {"x": 60, "y": 30, "width": 200, "height": 35, "appearance": solid("#E03131")}),
        (None, "shape.rectangle", {"x": 60, "y": 65, "width": 200, "height": 35, "appearance": solid("#FAB005")}),
        (None, "shape.rectangle", {"x": 60, "y": 100, "width": 200, "height": 35, "appearance": solid("#2F9E44")}),
        (None, "shape.rectangle", {"x": 60, "y": 135, "width": 200, "height": 35, "appearance": solid("#3B5BDB")}),
        ("disc", "shape.ellipse", {"x": 100, "y": 40, "width": 120, "height": 120, "appearance": LOOK}),
        (None, "select.all", {}),
    ],
    "object-blend": [
        NEW,
        ("start", "shape.ellipse", {"x": 30, "y": 80, "width": 40, "height": 40, "appearance": solid("#E03131")}),
        ("end", "shape.rectangle", {"x": 230, "y": 60, "width": 80, "height": 80, "appearance": solid("#3B5BDB")}),
        (None, "select.set", {"ids": ["$start", "$end"]}),
        ("blend", "object.blend.make", {"steps": 6}),
    ],
    "object-wrap": [
        NEW,
        ("story", "text.create", {"x": 30, "y": 30, "text": "", "size": 9, "area": {"width": 260, "height": 140}}),
        (None, "type.fillPlaceholder", {"ids": ["$story"]}),
        ("disc", "shape.ellipse", {"x": 115, "y": 60, "width": 80, "height": 80, "appearance": solid("#1EAAF3")}),
        (None, "select.set", {"ids": ["$disc"]}),
    ],
    "object-tile": [
        NEW,
        ("dot", "shape.ellipse", {"x": 150, "y": 90, "width": 20, "height": 20, "appearance": solid("#3B5BDB")}),
        ("panel", "shape.rectangle", {"x": 40, "y": 40, "width": 240, "height": 120, "appearance": LOOK}),
        (None, "select.set", {"ids": ["$dot"]}),
    ],
    "object-petal": [
        NEW,
        ("petal", "shape.ellipse", {"x": 150, "y": 20, "width": 20, "height": 50, "appearance": solid("#3B5BDB")}),
        (None, "select.set", {"ids": ["$petal"]}),
    ],
    # an arc and four small arrowheads above it, then the same attached to the arc
    "object-arc": [
        NEW,
        ("arc", "path.create", {"d": "M40 160 C80 40 240 40 280 160", "appearance": {"fill": None, "stroke": "#3B5BDB", "width": 2}}),
        ("m1", "path.create", {"d": "M20 20 L36 27 L20 34 Z", "appearance": solid("#E03131")}),
        ("m2", "path.create", {"d": "M60 20 L76 27 L60 34 Z", "appearance": solid("#E03131")}),
        ("m3", "path.create", {"d": "M100 20 L116 27 L100 34 Z", "appearance": solid("#E03131")}),
        ("m4", "path.create", {"d": "M140 20 L156 27 L140 34 Z", "appearance": solid("#E03131")}),
        (None, "select.set", {"ids": ["$arc", "$m1", "$m2", "$m3", "$m4"]}),
    ],
    "object-onpath": [
        NEW,
        ("arc", "path.create", {"d": "M40 160 C80 40 240 40 280 160", "appearance": {"fill": None, "stroke": "#3B5BDB", "width": 2}}),
        ("m1", "path.create", {"d": "M20 20 L36 27 L20 34 Z", "appearance": solid("#E03131")}),
        ("m2", "path.create", {"d": "M60 20 L76 27 L60 34 Z", "appearance": solid("#E03131")}),
        ("m3", "path.create", {"d": "M100 20 L116 27 L100 34 Z", "appearance": solid("#E03131")}),
        ("m4", "path.create", {"d": "M140 20 L156 27 L140 34 Z", "appearance": solid("#E03131")}),
        ("group", "object.onPath.attach", {"path": "$arc", "ids": ["$m1", "$m2", "$m3", "$m4"]}),
        (None, "select.set", {"ids": ["$group"]}),
    ],
}
FIXTURE_NOTES = {
    "wide": "a new 540 × 200 pt document",
    "object-arrow": "an arrow, selected, over a dashed outline of where it starts",
    "object-row": "a rectangle, a circle and a hexagon in a row, selected",
    "object-stack": "three overlapping squares: red at the back, yellow, blue in front",
    "object-bars": "back to front: a red bar, upright yellow, blue and green bars across it, a navy bar across them",
    "object-overlap": "an overlapping rectangle and circle, selected",
    "object-pair": "a small red circle and a larger blue square, selected",
    "object-grid": "a 4 × 6 rectangular grid, selected",
    "object-image": "a landscape drawn with shapes, rasterized to an image",
    "object-mask": "four colour stripes with a circle on top, all selected",
    "object-blend": "a red circle blended into a blue square in 6 steps",
    "object-wrap": "area type filled with placeholder text, and a circle above it, selected",
    "object-tile": "a small dot, selected, and a panel",
    "object-petal": "a narrow ellipse, selected",
    "object-arc": "an arc and four small arrowheads, all selected",
    "object-onpath": "four arrowheads attached to an arc (Objects on Path), selected",
}

SEL_RECT = ("select.set", {"ids": ["$rect"]})
SEL_ALL = ("select.all", {})
SEL_BLEND = ("select.set", {"ids": ["$blend"]})


def ex(title, calls, fixture="blank", picture=True):
    d = {"title": title, "calls": calls}
    if fixture != "blank":
        d["fixture"] = fixture
    if not picture:
        d["picture"] = False
    return d


def arrow(title, *calls, picture=True):
    return ex(title, list(calls), "object-arrow", picture)


def pathfinder(op, title):
    return ex(title, [(f"object.pathfinder.{op}", {})], "object-overlap")


EXAMPLES = {
    # ---------------------------------------------------------------- transforms
    "object.transform": arrow("Shear an arrow with a matrix",
                              ("object.transform", {"matrix": [1, 0, -0.4, 1, 40, 0]})),
    "object.move": arrow("Move an arrow 50 pt right and 30 pt down", ("object.move", {"dx": 50, "dy": 30})),
    "object.rotate": arrow("Rotate an arrow by 90°", ("object.rotate", {"angle": 90})),
    "object.scale": arrow("Scale an arrow to 70%", ("object.scale", {"sx": 70})),
    "object.reflect": arrow("Reflect an arrow across a vertical axis", ("object.reflect", {"axis": "vertical"})),
    "object.shear": arrow("Shear an arrow by 25°", ("object.shear", {"angle": 25, "axis": "horizontal"})),
    "object.transformAgain": arrow("Repeat a rotated copy twice",
                                   ("object.rotate", {"angle": 20, "copy": True}),
                                   ("object.transformAgain", {}),
                                   ("object.transformAgain", {})),
    "object.nudge": arrow("Nudge an arrow by ten increments", ("object.nudge", {"dx": 1, "dy": 1, "big": True})),
    "object.transformEach": ex("Rotate and shrink each object about its own centre", [
        ("object.transformEach", {"scaleH": 75, "scaleV": 75, "rotate": 30})], "object-row"),
    "object.setBounds": arrow("Stretch an arrow to 180 pt wide",
                              ("object.setBounds", {"width": 180, "reference": 4, "proportional": False})),
    "object.distort": arrow("Distort an arrow into a trapezoid", ("object.distort", {
        "corners": [[115, 75], [205, 50], [205, 150], [115, 125]]})),
    "object.resetBoundingBox": arrow("Square a rotated arrow's bounding box",
                                     ("object.rotate", {"angle": 30}),
                                     ("object.resetBoundingBox", {})),
    # ---------------------------------------------------------------- arrange
    "object.arrange.bringToFront": ex("Bring the red bar, at the back, to the front: over all three upright bars", [
        ("select.set", {"ids": ["$red"]}), ("object.arrange.bringToFront", {})], "object-bars"),
    "object.arrange.bringForward": ex("Bring the red bar forward one step: over the yellow bar only", [
        ("select.set", {"ids": ["$red"]}), ("object.arrange.bringForward", {})], "object-bars"),
    "object.arrange.sendBackward": ex("Send the navy bar, in front, back one step: under the green bar only", [
        ("select.set", {"ids": ["$navy"]}), ("object.arrange.sendBackward", {})], "object-bars"),
    "object.arrange.sendToBack": ex("Send the navy bar, in front, to the back: under all three upright bars", [
        ("select.set", {"ids": ["$navy"]}), ("object.arrange.sendToBack", {})], "object-bars"),
    "object.arrange.sendToCurrentLayer": ex("Move the blue bar to a new top layer, over the navy bar", [
        ("select.set", {"ids": ["$c"]}),
        ("top", "layer.new", {"name": "Top"}),
        ("layer.setCurrent", {"id": "$top"}),
        ("object.arrange.sendToCurrentLayer", {})], "object-bars"),
    # ---------------------------------------------------------------- group, lock, hide
    "object.group": ex("Group a rectangle and a circle", [
        ("select.set", {"ids": ["$rect", "$circle"]}), ("object.group", {})], "shapes"),
    "object.ungroup": ex("Ungroup, then move the circle on its own", [
        ("select.set", {"ids": ["$rect", "$circle"]}), ("object.group", {}), ("object.ungroup", {}),
        ("select.set", {"ids": ["$circle"]}), ("object.move", {"dx": -30, "dy": 50})], "shapes"),
    "object.lock": ex("Lock the rectangle, then move everything", [
        SEL_RECT, ("object.lock", {}), SEL_ALL, ("object.move", {"dx": 0, "dy": 50})], "shapes"),
    "object.unlockAll": ex("Unlock every locked object", [
        SEL_RECT, ("object.lock", {}), ("object.unlockAll", {})], "shapes", picture=False),
    "object.hide": ex("Hide the circle", [("select.set", {"ids": ["$circle"]}), ("object.hide", {})], "shapes"),
    "object.showAll": ex("Show every hidden object", [
        # before: the circle hidden (its place dashed, left); after Show All (right)
        ("shape.rectangle", {"x": 20, "y": 50, "width": 100, "height": 70, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("shape.ellipse", {"x": 150, "y": 45, "width": 80, "height": 80, "appearance": {"fill": None, "stroke": "#ADB5BD", "width": 1, "dash": [4, 3]}}),
        ("shape.rectangle", {"x": 300, "y": 50, "width": 100, "height": 70, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("shape.ellipse", {"x": 430, "y": 45, "width": 80, "height": 80, "appearance": {"fill": "#1EAAF3", "stroke": None}}),
        ("object.hide", {}),
        ("object.showAll", {}),
        ("text.create", {"x": 80, "y": 172, "text": "circle hidden", "size": 12, "color": "#62667E"}),
        ("text.create", {"x": 365, "y": 172, "text": "after Show All", "size": 12, "color": "#62667E"}),
        ("select.none", {})], "wide"),
    "object.lock.above": ex("Lock the squares above the back one", [
        ("select.set", {"ids": ["$a"]}), ("object.lock.above", {})], "object-stack", picture=False),
    "object.lock.otherLayers": ex("Lock every other layer", [
        ("layer.new", {"name": "Notes"}),
        ("note", "text.create", {"x": 40, "y": 30, "text": "Draft"}),
        ("select.set", {"ids": ["$note"]}),
        ("object.lock.otherLayers", {})], "shapes", picture=False),
    "object.hide.above": ex("Hide the squares above the back one", [
        ("select.set", {"ids": ["$a"]}), ("object.hide.above", {})], "object-stack"),
    "object.hide.otherLayers": ex("Hide every other layer", [
        ("layer.new", {"name": "Notes"}),
        ("note", "text.create", {"x": 40, "y": 30, "text": "Draft"}),
        ("select.set", {"ids": ["$note"]}),
        ("object.hide.otherLayers", {})], "shapes"),
    # ---------------------------------------------------------------- compound paths, clipping masks, isolation
    "object.compoundPath.make": ex("Punch a hole with a compound path", [
        ("shape.rectangle", {"x": 80, "y": 30, "width": 160, "height": 140, "appearance": solid("#3B5BDB")}),
        ("shape.ellipse", {"x": 120, "y": 60, "width": 80, "height": 80, "appearance": solid("#1EAAF3")}),
        ("select.all", {}),
        ("object.compoundPath.make", {}),
        ("path.setFillRule", {"rule": "evenOdd"})]),
    "object.compoundPath.release": ex("Release a compound path", [
        ("shape.rectangle", {"x": 80, "y": 30, "width": 160, "height": 140, "appearance": solid("#3B5BDB")}),
        ("hole", "shape.ellipse", {"x": 120, "y": 60, "width": 80, "height": 80, "appearance": solid("#1EAAF3")}),
        ("select.all", {}),
        ("object.compoundPath.make", {}),
        ("object.compoundPath.release", {}),
        ("select.set", {"ids": ["$hole"]}),
        ("paint.setFill", {"color": "#FAB005"})]),
    "object.clippingMask.make": ex("Clip stripes to a circle", [("object.clippingMask.make", {})], "object-mask"),
    "object.clippingMask.release": ex("Release a clipping mask", [
        ("object.clippingMask.make", {}), ("object.clippingMask.release", {})], "object-mask"),
    "object.clippingMask.editContents": ex("Select the clipped art", [
        ("object.clippingMask.make", {}), ("object.clippingMask.editContents", {})], "object-mask", picture=False),
    "object.clippingMask.editMask": ex("Select the clipping path", [
        ("object.clippingMask.make", {}), ("object.clippingMask.editMask", {})], "object-mask", picture=False),
    "object.isolate": ex("Isolate a group", [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("group", "object.group", {}),
        ("object.isolate", {"id": "$group"})], "shapes", picture=False),
    "object.exitIsolation": ex("Leave isolation mode", [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("group", "object.group", {}),
        ("object.isolate", {"id": "$group"}),
        ("object.exitIsolation", {})], "shapes", picture=False),
    "object.setProps": ex("Make the middle square 60% opaque and multiply", [
        ("object.setProps", {"ids": ["$b"], "name": "Overlay", "opacity": 60, "blend": "Multiply"})],
        "object-stack"),
    # ---------------------------------------------------------------- align, distribute
    "object.align": ex("Align three shapes along their tops", [("object.align", {"vertical": "top"})], "object-row"),
    "object.distribute": ex("Distribute three shapes by their vertical centres", [
        ("object.distribute", {"vertical": "center"})], "object-row"),
    "object.distributeSpacing": ex("Space three shapes 20 pt apart", [
        ("object.distributeSpacing", {"axis": "horizontal", "spacing": 20})], "object-row"),
    # ---------------------------------------------------------------- live shapes
    "object.expandShape": ex("Turn a live rectangle into a plain path", [
        SEL_RECT, ("object.expandShape", {})], "shapes", picture=False),
    "object.setLiveShape": ex("Round a rectangle's corners", [
        SEL_RECT, ("object.setLiveShape", {"radius": 18})], "shapes"),
    "object.shape.convertToShape": ex("Turn a rectangular path into a live rectangle", [
        ("path.create", {"anchors": [{"x": 60, "y": 50}, {"x": 260, "y": 50}, {"x": 260, "y": 150},
                                     {"x": 60, "y": 150}], "closed": True, "appearance": LOOK}),
        ("select.all", {}),
        ("object.shape.convertToShape", {})], picture=False),
    # ---------------------------------------------------------------- pathfinder
    "object.pathfinder.unite": pathfinder("unite", "Unite a rectangle and a circle"),
    "object.pathfinder.minusFront": pathfinder("minusFront", "Subtract the circle from the rectangle"),
    "object.pathfinder.intersect": pathfinder("intersect", "Keep where the shapes overlap"),
    "object.pathfinder.exclude": pathfinder("exclude", "Remove where the shapes overlap"),
    "object.pathfinder.divide": ex("Divide two shapes into pieces, pulled apart", [
        ("object.pathfinder.divide", {}),
        ("object.ungroup", {}),
        ("object.transformEach", {"scaleH": 88, "scaleV": 88})], "object-overlap"),
    "object.pathfinder.trim": ex("Trim hidden parts, pulled apart", [
        ("object.pathfinder.trim", {}),
        ("object.ungroup", {}),
        ("object.transformEach", {"scaleH": 88, "scaleV": 88})], "object-overlap"),
    "object.pathfinder.merge": pathfinder("merge", "Merge two shapes"),
    "object.pathfinder.crop": pathfinder("crop", "Crop the rectangle to the circle"),
    "object.pathfinder.outline": pathfinder("outline", "Outline two shapes into segments"),
    "object.pathfinder.minusBack": pathfinder("minusBack", "Subtract the rectangle from the circle"),
    # ---------------------------------------------------------------- paths
    "object.path.outlineStroke": ex("Outline a thick stroke and repaint it", [
        ("shape.spiral", {"cx": 160, "cy": 100, "radius": 80, "decay": 80, "segments": 10,
                          "appearance": {"stroke": "#3B5BDB", "width": 12, "fill": None}}),
        ("select.all", {}),
        ("object.path.outlineStroke", {}),
        ("paint.setFill", {"color": "#DDEFFA"}),
        ("paint.setStroke", {"color": "#3B5BDB"})]),
    "object.path.offsetPath": ex("Offset a rectangle outwards by 14 pt", [
        SEL_RECT,
        ("outer:ids", "object.path.offsetPath", {"offset": 14, "joins": "round"}),
        ("select.set", {"ids": "$outer"}),
        ("paint.setFill", {"color": "#DDEFFA"}),
        ("object.arrange.sendToBack", {})], "shapes"),
    "object.path.simplify": ex("Smooth a noisy line (grey: before)", [
        ("path.create", {"anchors": NOISY, "appearance": {"stroke": "#ADB5BD", "width": 1.5, "fill": None}}),
        ("line", "path.create", {"anchors": NOISY, "appearance": {"stroke": "#3B5BDB", "width": 2, "fill": None}}),
        ("select.set", {"ids": ["$line"]}),
        ("object.path.simplify", {"tolerance": 8, "cornerAngle": 180})]),
    "object.path.addAnchorPoints": ex("Add an anchor between each pair", [
        SEL_RECT, ("object.path.addAnchorPoints", {})], "shapes", picture=False),
    "object.path.divideObjectsBelow": ex("Cut two shapes along a zigzag", [
        ("cut", "path.create", {"anchors": [{"x": 20, "y": 80}, {"x": 100, "y": 120}, {"x": 180, "y": 70},
                                            {"x": 300, "y": 110}],
                                "appearance": {"stroke": "#000000", "width": 1, "fill": None}}),
        ("select.set", {"ids": ["$cut"]}),
        ("object.path.divideObjectsBelow", {})], "shapes"),
    "object.path.splitIntoGrid": ex("Split a rectangle into a 2 × 3 grid", [
        ("shape.rectangle", {"x": 40, "y": 30, "width": 240, "height": 140, "appearance": solid("#3B5BDB")}),
        ("select.all", {}),
        ("object.path.splitIntoGrid", {"rows": 2, "columns": 3, "gutter": 10})]),
    "object.path.cleanUp": ex("Remove stray points and unpainted objects", [
        ("path.create", {"anchors": [{"x": 50, "y": 50}]}),
        ("shape.rectangle", {"x": 200, "y": 40, "width": 60, "height": 60,
                             "appearance": {"fill": None, "stroke": None}}),
        ("object.path.cleanUp", {})], "shapes", picture=False),
    # ---------------------------------------------------------------- raster and images
    "object.rasterize": ex("Rasterize two shapes at 36 ppi", [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("object.rasterize", {"ppi": 36})], "shapes"),
    "object.createObjectMosaic": ex("Turn an image into a 16 × 12 tile mosaic", [
        ("select.set", {"ids": ["$photo"]}),
        ("object.createObjectMosaic", {"columns": 16, "rows": 12, "spacingX": 1, "spacingY": 1,
                                       "deleteRaster": True})], "object-image"),
    "object.cropImage": ex("Crop an image to its right half", [
        ("select.set", {"ids": ["$photo"]}),
        ("object.cropImage", {"rect": [160, 30, 100, 140]})], "object-image"),
    "object.vectorHalftone": ex("Turn an image into halftone dots", [
        ("select.set", {"ids": ["$photo"]}),
        ("object.vectorHalftone", {"shape": "circle", "frequency": 18, "color": "#1B2A4A"})], "object-image"),
    "object.createTrimMarks": ex("Trim marks round a rectangle", [
        SEL_RECT, ("object.createTrimMarks", {"offset": 6, "length": 14, "weight": 0.5})], "shapes"),
    # ---------------------------------------------------------------- objects on path
    "object.onPath.attach": ex("Attach four arrowheads to an arc", [("object.onPath.attach", {})], "object-arc"),
    "object.onPath.options": ex("Space the arrowheads 40 pt apart, 8 pt above the arc", [
        ("object.onPath.options", {"spacing": 40, "start": 60, "offset": 8})], "object-onpath"),
    "object.onPath.place": ex("Stand the arrowheads at fixed shares of the arc's length", [
        ("object.onPath.place", {"positions": [0.1, 0.3, 0.7, 0.9], "fractions": True})], "object-onpath"),
    "object.onPath.moveMember": ex("Slide the last arrowhead back along the arc", [
        ("object.onPath.moveMember", {"member": "$m4", "by": -60})], "object-onpath"),
    "object.onPath.slide": ex("Slide every arrowhead 30 pt along the arc", [
        ("object.onPath.options", {"spacing": 40}),
        ("object.onPath.slide", {"by": 30})], "object-onpath"),
    "object.onPath.detach": ex("Take one arrowhead off the arc", [
        ("object.onPath.detach", {"member": "$m2"})], "object-onpath"),
    "object.onPath.release": ex("Release the arrowheads, then move the arc: they stay where they were", [
        ("object.onPath.release", {}),
        ("select.set", {"ids": ["$arc"]}), ("object.move", {"dx": 0, "dy": 30})], "object-onpath"),
    "object.onPath.info": ex("Where each arrowhead sits", [("object.onPath.info", {})], "object-onpath", picture=False),
    # ---------------------------------------------------------------- blends
    "object.blend.make": ex("Blend a circle into a square in 6 steps", [
        ("object.blend.make", {"steps": 6})], "object-pair"),
    "object.blend.release": ex("Release a blend", [SEL_BLEND, ("object.blend.release", {})], "object-blend"),
    "object.blend.options": ex("Set a blend to 3 steps", [
        SEL_BLEND, ("object.blend.options", {"spacing": "steps", "steps": 3})], "object-blend"),
    "object.blend.expand": ex("Expand a blend into a group", [SEL_BLEND, ("object.blend.expand", {})], "object-blend"),
    "object.blend.replaceSpine": ex("Run a blend along a curve", [
        ("curve", "path.create", {"anchors": [{"x": 40, "y": 160, "out": [120, 0]},
                                              {"x": 270, "y": 100, "in": [180, 200]}],
                                  "appearance": {"stroke": "#000000", "width": 1, "fill": None}}),
        ("select.set", {"ids": ["$blend", "$curve"]}),
        ("object.blend.replaceSpine", {})], "object-blend"),
    "object.blend.reverseSpine": ex("Swap the ends of a blend", [
        SEL_BLEND, ("object.blend.reverseSpine", {})], "object-blend"),
    "object.blend.info": ex("Read a blend's options", [SEL_BLEND, ("object.blend.info", {})], "object-blend",
                            picture=False),
    "object.blend.spine.moveAnchor": ex("Bend a blend's spine", [
        SEL_BLEND,
        ("object.blend.spine.addAnchor", {"x": 150, "y": 100}),
        ("object.blend.spine.moveAnchor", {"anchor": 1, "x": 150, "y": 30})], "object-blend"),
    "object.blend.spine.addAnchor": ex("Add a point to a blend's spine", [
        SEL_BLEND, ("object.blend.spine.addAnchor", {"x": 150, "y": 100})], "object-blend", picture=False),
    "object.blend.spine.removeAnchor": ex("Remove a point from a blend's spine", [
        SEL_BLEND,
        ("object.blend.spine.addAnchor", {"x": 150, "y": 100}),
        ("object.blend.spine.removeAnchor", {"anchor": 1})], "object-blend", picture=False),
    "object.blend.reverseFrontToBack": ex("Reverse the stacking of a blend", [
        ("shape.rectangle", {"x": 40, "y": 40, "width": 110, "height": 110, "appearance": solid("#E03131")}),
        ("shape.rectangle", {"x": 170, "y": 50, "width": 110, "height": 110, "appearance": solid("#3B5BDB")}),
        ("select.all", {}),
        ("object.blend.make", {"steps": 4}),
        ("object.blend.reverseFrontToBack", {})]),
    # ---------------------------------------------------------------- envelopes
    "object.envelope.makeWithWarp": ex("Bend a grid with an arc warp", [
        ("object.envelope.makeWithWarp", {"style": "arc", "bend": 40})], "object-grid"),
    "object.envelope.makeWithMesh": ex("Envelope a grid with a mesh and pull its centre", [
        ("env", "object.envelope.makeWithMesh", {"rows": 2, "cols": 2}),
        ("object.envelope.setMeshPoint", {"id": "$env", "index": 4, "x": 190, "y": 70})], "object-grid"),
    "object.envelope.makeWithTopObject": ex("Fit a grid into an ellipse", [
        ("shape.ellipse", {"x": 70, "y": 30, "width": 180, "height": 140, "appearance": LOOK}),
        ("select.all", {}),
        ("object.envelope.makeWithTopObject", {})], "object-grid"),
    "object.envelope.resetWithWarp": ex("Change an arc warp to a flag", [
        ("object.envelope.makeWithWarp", {"style": "arc", "bend": 40}),
        ("object.envelope.resetWithWarp", {"style": "flag", "bend": 40})], "object-grid"),
    "object.envelope.resetWithMesh": ex("Turn a warp envelope into a mesh", [
        ("object.envelope.makeWithWarp", {"style": "bulge", "bend": 40}),
        ("object.envelope.resetWithMesh", {"rows": 3, "cols": 3, "maintainShape": True})], "object-grid"),
    "object.envelope.info": ex("Read an envelope's settings", [
        ("object.envelope.makeWithWarp", {"style": "wave", "bend": 30}),
        ("object.envelope.info", {})], "object-grid", picture=False),
    "object.envelope.release": ex("Release an envelope", [
        ("object.envelope.makeWithWarp", {"style": "arc", "bend": 40}),
        ("object.envelope.release", {})], "object-grid"),
    "object.envelope.options": ex("Set an envelope's fidelity", [
        ("object.envelope.makeWithWarp", {"style": "arc", "bend": 40}),
        ("object.envelope.options", {"fidelity": 80, "antiAlias": True})], "object-grid", picture=False),
    "object.envelope.expand": ex("Expand an envelope into paths", [
        ("object.envelope.makeWithWarp", {"style": "fisheye", "bend": 50}),
        ("object.envelope.expand", {})], "object-grid"),
    "object.envelope.editContents": ex("Switch to editing the contents", [
        ("object.envelope.makeWithWarp", {"style": "arc", "bend": 40}),
        ("object.envelope.editContents", {"editing": True})], "object-grid", picture=False),
    "object.envelope.setMeshPoint": ex("Pull a corner of a mesh envelope", [
        ("env", "object.envelope.makeWithMesh", {"rows": 2, "cols": 2}),
        ("object.envelope.setMeshPoint", {"id": "$env", "index": 0, "x": 40, "y": 15})], "object-grid"),
    # ---------------------------------------------------------------- gradient meshes
    "object.mesh.create": ex("Turn a rectangle into a gradient mesh with a highlight", [
        SEL_RECT, ("object.mesh.create", {"rows": 3, "cols": 3, "appearance": "center", "highlight": 80})],
        "shapes"),
    "object.mesh.setPointColor": ex("Colour two corner points of a mesh", [
        SEL_RECT,
        ("object.mesh.create", {"rows": 2, "cols": 2}),
        ("object.mesh.setPointColor", {"id": "$rect", "index": 0, "color": "#E03131"}),
        ("object.mesh.setPointColor", {"id": "$rect", "index": 8, "color": "#FAB005"})], "shapes"),
    "object.mesh.movePoint": ex("Move the centre point of a mesh", [
        SEL_RECT,
        ("object.mesh.create", {"rows": 2, "cols": 2}),
        ("object.mesh.setPointColor", {"id": "$rect", "index": 4, "color": "#FAB005"}),
        ("object.mesh.movePoint", {"id": "$rect", "index": 4, "x": 110, "y": 70})], "shapes"),
    "object.mesh.addLine": ex("Add a yellow mesh point", [
        SEL_RECT,
        ("object.mesh.create", {"rows": 1, "cols": 1}),
        ("object.mesh.addLine", {"id": "$rect", "x": 100, "y": 80, "color": "#FAB005"})], "shapes"),
    "object.mesh.deletePoint": ex("Delete the lines through the yellow mesh point", [
        SEL_RECT,
        ("object.mesh.create", {"rows": 3, "cols": 3}),
        ("object.mesh.setPointColor", {"id": "$rect", "index": 5, "color": "#FAB005"}),
        ("object.mesh.setPointColor", {"id": "$rect", "index": 10, "color": "#E03131"}),
        ("object.mesh.deletePoint", {"id": "$rect", "index": 5})], "shapes"),
    "object.mesh.expand": ex("Expand a mesh into flat pieces", [
        SEL_RECT,
        ("object.mesh.create", {"rows": 3, "cols": 3, "appearance": "center", "highlight": 80}),
        ("object.mesh.expand", {})], "shapes"),
    "object.convertDocumentColorMode": ex("Switch the document to CMYK", [
        ("object.convertDocumentColorMode", {"mode": "cmyk"})], "shapes", picture=False),
    # ---------------------------------------------------------------- text wrap
    "object.textWrap.make": ex("Wrap text round a circle", [("object.textWrap.make", {"offset": 8})], "object-wrap"),
    "object.textWrap.release": ex("Stop wrapping text round a circle", [
        ("object.textWrap.make", {"offset": 8}), ("object.textWrap.release", {})], "object-wrap"),
    "object.textWrap.options": ex("Widen the wrap offset to 18 pt", [
        ("object.textWrap.make", {"offset": 8}), ("object.textWrap.options", {"offset": 18})], "object-wrap"),
    # ---------------------------------------------------------------- pixels and brushes
    "object.makePixelPerfect": ex("Snap a rectangle to the pixel grid", [
        ("shape.rectangle", {"x": 40.3, "y": 50.7, "width": 100.4, "height": 70.2, "appearance": LOOK}),
        ("select.all", {}),
        ("object.makePixelPerfect", {})], picture=False),
    "object.expandBrush": ex("Expand a brushed path into art", [
        ("path.curvature", {"points": [{"x": 40, "y": 140}, {"x": 120, "y": 60}, {"x": 200, "y": 140},
                                       {"x": 280, "y": 60}]}),
        ("select.all", {}),
        ("brush.apply", {"name": "Arrow"}),
        ("object.expandBrush", {})]),
    # ---------------------------------------------------------------- patterns
    "object.pattern.make": ex("Fill a panel with a dot pattern", [
        ("object.pattern.make", {"name": "Dots", "width": 24, "height": 24, "edit": False}),
        ("edit.clear", {"ids": ["$dot"]}),
        ("select.set", {"ids": ["$panel"]}),
        ("paint.setFill", {"swatch": "Dots"})], "object-tile"),
    "object.pattern.edit": ex("Open a pattern for editing", [
        ("object.pattern.make", {"name": "Dots", "width": 24, "height": 24, "edit": False}),
        ("object.pattern.edit", {"name": "Dots"})], "object-tile", picture=False),
    "object.pattern.done": ex("Finish editing a pattern", [
        ("object.pattern.make", {"name": "Dots", "width": 24, "height": 24}),
        ("object.pattern.done", {}),
        ("select.set", {"ids": ["$panel"]}),
        ("paint.setFill", {"swatch": "Dots"})], "object-tile"),
    "object.pattern.cancel": ex("Discard pattern edits", [
        ("object.pattern.make", {"name": "Dots", "width": 24, "height": 24}),
        ("object.pattern.cancel", {})], "object-tile", picture=False),
    "object.pattern.saveCopy": ex("Save the pattern being edited as a copy", [
        ("object.pattern.make", {"name": "Dots", "width": 24, "height": 24}),
        ("object.pattern.saveCopy", {"name": "Dots copy"}),
        ("object.pattern.done", {})], "object-tile", picture=False),
    # ---------------------------------------------------------------- repeats
    "object.repeat.radial": ex("Repeat a petal round a circle", [
        ("object.repeat.radial", {"instances": 10, "radius": 55})], "object-petal"),
    "object.repeat.grid": ex("Repeat a petal in a 3 × 4 grid", [
        ("object.repeat.grid", {"rows": 3, "cols": 4, "hSpacing": 20, "vSpacing": 10})], "object-petal"),
    "object.repeat.mirror": ex("Mirror a petal", [("object.repeat.mirror", {"angle": 60, "offset": 10})],
                               "object-petal"),
    "object.repeat.step": ex("A petal stepped round into a spiral", [
        ("object.repeat.step", {"copies": 16, "dx": 30, "rotate": -32, "scale": 0.9}),
        ("object.repeat.options", {"endOpacity": 30})], "object-petal"),
    "object.repeat.release": ex("Release a radial repeat", [
        ("object.repeat.radial", {"instances": 10, "radius": 55}), ("object.repeat.release", {})], "object-petal"),
    "object.repeat.options": ex("Change a radial repeat to 16 instances", [
        ("object.repeat.radial", {"instances": 10, "radius": 55}),
        ("object.repeat.options", {"instances": 16})], "object-petal"),
    "object.repeat.expand": ex("Expand a radial repeat, then shrink each petal on its own", [
        ("object.repeat.radial", {"instances": 10, "radius": 55}), ("object.repeat.expand", {}),
        ("object.ungroup", {}), ("object.transformEach", {"scaleH": 55, "scaleV": 55})], "object-petal"),
    # ---------------------------------------------------------------- warps
    "object.liquify": ex("Twirl a grid", [
        ("object.liquify", {"tool": "twirl", "points": [[160, 100]] * 4, "diameter": 160, "intensity": 1, "rate": 90})],
        "object-grid"),
    "object.puppetWarp": arrow("Bend an arrow's head down with pins", ("object.puppetWarp", {
        "pins": [[110, 100], [160, 100], [205, 100]], "moved": [[110, 100], [160, 100], [195, 140]]})),
    "object.puppetWarp.pins": arrow("Read the automatic pins", ("object.puppetWarp.pins", {}), picture=False),
    # ---------------------------------------------------------------- print, flatten, expand
    "object.setOverprint": ex("Make the circle's fill overprint", [
        ("select.set", {"ids": ["$circle"]}), ("object.setOverprint", {"fill": True})], "shapes", picture=False),
    "object.flattenTransparency": ex("Flatten a transparent overlap", [
        ("object.setProps", {"ids": ["$b"], "opacity": 60}),
        ("select.all", {}),
        ("object.flattenTransparency", {"preset": "high"})], "object-stack"),
    "object.expand": ex("Expand a stroke into a filled outline", [
        ("shape.ellipse", {"x": 100, "y": 40, "width": 120, "height": 120,
                           "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 10}}),
        ("select.all", {}),
        ("object.expand", {"stroke": True})], picture=False),
    "object.expand.info": ex("See what Expand would change", [
        SEL_RECT, ("object.expand.info", {})], "shapes", picture=False),
    # ---------------------------------------------------------------- slices
    "object.slice.make": ex("Make the rectangle an object slice", [
        SEL_RECT, ("object.slice.make", {})], "shapes", picture=False),
    "object.slice.release": ex("Release a slice", [
        SEL_RECT, ("object.slice.make", {}), ("select.object.slices", {}), ("object.slice.release", {})],
        "shapes", picture=False),
    "object.slice.fromGuides": ex("Slice the artboard along guides", [
        ("guide.add", {"vertical": True, "pos": 110}),
        ("guide.add", {"vertical": True, "pos": 210}),
        ("guide.add", {"vertical": False, "pos": 70}),
        ("guide.add", {"vertical": False, "pos": 130}),
        ("object.slice.fromGuides", {})], picture=False),
    "object.slice.fromSelection": ex("A slice over the selection", [
        ("select.set", {"ids": ["$rect", "$circle"]}), ("object.slice.fromSelection", {})], "shapes",
        picture=False),
    "object.slice.duplicate": ex("Duplicate a slice", [
        ("object.slice.create", {"x": 20, "y": 20, "width": 100, "height": 60}),
        ("object.slice.duplicate", {"dx": 120, "dy": 0})], picture=False),
    "object.slice.combine": ex("Combine two slices", [
        ("s1", "object.slice.create", {"x": 20, "y": 20, "width": 100, "height": 60}),
        ("s2", "object.slice.create", {"x": 140, "y": 60, "width": 100, "height": 60}),
        ("object.slice.select", {"slices": ["$s1", "$s2"]}),
        ("object.slice.combine", {})], picture=False),
    "object.slice.divide": ex("Divide a slice into a 2 × 3 grid", [
        ("object.slice.create", {"x": 20, "y": 20, "width": 240, "height": 120}),
        ("object.slice.divide", {"rows": 2, "columns": 3})], picture=False),
    "object.slice.deleteAll": ex("Delete every slice", [
        ("object.slice.create", {"x": 20, "y": 20, "width": 100, "height": 60}),
        ("object.slice.create", {"x": 140, "y": 60, "width": 100, "height": 60}),
        ("object.slice.deleteAll", {})], picture=False),
    "object.slice.options": ex("Name a slice and give it a link", [
        ("object.slice.create", {"x": 20, "y": 20, "width": 100, "height": 60}),
        ("object.slice.options", {"name": "header", "url": "https://example.com", "alt": "Header"})],
        picture=False),
    "object.slice.clipToArtboard": ex("Turn off Clip to Artboard", [
        ("object.slice.clipToArtboard", {"on": False})], picture=False),
    "object.slice.create": ex("Draw a user slice", [
        ("object.slice.create", {"x": 20, "y": 20, "width": 100, "height": 60})], picture=False),
    "object.slice.setRect": ex("Resize a user slice", [
        ("slice", "object.slice.create", {"x": 20, "y": 20, "width": 100, "height": 60}),
        ("object.slice.setRect", {"id": "$slice", "x": 40, "y": 40, "width": 200, "height": 80})], picture=False),
    "object.slice.move": ex("Move a slice 30 pt right", [
        ("slice", "object.slice.create", {"x": 20, "y": 20, "width": 100, "height": 60}),
        ("object.slice.move", {"slices": ["$slice"], "dx": 30, "dy": 0})], picture=False),
    "object.slice.delete": ex("Delete a slice", [
        ("slice", "object.slice.create", {"x": 20, "y": 20, "width": 100, "height": 60}),
        ("object.slice.delete", {"slices": ["$slice"]})], picture=False),
    "object.slice.select": ex("Select a slice", [
        ("slice", "object.slice.create", {"x": 20, "y": 20, "width": 100, "height": 60}),
        ("select.none", {}),
        ("object.slice.select", {"slices": ["$slice"]})], picture=False),
}

# Looked at: the copy flows round the circle, so the text frame's box overlapping the circle is the point.
for _k in ("object.textWrap.make", "object.textWrap.options", "object.textWrap.release"):
    EXAMPLES[_k]["lint_ok"] = "the copy flows round the circle: the text frame's box overlaps it by design"
