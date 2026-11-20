"""Examples for the select.* commands. The selection itself is not drawn, so most examples paint what got
selected orange afterwards to show which objects it holds."""

import math

HL = "#F08C00"
NAVY, RED, BLUE, GREY = "#1B2A6B", "#C92A2A", "#3B5BDB", "#CED4DA"
GREY2 = "#BCC3CB"
GREYD = "#868E96"  # a grey close to GREY: the Magic Wand's tolerance takes it, Same Fill Color does not


def look(fill, stroke, width):
    return {"fill": fill, "stroke": stroke, "width": width}


FIXTURES = {
    "select-mix": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("a", "shape.rectangle", {"x": 20, "y": 25, "width": 55, "height": 55, "appearance": look(BLUE, NAVY, 2)}),
        ("b", "shape.ellipse", {"x": 95, "y": 25, "width": 55, "height": 55, "appearance": look(BLUE, NAVY, 5)}),
        (None, "transparency.set", {"opacity": 50, "blend": "multiply"}),
        ("c", "shape.rectangle", {"x": 170, "y": 25, "width": 55, "height": 55, "appearance": look(BLUE, RED, 2)}),
        ("h", "shape.star", {"cx": 272.5, "cy": 54, "radius1": 31, "radius2": 14, "points": 5,
                             "appearance": look(BLUE, NAVY, 2)}),
        ("d", "shape.polygon", {"cx": 47.5, "cy": 147.5, "radius": 31, "sides": 6, "appearance": look(GREY, RED, 5)}),
        (None, "transparency.set", {"blend": "multiply"}),
        ("e", "shape.star", {"cx": 122.5, "cy": 149, "radius1": 31, "radius2": 14, "points": 5,
                             "appearance": look(GREY, RED, 2)}),
        (None, "transparency.set", {"opacity": 50}),
        ("f", "shape.ellipse", {"x": 170, "y": 120, "width": 55, "height": 55, "appearance": look(GREY, NAVY, 2)}),
        ("g", "shape.rectangle", {"x": 245, "y": 120, "width": 55, "height": 55, "appearance": look(GREY2, NAVY, 5)}),
        (None, "select.set", {"ids": []}),
    ],
    "select-type": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("t1", "text.create", {"x": 20, "y": 50, "text": "Heading", "size": 34, "font": "Source Serif 4",
                               "appearance": {"fill": NAVY, "stroke": RED, "width": 0.8}}),
        ("t2", "text.create", {"x": 20, "y": 88, "text": "Body text", "size": 20, "font": "Source Sans 3",
                               "appearance": {"fill": NAVY}}),
        ("t3", "text.create", {"x": 20, "y": 120, "text": "Bold lead", "size": 20, "font": "Source Sans 3",
                               "style": "Bold", "appearance": {"fill": GREYD, "stroke": RED, "width": 0.8}}),
        ("t4", "text.create", {"x": 20, "y": 152, "text": "Side note", "size": 20, "font": "Source Sans 3",
                               "appearance": {"fill": GREYD}}),
        ("t5", "text.create", {"x": 20, "y": 184, "text": "Quotation", "size": 20, "font": "Source Serif 4",
                               "appearance": {"fill": GREYD}}),
        ("t6", "text.create", {"x": 170, "y": 30, "text": "Area text flows inside its frame and wraps at the edge.",
                               "size": 14, "font": "Source Sans 3", "area": {"width": 135, "height": 100},
                               "appearance": {"fill": NAVY}}),
        ("box", "shape.rectangle", {"x": 170, "y": 150, "width": 130, "height": 22,
                                    "appearance": look("#DDEFFA", BLUE, 1)}),
        (None, "select.set", {"ids": []}),
    ],
}
DART = [[0, 0], [-34, -13], [-24, 0], [-34, 13]]


def dart(x, y, angle, k):
    c, sn = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    return {"anchors": [{"x": x + k * (c * px - sn * py), "y": y + k * (sn * px + c * py)} for px, py in DART], "closed": True,
            "appearance": look(NAVY, None, 0)}


FIXTURES["select-darts"] = [
    (None, "file.new", {"width": 320, "height": 200}),
    ("d1", "path.create", dart(80, 70, 0, 1.0)),
    ("d2", "path.create", dart(190, 60, 40, 0.8)),
    ("d3", "path.create", dart(270, 140, -70, 1.3)),
    ("d4", "path.create", dart(110, 150, 180, 0.7)),
    ("box", "shape.rectangle", {"x": 170, "y": 120, "width": 40, "height": 40, "appearance": look(GREY, None, 0)}),
    (None, "select.set", {"ids": []}),
]

FIXTURE_NOTES = {
    "select-darts": "four copies of one arrowhead, moved, turned and scaled, and a grey square",
    "select-mix": "eight shapes: blue and grey fills, navy and red strokes of 2 and 5 pt, some at 50 % opacity or Multiply",
    "select-type": "six text objects in two fonts, two styles, three sizes and two colours, one of them area type, and a rectangle",
}

ORANGE = ("paint.setFill", {"color": HL})
# text is thin: selected text also gets an orange outline, so it reads as picked out at a glance
TEXT_HL = [ORANGE, ("paint.setStroke", {"color": HL}), ("stroke.set", {"weight": 0.8})]


def same(cid, title, start, fixture="select-mix"):
    hl = TEXT_HL if fixture == "select-type" else [ORANGE]
    return {"title": title, "fixture": fixture, "calls": [("select.set", {"ids": [start]}), (cid, {}), *hl]}


EXAMPLES = {
    "select.all": {"title": "Select every object", "fixture": "shapes", "calls": [
        ("select.all", {}), ORANGE]},
    "select.allOnArtboard": {"title": "Select everything on the first artboard", "calls": [
        ("shape.rectangle", {"x": 40, "y": 50, "width": 100, "height": 70, "appearance": look(BLUE, None, 0)}),
        ("artboard.new", {"x": 360, "y": 0, "width": 320, "height": 200}),
        ("shape.ellipse", {"x": 180, "y": 50, "width": 80, "height": 80, "appearance": look(BLUE, None, 0)}),
        ("shape.ellipse", {"x": 440, "y": 50, "width": 80, "height": 80, "appearance": look(BLUE, None, 0)}),
        ("select.allOnArtboard", {"artboard": 0}), ORANGE]},
    "select.none": {"title": "Deselect everything", "fixture": "shapes", "picture": False, "calls": [
        ("select.all", {}), ("select.none", {})]},
    "select.reselect": {"title": "Repeat Same Fill Color from a grey shape", "fixture": "select-mix", "calls": [
        ("select.set", {"ids": ["$a"]}), ("select.same.fillColor", {}), ("select.none", {}),
        ("select.set", {"ids": ["$f"]}), ("select.reselect", {}), ORANGE]},
    "select.inverse": {"title": "Select everything except the rectangle", "fixture": "select-mix", "calls": [
        ("select.set", {"ids": ["$a"]}), ("select.inverse", {}), ORANGE]},
    "select.nextAbove": {"title": "Step to the object above", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect"]}), ("select.nextAbove", {}), ORANGE]},
    "select.nextBelow": {"title": "Step to the object below", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$circle"]}), ("select.nextBelow", {}), ORANGE]},
    "select.set": {"title": "Select two objects by id", "fixture": "select-mix", "calls": [
        ("select.set", {"ids": ["$b", "$g"]}), ORANGE]},
    "select.add": {"title": "Add an object to the selection", "fixture": "select-mix", "calls": [
        ("select.set", {"ids": ["$a"]}), ("select.add", {"ids": ["$e"]}), ORANGE]},
    "select.toggle": {"title": "Drop one object from the selection", "fixture": "select-mix", "calls": [
        ("select.all", {}), ("select.toggle", {"id": "$e"}), ORANGE]},
    "select.key": {"title": "Align to a key object", "calls": [
        ("shape.rectangle", {"x": 30, "y": 30, "width": 60, "height": 40, "appearance": look(GREY, None, 0)}),
        ("key", "shape.ellipse", {"x": 130, "y": 70, "width": 60, "height": 60, "appearance": look(BLUE, None, 0)}),
        ("shape.rectangle", {"x": 230, "y": 140, "width": 60, "height": 40, "appearance": look(GREY, None, 0)}),
        ("select.all", {}), ("select.key", {"id": "$key"}),
        ("object.align", {"vertical": "center", "to": "key"})]},
    "select.anchors": {"title": "Select two anchors and move them", "fixture": "shapes", "calls": [
        ("select.anchors", {"id": "$rect", "anchors": [[0, 0], [0, 1]], "mode": "set"}),
        ("path.moveAnchors", {"dx": 30, "dy": 0})]},
    "select.anchorsMany": {"title": "Select anchors on two paths at once", "fixture": "shapes", "calls": [
        ("select.anchorsMany", {"items": [{"id": "$rect", "anchors": [[0, 0]]}, {"id": "$circle", "anchors": [[0, 0]]}]}),
        ("path.moveAnchors", {"dx": 0, "dy": -30})]},
    "select.same.fillColor": same("select.same.fillColor", "Select every object with the same fill", "$a"),
    "select.same.strokeColor": same("select.same.strokeColor", "Select every object with the same stroke colour", "$e"),
    "select.same.strokeWeight": same("select.same.strokeWeight", "Select every object with the same stroke weight", "$b"),
    "select.same.fillAndStroke": same("select.same.fillAndStroke", "Select every object with the same fill and stroke", "$a"),
    "select.same.opacity": same("select.same.opacity", "Select every object with the same opacity", "$b"),
    "select.same.blendingMode": same("select.same.blendingMode", "Select every object with the same blending mode", "$b"),
    "select.same.appearance": same("select.same.appearance", "Select every object with the same appearance", "$a"),
    "select.same.shapeType": same("select.same.shapeType", "Select every object of the same shape", "$b"),
    "select.same.appearanceAttribute": {"title": "Select every object sharing the first object's shadow",
                                        "fixture": "select-mix", "calls": [
        ("select.set", {"ids": ["$c", "$f"]}),
        ("effect.apply", {"effect": "stylize.dropShadow", "params": {"x": 5, "y": 5, "blur": 4, "opacity": 55}}),
        ("select.set", {"ids": ["$c"]}), ("select.same.appearanceAttribute", {}), ORANGE]},
    "select.same.graphicStyle": {"title": "Select every object with the same graphic style", "fixture": "select-mix",
                                 "calls": [
        ("select.set", {"ids": ["$d"]}), ("graphicStyle.new", {"name": "Tile"}),
        ("graphicStyle.apply", {"name": "Tile", "ids": ["$d", "$a"]}),
        ("select.set", {"ids": ["$d"]}), ("select.same.graphicStyle", {}),
        ("transparency.set", {"opacity": 30})]},
    "select.same.symbolInstance": {"title": "Select every instance of the same symbol", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("inst", "symbol.new", {"name": "Dot"}),
        ("symbol.place", {"name": "Dot", "x": 90, "y": 160}),
        ("select.set", {"ids": ["$inst"]}), ("select.same.symbolInstance", {}),
        ("transparency.set", {"opacity": 35})]},
    "select.same.fontFamily": same("select.same.fontFamily", "Select all text in the same font family", "$t2",
                                   "select-type"),
    "select.same.fontFamilyStyle": same("select.same.fontFamilyStyle", "Select all text in the same font and style",
                                        "$t2", "select-type"),
    "select.same.fontFamilyStyleSize": same("select.same.fontFamilyStyleSize",
                                            "Select all text in the same font, style and size", "$t2", "select-type"),
    "select.same.fontSize": same("select.same.fontSize", "Select all text of the same size", "$t2", "select-type"),
    "select.same.textFillColor": same("select.same.textFillColor", "Select all text with the same fill",
                                      "$t2", "select-type"),
    "select.same.textStrokeColor": same("select.same.textStrokeColor", "Select all text with the same stroke",
                                        "$t1", "select-type"),
    "select.font": {"title": "Select the text set in one font", "fixture": "select-type", "calls": [
        ("select.font", {"family": "Source Serif 4"}), *TEXT_HL]},
    "select.object.allOnSameLayers": {"title": "Select everything on the same layer", "calls": [
        ("a", "shape.rectangle", {"x": 30, "y": 40, "width": 70, "height": 50, "appearance": look(BLUE, None, 0)}),
        ("shape.ellipse", {"x": 130, "y": 40, "width": 60, "height": 60, "appearance": look(BLUE, None, 0)}),
        ("layer.new", {"name": "Notes"}),
        ("shape.rectangle", {"x": 30, "y": 120, "width": 70, "height": 50, "appearance": look(BLUE, None, 0)}),
        ("shape.ellipse", {"x": 130, "y": 115, "width": 60, "height": 60, "appearance": look(BLUE, None, 0)}),
        ("select.set", {"ids": ["$a"]}), ("select.object.allOnSameLayers", {}), ORANGE]},
    "select.object.clippingMasks": {"title": "Select the clipping paths and stroke them", "calls": [
        ("shape.rectangle", {"x": 40, "y": 30, "width": 240, "height": 140, "appearance": look(BLUE, None, 0)}),
        ("shape.ellipse", {"x": 90, "y": 40, "width": 140, "height": 120, "appearance": look(GREY, None, 0)}),
        ("select.all", {}), ("object.clippingMask.make", {}), ("select.none", {}),
        ("select.object.clippingMasks", {}),
        ("paint.setStroke", {"color": HL}), ("stroke.set", {"weight": 4})]},
    "select.object.textObjects": {"title": "Select every text object", "fixture": "select-type", "calls": [
        ("select.object.textObjects", {}), *TEXT_HL]},
    "select.object.pointText": {"title": "Select the point text", "fixture": "select-type", "calls": [
        ("select.object.pointText", {}), *TEXT_HL]},
    "select.object.areaText": {"title": "Select the area text", "fixture": "select-type", "calls": [
        ("select.object.areaText", {}), *TEXT_HL]},
    "select.object.strayPoints": {"title": "Find stray points and delete them", "fixture": "shapes", "calls": [
        ("path.create", {"anchors": [{"x": 290, "y": 30}]}),
        ("path.create", {"anchors": [{"x": 30, "y": 180}]}),
        ("select.object.strayPoints", {}), ("edit.clear", {})]},
    "select.object.openPaths": {"title": "Select the open paths", "fixture": "shapes", "calls": [
        ("shape.line", {"x1": 40, "y1": 160, "x2": 140, "y2": 160, "appearance": {"stroke": NAVY, "width": 2}}),
        ("shape.arc", {"x1": 180, "y1": 170, "x2": 280, "y2": 145, "appearance": {"stroke": NAVY, "width": 2,
                                                                                   "fill": None}}),
        ("select.object.openPaths", {}),
        ("paint.setStroke", {"color": HL}), ("stroke.set", {"weight": 4})]},
    "select.object.directionHandles": {"title": "Show every handle of a path", "fixture": "shapes", "picture": False,
                                       "calls": [
        ("select.set", {"ids": ["$circle"]}), ("select.object.directionHandles", {})]},
    "select.object.brushStrokes": {"title": "Select the brushed paths", "calls": [
        ("l1", "shape.line", {"x1": 40, "y1": 60, "x2": 280, "y2": 60, "appearance": {"stroke": NAVY, "width": 1}}),
        ("shape.line", {"x1": 40, "y1": 100, "x2": 280, "y2": 100, "appearance": {"stroke": NAVY, "width": 2}}),
        ("l3", "shape.line", {"x1": 40, "y1": 140, "x2": 280, "y2": 140, "appearance": {"stroke": NAVY, "width": 1}}),
        ("brush.apply", {"name": "10 pt. Oval", "ids": ["$l1", "$l3"]}),
        ("select.none", {}), ("select.object.brushStrokes", {}), ("paint.setStroke", {"color": HL})]},
    "select.object.bristleBrushStrokes": {"title": "Select the bristle brush strokes", "calls": [
        ("l1", "shape.line", {"x1": 40, "y1": 60, "x2": 280, "y2": 60, "appearance": {"stroke": NAVY, "width": 1}}),
        ("l2", "shape.line", {"x1": 40, "y1": 100, "x2": 280, "y2": 100, "appearance": {"stroke": NAVY, "width": 1}}),
        ("l3", "shape.line", {"x1": 40, "y1": 140, "x2": 280, "y2": 140, "appearance": {"stroke": NAVY, "width": 1}}),
        ("brush.apply", {"name": "Bristle Round", "ids": ["$l1", "$l3"]}),
        ("brush.apply", {"name": "10 pt. Oval", "ids": ["$l2"]}),
        ("select.none", {}), ("select.object.bristleBrushStrokes", {}), ("paint.setStroke", {"color": HL})]},
    "select.object.slices": {"title": "Select every slice", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$rect"]}), ("object.slice.make", {}),
        ("object.slice.create", {"x": 170, "y": 40, "width": 100, "height": 100}),
        ("select.none", {}), ("select.object.slices", {})]},
    "select.magicWand": {"title": "Select objects of a similar fill", "fixture": "select-mix", "calls": [
        ("select.magicWand", {"id": "$d"}), ORANGE]},
    "select.save": {"title": "Save the selection under a name", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$rect", "$circle"]}), ("select.save", {"name": "Both shapes"})]},
    "select.recall": {"title": "Select a saved selection again", "fixture": "select-mix", "calls": [
        ("select.set", {"ids": ["$a", "$h", "$d", "$g"]}), ("select.save", {"name": "Corners"}), ("select.none", {}),
        ("select.recall", {"name": "Corners"}), ORANGE]},
    "select.editSaved": {"title": "Rename a saved selection", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$rect"]}), ("select.save", {"name": "Box"}),
        ("select.editSaved", {"name": "Box", "newName": "Header box"}), ("select.savedList", {})]},
    "select.savedList": {"title": "List the saved selections", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$rect"]}), ("select.save", {"name": "Box"}),
        ("select.set", {"ids": ["$circle"]}), ("select.save", {"name": "Dot"}),
        ("select.savedList", {})]},
    "select.sameShape": {"title": "Find the copies of an arrowhead", "fixture": "select-darts", "calls": [
        ("select.sameShape", {"id": "$d1", "select": True}), ORANGE]},
    "select.globalEdit": {"title": "Edit one arrowhead and its copies together", "fixture": "select-darts", "calls": [
        ("select.set", {"ids": ["$d1"]}),
        ("select.globalEdit", {}),
        ("path.setAnchors", {"id": "$d1", "subpaths": [{"anchors": [{"x": 92, "y": 70}, {"x": 46, "y": 60},
                                                                     {"x": 56, "y": 70}, {"x": 46, "y": 80}],
                                                         "closed": True}]}),
        ("select.globalEdit", {"on": False})]},
    "select.globalEdit.status": {"title": "Is Global Edit on, and for which objects", "fixture": "select-darts", "picture": False,
                                 "calls": [("select.set", {"ids": ["$d1"]}), ("select.globalEdit", {}),
                                           ("select.globalEdit.status", {})]},
}
