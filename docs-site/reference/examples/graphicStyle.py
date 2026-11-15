"""Examples for the graphicStyle.* commands (saved appearances, linked to the objects that use them)."""

SHADOW = {"x": 6, "y": 6, "blur": 6, "opacity": 55}

FIXTURES = {
    "graphicStyle-card": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("rect", "shape.rectangle", {"x": 40, "y": 50, "width": 100, "height": 70, "radius": 10,
                                     "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 4}}),
        (None, "effect.apply", {"effect": "stylize.dropShadow", "params": SHADOW}),
        (None, "graphicStyle.new", {"name": "Card"}),
        ("circle", "shape.ellipse", {"x": 180, "y": 50, "width": 80, "height": 80,
                                     "appearance": {"fill": "#1EAAF3", "stroke": None}}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"graphicStyle-card": "a card saved as the graphic style “Card” and a plain sky circle"}

EXAMPLES = {
    "graphicStyle.apply": {"title": "Apply a style to two shapes", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("graphicStyle.apply", {"name": "Sunshine"})]},
    "graphicStyle.new": {"title": "Save a look, then use it on another shape", "calls": [
        ("card", "shape.rectangle", {"x": 40, "y": 50, "width": 100, "height": 70, "radius": 10,
                                     "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 4}}),
        ("effect.apply", {"effect": "stylize.dropShadow", "params": SHADOW}),
        ("graphicStyle.new", {"name": "Card"}),
        ("shape.ellipse", {"x": 180, "y": 50, "width": 80, "height": 80}),
        ("graphicStyle.apply", {"name": "Card"})]},
    "graphicStyle.delete": {"title": "Delete a style", "fixture": "graphicStyle-card", "picture": False, "calls": [
        ("graphicStyle.delete", {"name": "Card"})]},
    "graphicStyle.duplicate": {"title": "Duplicate a style", "fixture": "graphicStyle-card", "picture": False, "calls": [
        ("graphicStyle.duplicate", {"name": "Card"})]},
    "graphicStyle.list": {"title": "The document's styles", "fixture": "graphicStyle-card", "picture": False, "calls": [
        ("graphicStyle.list", {})]},
    "graphicStyle.redefine": {"title": "Redefine a style: every linked object follows", "fixture": "graphicStyle-card", "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("graphicStyle.apply", {"name": "Card"}),
        ("select.set", {"ids": ["$rect"]}),
        ("paint.setFill", {"color": "#FFE8CC"}),
        ("paint.setStroke", {"color": "#E8590C"}),
        ("graphicStyle.redefine", {"name": "Card", "id": "$rect"})]},
    "graphicStyle.breakLink": {"title": "Unlink the circle, then redefine the style", "fixture": "graphicStyle-card", "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("graphicStyle.apply", {"name": "Card"}),
        ("graphicStyle.breakLink", {}),
        ("select.set", {"ids": ["$rect"]}),
        ("paint.setFill", {"color": "#FFE8CC"}),
        ("paint.setStroke", {"color": "#E8590C"}),
        ("graphicStyle.redefine", {"name": "Card", "id": "$rect"})]},
    "graphicStyle.rename": {"title": "Rename a style", "fixture": "graphicStyle-card", "picture": False, "calls": [
        ("graphicStyle.rename", {"name": "Card", "to": "Raised card"})]},
    "graphicStyle.unused": {"title": "Styles no object uses", "fixture": "graphicStyle-card", "picture": False, "calls": [
        ("graphicStyle.unused", {})]},
    "graphicStyle.sortByName": {"title": "Sort the styles by name", "fixture": "graphicStyle-card", "picture": False, "calls": [
        ("graphicStyle.sortByName", {}),
        ("graphicStyle.list", {})]},
    "graphicStyle.merge": {"title": "Merge two styles into one", "fixture": "graphicStyle-card", "calls": [
        ("graphicStyle.merge", {"names": ["Card", "Sunshine"], "name": "Sunny card"}),
        ("select.set", {"ids": ["$circle"]}),
        ("graphicStyle.apply", {"name": "Sunny card"})]},
    "graphicStyle.move": {"title": "Move a style to the top", "fixture": "graphicStyle-card", "picture": False, "calls": [
        ("graphicStyle.move", {"name": "Card", "to": 0}),
        ("graphicStyle.list", {})]},
    "graphicStyle.setOptions": {"title": "Keep the characters' own colours", "picture": False, "calls": [
        ("graphicStyle.setOptions", {"overrideCharColor": False})]},
    "graphicStyle.libraries": {"title": "The graphic style libraries", "picture": False, "calls": [
        ("graphicStyle.libraries", {})]},
    "graphicStyle.library": {"title": "The styles in one library", "picture": False, "calls": [
        ("graphicStyle.library", {"library": "shadows-glows"})]},
    "graphicStyle.addFromLibrary": {"title": "Apply a library style", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("graphicStyle.addFromLibrary", {"library": "shadows-glows", "name": "Neon Tube", "apply": True})]},
    "graphicStyle.saveLibrary": {"title": "Save a style as a library file", "fixture": "graphicStyle-card", "picture": False, "calls": [
        ("graphicStyle.saveLibrary", {"path": "/tmp/sx-docs/card.sxstyles", "names": ["Card"], "name": "Cards"})]},
    "graphicStyle.loadLibrary": {"title": "Load a style library", "fixture": "graphicStyle-card", "picture": False, "calls": [
        ("graphicStyle.saveLibrary", {"path": "/tmp/sx-docs/card.sxstyles", "names": ["Card"], "name": "Cards"}),
        ("graphicStyle.loadLibrary", {"path": "/tmp/sx-docs/card.sxstyles"})]},
}
