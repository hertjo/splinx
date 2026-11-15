"""Examples for the view.* commands: drawing mode, proofing, saved views, guides, slices and print tiling."""

HL = "#F08C00"

EXAMPLES = {
    "view.drawMode": {"title": "Draw behind the existing art", "fixture": "shapes", "calls": [
        ("view.drawMode", {"mode": "behind"}),
        ("shape.ellipse", {"x": 100, "y": 20, "width": 120, "height": 120, "appearance": {"fill": HL, "stroke": None}})]},
    "view.proofSetup": {"title": "Proof for deuteranopia", "fixture": "shapes", "picture": False, "calls": [
        ("view.proofSetup", {"target": "deuteranopia", "proof": True})]},
    "view.proofColors": {"title": "Turn Proof Colors on", "fixture": "shapes", "picture": False, "calls": [
        ("view.proofColors", {"on": True})]},
    "view.overprintPreview": {"title": "Turn Overprint Preview on", "fixture": "shapes", "picture": False, "calls": [
        ("view.overprintPreview", {"on": True})]},
    "view.separationsPreview": {"title": "Preview only the cyan plate", "fixture": "shapes", "picture": False, "calls": [
        ("view.separationsPreview", {"on": True, "only": "Cyan"})]},
    "view.saved.new": {"title": "Save a zoomed view", "fixture": "shapes", "picture": False, "calls": [
        ("view.saved.new", {"name": "Circle detail", "center": [220, 90], "zoom": 3})]},
    "view.saved.edit": {"title": "Rename a saved view", "fixture": "shapes", "picture": False, "calls": [
        ("view.saved.new", {"name": "Detail", "center": [220, 90], "zoom": 3}),
        ("view.saved.edit", {"name": "Detail", "newName": "Circle detail"})]},
    "view.saved.list": {"title": "List the saved views", "fixture": "shapes", "picture": False, "calls": [
        ("view.saved.new", {"name": "Overview", "center": [160, 100], "zoom": 1}),
        ("view.saved.new", {"name": "Circle detail", "center": [220, 90], "zoom": 3}),
        ("view.saved.list", {})]},
    "view.transparencyGrid": {"title": "Show the transparency grid", "picture": False, "calls": [
        ("view.transparencyGrid", {"on": True})]},
    "view.guides.make": {"title": "Turn a path into a guide", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$rect"]}), ("view.guides.make", {})]},
    "view.guides.release": {"title": "Turn guides back into paths", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect"]}), ("view.guides.make", {}), ("select.none", {}),
        ("view.guides.release", {})]},
    "view.guides.lock": {"title": "Lock the guides", "picture": False, "calls": [
        ("guide.add", {"vertical": True, "pos": 160}),
        ("view.guides.lock", {"locked": True})]},
    "view.guides.clear": {"title": "Delete every guide", "fixture": "shapes", "picture": False, "calls": [
        ("guide.add", {"vertical": True, "pos": 160}),
        ("select.set", {"ids": ["$rect"]}), ("view.guides.make", {}),
        ("view.guides.clear", {})]},
    "view.slices.hide": {"title": "Hide the slices", "fixture": "shapes", "picture": False, "calls": [
        ("object.slice.create", {"x": 30, "y": 40, "width": 120, "height": 90}),
        ("view.slices.hide", {"hidden": True})]},
    "view.slices.lock": {"title": "Lock the slices", "fixture": "shapes", "picture": False, "calls": [
        ("object.slice.create", {"x": 30, "y": 40, "width": 120, "height": 90}),
        ("view.slices.lock", {"locked": True})]},
    "view.printTiling": {"title": "Show the print tiling", "picture": False, "calls": [
        ("view.printTiling", {"on": True})]},
}
