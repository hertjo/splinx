"""Examples for the webExport.* commands (Save for Web settings and presets)."""

EXAMPLES = {
    "webExport.settings": {"title": "Remember JPEG at quality 80", "picture": False, "calls": [
        ("webExport.settings", {"format": "jpg", "quality": 80, "progressive": True})]},
    "webExport.presets.list": {"title": "The Save for Web presets", "picture": False, "calls": [
        ("webExport.presets.list", {})]},
    "webExport.presets.save": {"title": "Save a 16-colour PNG preset", "picture": False, "calls": [
        ("webExport.presets.save", {"name": "PNG-8, 16 colours", "format": "png8", "colors": 16, "dither": "none"})]},
    "webExport.presets.delete": {"title": "Delete a saved preset", "picture": False, "calls": [
        ("webExport.presets.save", {"name": "PNG-8, 16 colours", "format": "png8", "colors": 16}),
        ("webExport.presets.delete", {"name": "PNG-8, 16 colours"})]},
}
