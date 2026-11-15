"""Examples for the print.* commands. Nothing goes to a printer: print.preview and print.tiling only lay pages out."""

EXAMPLES = {
    "print.setup": {"title": "Print on A4 landscape, scaled to fit", "fixture": "shapes", "picture": False, "calls": [
        ("print.setup", {"settings": {"media": "a4", "orientation": "landscape", "autoRotate": False,
                                      "scaling": "fit", "marks": {"trim": True}}})]},
    "print.preview": {"title": "How the pages fall on the paper", "fixture": "shapes", "picture": False, "calls": [
        ("print.preview", {"settings": {"media": "a5", "copies": 2}})]},
    "print.presets.list": {"title": "The print presets", "picture": False, "calls": [
        ("print.presets.list", {})]},
    "print.presets.save": {"title": "Save a preset for A3 proofs", "picture": False, "calls": [
        ("print.presets.save", {"name": "A3 proof", "settings": {"media": "a3", "scaling": "fit",
                                                                 "marks": {"trim": True, "colorBars": True}}})]},
    "print.presets.delete": {"title": "Delete a saved print preset", "picture": False, "calls": [
        ("print.presets.save", {"name": "A3 proof", "settings": {"media": "a3"}}),
        ("print.presets.delete", {"name": "A3 proof"})]},
    "print.presets.export": {"title": "Write the saved presets to a file", "picture": False, "calls": [
        ("print.presets.save", {"name": "A3 proof", "settings": {"media": "a3"}}),
        ("print.presets.export", {"path": "/tmp/sx-docs.sxprintpresets"})]},
    "print.presets.import": {"title": "Add the presets of a file", "picture": False, "calls": [
        ("print.presets.save", {"name": "A3 proof", "settings": {"media": "a3"}}),
        ("print.presets.export", {"path": "/tmp/sx-docs.sxprintpresets"}),
        ("print.presets.delete", {"name": "A3 proof"}),
        ("print.presets.import", {"path": "/tmp/sx-docs.sxprintpresets"})]},
    "print.tiling.set": {"title": "Start the printed page at a point", "fixture": "shapes", "picture": False, "calls": [
        ("print.tiling.set", {"origin": [20, 20]})]},
    "print.tiling": {"title": "A large poster tiled over A4 pages", "picture": False, "calls": [
        ("file.new", {"width": 1200, "height": 800}),
        ("print.tiling", {"settings": {"media": "a4", "scaling": "tileImageable"}})]},
}
