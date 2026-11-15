"""Examples for the flattener.* commands."""

EXAMPLES = {
    "flattener.presets.list": {"title": "The flattener presets", "picture": False, "calls": [
        ("flattener.presets.list", {})]},
    "flattener.presets.save": {"title": "Save a preset with a lower balance", "picture": False, "calls": [
        ("flattener.presets.save", {"name": "Half raster", "preset": "High Resolution", "balance": 50})]},
    "flattener.presets.delete": {"title": "Delete a saved preset", "picture": False, "calls": [
        ("flattener.presets.save", {"name": "Half raster", "balance": 50}),
        ("flattener.presets.delete", {"name": "Half raster"})]},
    "flattener.presets.import": {"title": "Import presets from exported text", "picture": False, "calls": [
        ("flattener.presets.save", {"name": "Half raster", "balance": 50}),
        ("text:data", "flattener.presets.export", {"names": ["Half raster"]}),
        ("flattener.presets.import", {"data": "$text", "replace": True})]},
    "flattener.presets.export": {"title": "Export a preset as text", "picture": False, "calls": [
        ("flattener.presets.export", {"names": ["High Resolution"]})]},
    "flattener.preview": {"title": "What flattening would change", "fixture": "shapes", "picture": False, "calls": [
        ("transparency.set", {"ids": ["$circle"], "opacity": 60}),
        ("flattener.preview", {"highlight": "transparentObjects"})]},
}
