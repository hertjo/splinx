"""Examples for the edit.* commands: undo, the clipboard, colour edits and find and replace."""

HL = "#F08C00"
BLUE, SKY, NAVY = "#3B5BDB", "#1EAAF3", "#1B2A6B"
YELLOW = "#FFD43B"


def fill(color):
    return {"fill": color, "stroke": None}


FIXTURES = {
    "edit-overlap": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("back", "shape.rectangle", {"x": 50, "y": 40, "width": 150, "height": 100, "appearance": fill(BLUE)}),
        ("front", "shape.ellipse", {"x": 150, "y": 60, "width": 100, "height": 100, "appearance": fill(SKY)}),
        (None, "select.set", {"ids": []}),
    ],
    # back to front: yellow, then three greys, then navy; each order (left to right, top to bottom, front to back)
    # meets the greys in a different sequence, so each blend shades them differently
    "edit-steps": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "shape.rectangle", {"x": 235, "y": 10, "width": 70, "height": 70, "appearance": fill(YELLOW)}),
        (None, "shape.rectangle", {"x": 125, "y": 100, "width": 70, "height": 70, "appearance": fill("#CED4DA")}),
        (None, "shape.rectangle", {"x": 180, "y": 35, "width": 70, "height": 70, "appearance": fill("#CED4DA")}),
        (None, "shape.rectangle", {"x": 70, "y": 65, "width": 70, "height": 70, "appearance": fill("#CED4DA")}),
        (None, "shape.rectangle", {"x": 15, "y": 120, "width": 70, "height": 70, "appearance": fill(NAVY)}),
        (None, "select.set", {"ids": []}),
    ],
    "edit-colours": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "shape.rectangle", {"x": 20, "y": 50, "width": 80, "height": 100, "appearance": fill(BLUE)}),
        (None, "shape.ellipse", {"x": 120, "y": 50, "width": 80, "height": 100, "appearance": fill(HL)}),
        (None, "shape.star", {"cx": 260, "cy": 100, "radius1": 50, "radius2": 22, "points": 5,
                              "appearance": {"fill": "#2F9E44", "stroke": NAVY, "width": 3}}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {
    "edit-overlap": "a blue rectangle with a sky circle overlapping it in front",
    "edit-steps": "five overlapping squares: navy at the bottom left and in front, yellow at the top right and at the back, three greys between",
    "edit-colours": "a blue rectangle, an orange ellipse and a green star with a navy stroke",
}

ALL = ("select.all", {})

EXAMPLES = {
    "edit.undo": {"title": "Undo a fill change", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect"]}), ("paint.setFill", {"color": HL}), ("edit.undo", {})]},
    "edit.redo": {"title": "Redo what was undone", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect"]}), ("paint.setFill", {"color": HL}), ("edit.undo", {}), ("edit.redo", {})]},
    "edit.cut": {"title": "Cut the circle", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$circle"]}), ("edit.cut", {})]},
    "edit.copy": {"title": "Copy the rectangle", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$rect"]}), ("edit.copy", {})]},
    "edit.paste": {"title": "Paste a copy centred on a point", "calls": [
        ("shape.star", {"cx": 70, "cy": 100, "radius1": 45, "radius2": 20, "points": 5, "appearance": fill(BLUE)}),
        ("edit.copy", {}),
        ("edit.paste", {"center": [160, 100]}),
        ("edit.paste", {"center": [250, 100]})]},
    "edit.pasteInFront": {"title": "Paste a copy in front of the selected object", "fixture": "edit-overlap", "calls": [
        ("select.set", {"ids": ["$back"]}), ("edit.copy", {}),
        ("select.set", {"ids": ["$front"]}), ("edit.pasteInFront", {}),
        ("paint.setFill", {"color": HL}), ("object.move", {"dx": 70, "dy": 50})]},
    "edit.pasteInBack": {"title": "Paste a copy behind as a shadow", "fixture": "edit-overlap", "calls": [
        ("select.set", {"ids": ["$front"]}), ("edit.copy", {}), ("edit.pasteInBack", {}),
        ("paint.setFill", {"color": NAVY}), ("object.move", {"dx": 8, "dy": 8})]},
    "edit.pasteInPlace": {"title": "Paste a copy where the original was", "fixture": "edit-overlap", "calls": [
        ("select.set", {"ids": ["$front"]}), ("edit.copy", {}), ("object.move", {"dx": 50, "dy": 0}),
        ("edit.pasteInPlace", {}), ("paint.setFill", {"color": HL})]},
    "edit.pasteOnAllArtboards": {"title": "Paste on every artboard", "picture": False, "calls": [
        ("artboard.new", {"x": 0, "y": 230, "width": 320, "height": 200}),
        ("shape.rectangle", {"x": 20, "y": 20, "width": 120, "height": 30, "radius": 6, "appearance": fill(BLUE)}),
        ("edit.copy", {}), ("edit.clear", {}),
        ("edit.pasteOnAllArtboards", {})]},
    "edit.pasteWithoutFormatting": {"title": "Paste text in the default style", "calls": [
        ("text.create", {"x": 30, "y": 70, "text": "Styled heading", "size": 28, "font": "Source Serif 4",
                         "appearance": {"fill": BLUE}}),
        ("edit.copy", {}),
        ("edit.pasteWithoutFormatting", {"center": [160, 140]})]},
    "edit.clear": {"title": "Delete an object", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect"]}), ("edit.clear", {})]},
    "edit.duplicate": {"title": "Duplicate with an offset", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("edit.duplicate", {"dx": 30, "dy": 30}), ("paint.setFill", {"color": HL})]},
    "edit.colors.invert": {"title": "Invert the colours", "fixture": "edit-colours", "calls": [ALL, ("edit.colors.invert", {})]},
    "edit.colors.toCMYK": {"title": "Convert the colours to CMYK", "fixture": "edit-colours", "picture": False,
                           "calls": [ALL, ("edit.colors.toCMYK", {})]},
    "edit.colors.toGrayscale": {"title": "Convert the colours to greyscale", "fixture": "edit-colours",
                                "calls": [ALL, ("edit.colors.toGrayscale", {})]},
    "edit.colors.toRGB": {"title": "Convert a CMYK fill to RGB", "picture": False, "calls": [
        ("shape.rectangle", {"x": 60, "y": 50, "width": 200, "height": 100}),
        ("paint.setFill", {"color": {"c": 80, "m": 50, "y": 0, "k": 0}}),
        ("edit.colors.toRGB", {})]},
    "edit.colors.saturate": {"title": "Take most of the saturation out", "fixture": "edit-colours", "calls": [
        ALL, ("edit.colors.saturate", {"intensity": -70})]},
    "edit.colors.adjustBalance": {"title": "Shift the colours towards red", "fixture": "edit-colours", "calls": [
        ALL, ("edit.colors.adjustBalance", {"r": 40, "g": -10, "b": -30})]},
    "edit.colors.blendFrontToBack": {"title": "Grade the fills from front to back", "fixture": "edit-steps", "calls": [
        ALL, ("edit.colors.blendFrontToBack", {})]},
    "edit.colors.blendHorizontally": {"title": "Grade the fills from left to right", "fixture": "edit-steps", "calls": [
        ALL, ("edit.colors.blendHorizontally", {})]},
    "edit.colors.blendVertically": {"title": "Grade the fills from top to bottom", "fixture": "edit-steps", "calls": [
        ALL, ("edit.colors.blendVertically", {})]},
    "edit.colors.overprintBlack": {"title": "Make black fills overprint", "picture": False, "calls": [
        ("shape.rectangle", {"x": 60, "y": 50, "width": 200, "height": 100}),
        ("paint.setFill", {"color": {"c": 0, "m": 0, "y": 0, "k": 100}}),
        ("edit.colors.overprintBlack", {})]},
    "edit.colorSettings": {"title": "Use relative colorimetric rendering", "fixture": "blank", "picture": False, "calls": [
        ("edit.colorSettings", {"intent": "relative", "bpc": True})]},
    "edit.assignProfile": {"title": "Tag the document with sRGB", "picture": False, "calls": [
        ("edit.assignProfile", {"rgb": "sRGB IEC61966-2.1"})]},
    "edit.findReplace": {"title": "Replace a word in every text object", "fixture": "text", "calls": [
        ("text.create", {"x": 40, "y": 140, "text": "Results by region"}),
        ("edit.findReplace", {"find": "Results", "replace": "Findings"})]},
    "edit.findNext": {"title": "Find the next text object with a word", "fixture": "text", "picture": False, "calls": [
        ("text.create", {"x": 40, "y": 140, "text": "Methods"}),
        ("edit.findNext", {"find": "method"})]},
}
