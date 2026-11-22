"""Examples for the appearance.* commands (fills, strokes and effects stacked on one object)."""

CARD = {"x": 70, "y": 45, "width": 180, "height": 110, "radius": 14}
SHADOW = {"x": 6, "y": 6, "blur": 6, "opacity": 55}

FIXTURES = {
    "appearance-wide": [(None, "file.new", {"width": 540, "height": 210})],
    "appearance-double": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("card", "shape.rectangle", {**CARD, "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 12}}),
        (None, "appearance.addStroke", {}),
        (None, "appearance.setItem", {"index": 2, "weight": 3, "color": "#FFFFFF"}),
    ],
}
FIXTURE_NOTES = {"appearance-double": "a card with a pale fill and two strokes, a thick blue one under a thin white one",
                 "appearance-wide": "a new 540 × 210 pt document"}

EXAMPLES = {
    "appearance.addFill": {"title": "A gradient fill over a solid one", "calls": [
        ("shape.rectangle", {**CARD, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("appearance.addFill", {}),
        ("appearance.setItem", {"index": 2, "gradient": {"kind": "linear", "angle": 90, "stops": [
            {"offset": 0, "color": "#FFFFFF", "opacity": 0}, {"offset": 1, "color": "#FFFFFF", "opacity": 0.8}]}})]},
    "appearance.addStroke": {"title": "A second stroke on top", "calls": [
        ("shape.rectangle", {**CARD, "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 12}}),
        ("appearance.addStroke", {}),
        ("appearance.setItem", {"index": 2, "weight": 3, "color": "#FFFFFF"})]},
    "appearance.setItem": {"title": "Recolour the inner stroke", "fixture": "appearance-double", "calls": [
        ("appearance.setItem", {"index": 2, "color": "#FAB005", "weight": 4})]},
    "appearance.removeItem": {"title": "Remove the thin stroke", "fixture": "appearance-double", "calls": [
        ("appearance.removeItem", {"index": 2})]},
    "appearance.duplicateItem": {"title": "An offset copy of the stroke", "calls": [
        ("shape.ellipse", {"x": 90, "y": 30, "width": 130, "height": 130,
                           "appearance": {"fill": None, "stroke": "#3B5BDB", "width": 6}}),
        ("appearance.duplicateItem", {"index": 1}),
        ("appearance.setItem", {"index": 2, "color": "#FAB005"}),
        ("effect.apply", {"effect": "distort.transform", "params": {"moveH": 16, "moveV": 10}, "item": 2})]},
    "appearance.moveItem": {"title": "Move the fill above the strokes", "fixture": "appearance-double", "calls": [
        ("appearance.moveItem", {"from": 0, "to": 2})]},
    "appearance.addEffect": {"title": "A flag warp", "calls": [
        ("shape.rectangle", {**CARD, "appearance": {"fill": "#1EAAF3", "stroke": "#3B5BDB", "width": 2}}),
        ("appearance.addEffect", {"effect": "warp.flag", "params": {"bend": 35}})]},
    "appearance.clear": {"title": "Clear the right card", "calls": [
        ("left", "shape.rectangle", {"x": 30, "y": 50, "width": 120, "height": 100, "radius": 12,
                                     "appearance": {"fill": "#1EAAF3", "stroke": "#3B5BDB", "width": 6}}),
        ("effect.apply", {"effect": "stylize.dropShadow", "params": SHADOW}),
        ("right", "shape.rectangle", {"x": 170, "y": 50, "width": 120, "height": 100, "radius": 12,
                                      "appearance": {"fill": "#1EAAF3", "stroke": "#3B5BDB", "width": 6}}),
        ("effect.apply", {"effect": "stylize.dropShadow", "params": SHADOW}),
        ("appearance.clear", {"ids": ["$right"]}),
        ("paint.setStroke", {"color": "#ADB5BD"})]},
    "appearance.reduceToBasic": {"title": "Back to one fill and one stroke", "fixture": "appearance-double", "calls": [
        ("effect.apply", {"effect": "stylize.dropShadow", "params": SHADOW}),
        ("appearance.reduceToBasic", {})]},
    "appearance.copyFrom": {"title": "Copy the rectangle's look to the circle", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("paint.setStroke", {"color": "#E8590C"}),
        ("stroke.set", {"weight": 5}),
        ("effect.apply", {"effect": "stylize.dropShadow", "params": SHADOW}),
        ("select.set", {"ids": ["$circle"]}),
        ("appearance.copyFrom", {"source": "$rect"})]},
    "appearance.setActiveItem": {"title": "Target the inner stroke, then recolour it", "fixture": "appearance-double", "calls": [
        ("appearance.setActiveItem", {"index": 2}),
        ("paint.setStroke", {"color": "#E64980"})]},
    "appearance.showAllHidden": {"title": "Show a hidden stroke again", "fixture": "appearance-wide", "calls": [
        # before: the card with its white stroke hidden (left); after Show All Hidden (right)
        ("before", "shape.rectangle", {"x": 30, "y": 40, "width": 200, "height": 110, "radius": 14, "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 12}}),
        ("appearance.addStroke", {}),
        ("appearance.setItem", {"index": 2, "weight": 3, "color": "#FFFFFF"}),
        ("appearance.setItem", {"index": 2, "visible": False}),
        ("after", "shape.rectangle", {"x": 310, "y": 40, "width": 200, "height": 110, "radius": 14, "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 12}}),
        ("appearance.addStroke", {}),
        ("appearance.setItem", {"index": 2, "weight": 3, "color": "#FFFFFF"}),
        ("appearance.setItem", {"index": 2, "visible": False}),
        ("appearance.showAllHidden", {}),
        ("text.create", {"x": 70, "y": 192, "text": "white stroke hidden", "size": 12, "color": "#62667E"}),
        ("text.create", {"x": 355, "y": 192, "text": "after Show All Hidden", "size": 12, "color": "#62667E"}),
        ("select.none", {})]},
    "appearance.targetContents": {"title": "A shadow on each member of a group", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("object.group", {}),
        ("appearance.targetContents", {}),
        ("effect.apply", {"effect": "stylize.dropShadow", "params": SHADOW})]},
    "appearance.transfer": {"title": "Copy one object's appearance to another", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("paint.setStroke", {"color": "#FAB005"}),
        ("stroke.set", {"weight": 6}),
        ("effect.apply", {"effect": "stylize.dropShadow", "params": SHADOW}),
        ("appearance.transfer", {"source": "$rect", "target": "$circle", "copy": True})]},
    "appearance.setNewArtBasic": {"title": "New art takes the whole appearance", "calls": [
        ("shape.rectangle", {"x": 30, "y": 50, "width": 110, "height": 100, "radius": 12,
                             "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 10}}),
        ("appearance.addStroke", {}),
        ("appearance.setItem", {"index": 2, "weight": 3, "color": "#FFFFFF"}),
        ("appearance.setNewArtBasic", {"on": False}),
        ("shape.ellipse", {"x": 180, "y": 50, "width": 100, "height": 100})]},
    "appearance.newArt": {"title": "What the next object gets", "picture": False, "calls": [
        ("appearance.newArt", {})]},
}
