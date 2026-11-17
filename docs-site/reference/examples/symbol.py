"""Examples for the symbol.* commands."""

LOOK = {"fill": "#1EAAF3", "stroke": "#3B5BDB", "width": 1.5}
STROKE = [[40, 100], [100, 70], [160, 110], [220, 80], [280, 100]]

FIXTURES = {
    "symbol-star": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("star", "shape.star", {"cx": 70, "cy": 100, "radius1": 30, "radius2": 13, "points": 5, "appearance": LOOK}),
        ("inst", "symbol.new", {"name": "Star", "ids": ["$star"]}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"symbol-star": "a document with an instance of the symbol “Star”"}

EXAMPLES = {
    "symbol.list": {"title": "The symbols in the document", "fixture": "symbol-star", "picture": False, "calls": [
        ("symbol.list", {})]},
    "symbol.new": {"title": "Make a symbol from a star", "calls": [
        ("star", "shape.star", {"cx": 160, "cy": 100, "radius1": 60, "radius2": 26, "points": 5, "appearance": LOOK}),
        ("symbol.new", {"name": "Star", "ids": ["$star"]})]},
    "symbol.place": {"title": "Place two more instances", "fixture": "symbol-star", "calls": [
        ("symbol.place", {"name": "Star", "x": 160, "y": 100}),
        ("symbol.place", {"name": "Star", "x": 250, "y": 100})]},
    "symbol.breakLink": {"title": "Turn an instance into plain art", "fixture": "symbol-star", "picture": False,
                         "calls": [("select.set", {"ids": ["$inst"]}),
                                   ("symbol.breakLink", {})]},
    "symbol.edit": {"title": "Open an instance for editing", "fixture": "symbol-star", "picture": False, "calls": [
        ("select.set", {"ids": ["$inst"]}),
        ("symbol.edit", {})]},
    "symbol.update": {"title": "Redefine the symbol: every instance changes", "fixture": "symbol-star", "calls": [
        ("symbol.place", {"name": "Star", "x": 160, "y": 100}),
        ("dot", "shape.ellipse", {"x": 225, "y": 75, "width": 50, "height": 50, "appearance": LOOK}),
        ("symbol.update", {"name": "Star", "ids": ["$dot"]})]},
    "symbol.delete": {"title": "Delete a symbol, expanding its instances", "fixture": "symbol-star",
                      "picture": False, "calls": [("symbol.delete", {"name": "Star"})]},
    "symbol.duplicate": {"title": "Copy a symbol under a new name", "fixture": "symbol-star", "picture": False,
                         "calls": [("symbol.duplicate", {"name": "Star", "newName": "Star 2"})]},
    "symbol.replace": {"title": "Swap an instance for another symbol", "fixture": "symbol-star", "calls": [
        ("dot", "shape.ellipse", {"x": 200, "y": 75, "width": 50, "height": 50,
                                  "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("symbol.new", {"name": "Dot", "ids": ["$dot"]}),
        ("symbol.replace", {"name": "Dot", "ids": ["$inst"]})]},
    "symbol.setCurrent": {"title": "Choose the symbol the sprayer uses", "fixture": "symbol-star", "picture": False,
                          "calls": [("symbol.setCurrent", {"name": "Star"})]},
    "symbol.selectInstances": {"title": "Select every instance of a symbol", "fixture": "symbol-star",
                               "picture": False, "calls": [
        ("symbol.place", {"name": "Star", "x": 200, "y": 100}),
        ("symbol.selectInstances", {"name": "Star"})]},
    "symbol.spray": {"title": "Spray stars along a stroke", "calls": [
        ("star", "shape.star", {"cx": 20, "cy": 20, "radius1": 12, "radius2": 5, "points": 5, "appearance": LOOK}),
        ("inst", "symbol.new", {"name": "Small star", "ids": ["$star"]}),
        ("layer.delete", {"id": "$inst"}),
        ("symbol.spray", {"points": STROKE, "name": "Small star", "radius": 30, "density": 6})]},
    "symbol.adjust": {"title": "Enlarge the sprayed stars on the right", "calls": [
        ("star", "shape.star", {"cx": 20, "cy": 20, "radius1": 12, "radius2": 5, "points": 5, "appearance": LOOK}),
        ("inst", "symbol.new", {"name": "Small star", "ids": ["$star"]}),
        ("layer.delete", {"id": "$inst"}),
        ("symbol.spray", {"points": STROKE, "name": "Small star", "radius": 30, "density": 6}),
        ("symbol.adjust", {"tool": "size", "points": [[200, 90], [230, 90], [260, 90], [290, 95]], "radius": 70,
                           "intensity": 10})]},
    "symbol.libraries": {"title": "The symbol libraries", "picture": False, "calls": [("symbol.libraries", {})]},
    "symbol.library": {"title": "The symbols of one library", "picture": False, "calls": [
        ("symbol.library", {"library": "Lab Equipment"})]},
    "symbol.addFromLibrary": {"title": "Place lab equipment from a library", "calls": [
        ("symbol.addFromLibrary", {"library": "lab-equipment", "name": "Erlenmeyer Flask", "place": True, "x": 90, "y": 100}),
        ("symbol.addFromLibrary", {"library": "lab-equipment", "name": "Beaker", "place": True, "x": 160, "y": 100}),
        ("symbol.addFromLibrary", {"library": "lab-equipment", "name": "Test Tube", "place": True, "x": 230, "y": 100})]},
    "symbol.saveLibrary": {"title": "Save the document's symbols as a library", "fixture": "symbol-star", "picture": False,
                           "calls": [("symbol.saveLibrary", {"path": "/tmp/sx-docs-symbols.sxsymbols", "name": "Stars"})]},
    "symbol.loadLibrary": {"title": "Open a symbol library file", "fixture": "symbol-star", "picture": False, "calls": [
        ("symbol.saveLibrary", {"path": "/tmp/sx-docs-stars.sxsymbols", "name": "Stars"}),
        ("symbol.loadLibrary", {"path": "/tmp/sx-docs-stars.sxsymbols"})]},
}
