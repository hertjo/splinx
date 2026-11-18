"""Examples for the brush.* commands."""

WAVE = {"anchors": [{"x": 40, "y": 120}, {"x": 120, "y": 60, "in": [90, 60], "out": [150, 60]},
                    {"x": 200, "y": 140, "in": [170, 140], "out": [230, 140]}, {"x": 280, "y": 80}],
        "appearance": {"fill": None, "stroke": "#3B5BDB", "width": 2}}

FIXTURES = {
    "brush-wave": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("wave", "path.create", WAVE),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"brush-wave": "a document with a blue wavy path"}

EXAMPLES = {
    "brush.list": {"title": "The brushes in the document", "picture": False, "calls": [("brush.list", {})]},
    "brush.get": {"title": "The definition of a brush", "picture": False, "calls": [
        ("brush.get", {"name": "3 pt. Round"})]},
    "brush.apply": {"title": "Stroke a path with an art brush", "fixture": "brush-wave", "calls": [
        ("brush.apply", {"name": "Charcoal", "ids": ["$wave"]})]},
    "brush.remove": {"title": "Back to a plain stroke", "fixture": "brush-wave", "calls": [
        ("brush.apply", {"name": "Charcoal", "ids": ["$wave"]}),
        ("select.set", {"ids": ["$wave"]}),
        ("brush.remove", {})]},
    "brush.setCurrent": {"title": "Choose the brush the Paintbrush paints with", "picture": False, "calls": [
        ("brush.setCurrent", {"name": "Dots"})]},
    "brush.new": {"title": "A new calligraphic brush", "fixture": "brush-wave", "calls": [
        ("brush.new", {"type": "calligraphic", "name": "Wide nib", "params": {"angle": 30, "roundness": 20, "size": 12}}),
        ("brush.apply", {"name": "Wide nib", "ids": ["$wave"]})]},
    "brush.delete": {"title": "Delete a brush in use", "fixture": "brush-wave", "calls": [
        ("brush.apply", {"name": "Charcoal", "ids": ["$wave"]}),
        ("brush.delete", {"name": "Charcoal"})]},
    "brush.duplicate": {"title": "Copy a brush under a new name", "picture": False, "calls": [
        ("brush.duplicate", {"name": "3 pt. Round", "newName": "My round"})]},
    "brush.options": {"title": "Make a brush wider", "fixture": "brush-wave", "calls": [
        ("brush.duplicate", {"name": "3 pt. Round", "newName": "Round"}),
        ("brush.apply", {"name": "Round", "ids": ["$wave"]}),
        ("brush.options", {"name": "Round", "params": {"size": 10}})]},
    "brush.freehand": {"title": "Paint a stroke with the Paintbrush", "calls": [
        ("brush.freehand", {"points": [[40, 120], [70, 80], [100, 70], [130, 100], [160, 130], [190, 130],
                                       [220, 100], [250, 70], [280, 80]], "brush": "Tapered Stroke"})]},
    "brush.libraries": {"title": "The brush libraries", "picture": False, "calls": [("brush.libraries", {})]},
    "brush.library": {"title": "The brushes of one library", "picture": False, "calls": [
        ("brush.library", {"library": "Science Lines"})]},
    "brush.addFromLibrary": {"title": "Take a spring from Science Lines and apply it", "fixture": "brush-wave", "calls": [
        ("select.set", {"ids": ["$wave"]}),
        ("brush.addFromLibrary", {"library": "science-lines", "name": "Spring", "apply": True})]},
    "brush.saveLibrary": {"title": "Save brushes as a library file", "picture": False, "calls": [
        ("brush.addFromLibrary", {"library": "arrows", "names": ["Harpoon", "Arrow, Open Head"]}),
        ("brush.saveLibrary", {"path": "/tmp/sx-docs-arrows.sxbrushes", "names": ["Harpoon", "Arrow, Open Head"],
                               "name": "My arrows"})]},
    "brush.loadLibrary": {"title": "Open a brush library file", "picture": False, "calls": [
        ("brush.saveLibrary", {"path": "/tmp/sx-docs-brushes.sxbrushes", "name": "Saved brushes"}),
        ("brush.loadLibrary", {"path": "/tmp/sx-docs-brushes.sxbrushes"})]},
}
