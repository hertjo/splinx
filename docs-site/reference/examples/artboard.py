"""Examples for the artboard.* commands. The picture shows the first artboard."""

EXAMPLES = {
    "artboard.new": {"title": "Add a square artboard", "picture": False, "calls": [
        ("artboard.new", {"name": "Icon", "width": 200, "height": 200})]},
    "artboard.delete": {"title": "Delete the second artboard", "picture": False, "calls": [
        ("artboard.new", {"name": "Spare", "width": 200, "height": 200}),
        ("artboard.delete", {"index": 1})]},
    "artboard.setProps": {"title": "Rename and crop an artboard", "fixture": "shapes", "calls": [
        ("artboard.setProps", {"index": 0, "name": "Figure", "x": 20, "y": 30, "width": 260, "height": 120})]},
    "artboard.finish": {"title": "A vignette and film grain", "calls": [
        ("shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 200, "appearance": {"fill": "#F2EBDD", "stroke": None}}),
        ("shape.ellipse", {"x": 110, "y": 50, "width": 100, "height": 100, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("artboard.finish", {"index": 0, "vignette": 0.8, "grain": 0.4})]},
    "artboard.fitToArt": {"title": "Fit the artboard to the art", "fixture": "shapes", "calls": [
        ("artboard.fitToArt", {"index": 0})]},
    "artboard.fitToSelection": {"title": "Fit the artboard to the circle", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("artboard.fitToSelection", {"index": 0})]},
    "artboard.move": {"title": "Move an artboard, leaving the art", "fixture": "shapes", "calls": [
        ("artboard.move", {"index": 0, "dx": 120, "dy": 0, "moveArt": False})]},
    "artboard.convertToArtboards": {"title": "Turn a rectangle into an artboard", "fixture": "shapes",
                                    "picture": False, "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("artboard.convertToArtboards", {})]},
    "artboard.rearrange": {"title": "Lay four artboards out in two columns", "picture": False, "calls": [
        ("artboard.duplicate", {"index": 0}),
        ("artboard.duplicate", {"index": 0}),
        ("artboard.duplicate", {"index": 0}),
        ("artboard.rearrange", {"columns": 2, "spacing": 40})]},
    "artboard.reorder": {"title": "Make the second artboard the first", "picture": False, "calls": [
        ("artboard.new", {"name": "Cover", "width": 200, "height": 200}),
        ("artboard.reorder", {"index": 1, "to": 0})]},
    "artboard.duplicate": {"title": "Duplicate an artboard with its art", "fixture": "shapes", "picture": False,
                           "calls": [("artboard.duplicate", {"index": 0})]},
    "artboard.safeAreas": {"title": "The safe areas of a 16:9 frame", "picture": False, "calls": [
        ("file.new", {"width": 1920, "height": 1080}),
        ("artboard.safeAreas", {})]},
}
