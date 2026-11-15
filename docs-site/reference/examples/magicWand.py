"""Examples for the magicWand.* commands: the settings select.magicWand uses."""

EXAMPLES = {
    "magicWand.set": {"title": "Match fill colour within a wide tolerance", "picture": False, "calls": [
        ("magicWand.set", {"fillColor": True, "fillTolerance": 60, "strokeColor": False, "strokeWeight": False,
                           "opacity": False})]},
    "magicWand.options": {"title": "Read the Magic Wand settings", "fixture": "none", "picture": False, "calls": [
        ("magicWand.options", {})]},
}
