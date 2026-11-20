"""Examples for the swatch.* commands (the Swatches panel and swatch libraries)."""

FIXTURES = {
    "swatch-global": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "swatch.new", {"name": "Brand", "color": "#3B5BDB", "global": True}),
        ("rect", "shape.rectangle", {"x": 40, "y": 50, "width": 100, "height": 70}),
        (None, "paint.setFill", {"swatch": "Brand"}),
        ("circle", "shape.ellipse", {"x": 180, "y": 50, "width": 80, "height": 80}),
        (None, "paint.setFill", {"swatch": "Brand"}),
        (None, "select.set", {"ids": []}),
    ],
    "swatch-group": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "swatch.new", {"name": "Brand blue", "color": "#3B5BDB", "global": True}),
        (None, "swatch.new", {"name": "Brand sky", "color": "#1EAAF3", "global": True}),
        (None, "swatch.newGroup", {"name": "Brand", "swatches": ["Brand blue", "Brand sky"]}),
    ],
}
FIXTURE_NOTES = {
    "swatch-global": "a rectangle and a circle filled with the global swatch “Brand”",
    "swatch-group": "a document with the colour group “Brand” of two global swatches, “Brand blue” and “Brand sky”",
}

EXAMPLES = {
    "swatch.new": {"title": "Save a colour and fill with it", "calls": [
        ("swatch.new", {"name": "Deep teal", "color": "#0B7285", "global": True}),
        ("shape.rectangle", {"x": 60, "y": 50, "width": 200, "height": 100, "radius": 12}),
        ("paint.setFill", {"swatch": "Deep teal"})]},
    "swatch.edit": {"title": "Edit a global swatch: both shapes follow", "fixture": "swatch-global", "calls": [
        ("swatch.edit", {"name": "Brand", "color": "#E8590C"})]},
    "swatch.merge": {"title": "Merge “Brand” into “Accent”: every shape takes the violet", "fixture": "swatch-global",
                     "calls": [
        ("swatch.new", {"name": "Accent", "color": "#5F3DC4", "global": True}),
        ("select.set", {"ids": ["$circle"]}),
        ("paint.setFill", {"swatch": "Accent"}),
        ("swatch.merge", {"names": ["Accent", "Brand"]})]},
    "swatch.editGroup": {"title": "Rewrite a group: the shapes linked to it follow", "fixture": "swatch-group", "calls": [
        ("shape.rectangle", {"x": 40, "y": 50, "width": 100, "height": 70}),
        ("paint.setFill", {"swatch": "Brand blue"}),
        ("shape.ellipse", {"x": 180, "y": 50, "width": 80, "height": 80}),
        ("paint.setFill", {"swatch": "Brand sky"}),
        ("swatch.editGroup", {"group": "Brand", "colors": ["#2B8A3E", "#FAB005"]})]},
    "swatch.delete": {"title": "Delete a swatch", "fixture": "swatch-global", "picture": False, "calls": [
        ("swatch.delete", {"name": "Brand"})]},
    "swatch.newGroup": {"title": "A colour group of three colours", "picture": False, "calls": [
        ("swatch.newGroup", {"name": "Brand", "colors": ["#3B5BDB", "#1EAAF3", "#FAB005"]})]},
    "swatch.duplicate": {"title": "Duplicate a swatch", "fixture": "swatch-global", "picture": False, "calls": [
        ("swatch.duplicate", {"name": "Brand"})]},
    "swatch.sortByName": {"title": "Sort the swatches by name", "picture": False, "calls": [
        ("swatch.sortByName", {})]},
    "swatch.list": {"title": "The swatches of one colour group", "fixture": "swatch-group", "picture": False, "calls": [
        ("swatch.list", {"group": "Brand"})]},
    "swatch.move": {"title": "Move a swatch into a colour group", "fixture": "swatch-group", "picture": False, "calls": [
        ("swatch.new", {"name": "Ink", "color": "#212529"}),
        ("swatch.move", {"name": "Ink", "group": "Brand", "to": 0})]},
    "swatch.addUsedColors": {"title": "Add the artwork's colours", "fixture": "shapes", "picture": False, "calls": [
        ("swatch.addUsedColors", {"global": True})]},
    "swatch.unused": {"title": "Swatches nothing uses", "fixture": "swatch-global", "picture": False, "calls": [
        ("swatch.unused", {})]},
    "swatch.ungroup": {"title": "Ungroup a colour group", "fixture": "swatch-group", "picture": False, "calls": [
        ("swatch.ungroup", {"name": "Brand"})]},
    "swatch.sortByKind": {"title": "Sort the swatches by kind", "picture": False, "calls": [
        ("swatch.sortByKind", {})]},
    "swatch.spotOptions": {"title": "Show spot colours from their CMYK values", "picture": False, "calls": [
        ("swatch.spotOptions", {"useLab": False})]},
    "swatch.setSpot": {"title": "Make a swatch a spot colour", "fixture": "swatch-global", "picture": False, "calls": [
        ("swatch.setSpot", {"name": "Brand"})]},
    "swatch.library.list": {"title": "The swatch libraries", "picture": False, "calls": [
        ("swatch.library.list", {})]},
    "swatch.library.get": {"title": "The swatches in one library", "picture": False, "calls": [
        ("swatch.library.get", {"library": "brights"})]},
    "swatch.library.add": {"title": "Fill with a library swatch", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("swatch.library.add", {"library": "pastels", "names": ["Pastel Teal"], "apply": "fill"})]},
    "swatch.resetDefaults": {"title": "Bring back the default swatches", "picture": False, "calls": [
        ("swatch.delete", {"names": ["Red", "Orange"]}),
        ("swatch.resetDefaults", {})]},
    "swatch.library.save": {"title": "Save a colour group as a GIMP palette", "fixture": "swatch-group", "picture": False, "calls": [
        ("swatch.library.save", {"path": "/tmp/sx-docs/brand.gpl", "names": ["Brand"], "name": "Brand"})]},
    "swatch.library.load": {"title": "Load a palette file", "fixture": "swatch-group", "picture": False, "calls": [
        ("swatch.library.save", {"path": "/tmp/sx-docs/brand.gpl", "names": ["Brand"], "name": "Brand"}),
        ("swatch.library.load", {"path": "/tmp/sx-docs/brand.gpl"})]},
}
