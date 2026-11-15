"""Examples for the assets.* commands (the Asset Export panel). Files are written to /tmp."""

EXAMPLES = {
    "assets.add": {"title": "Collect both shapes as assets", "fixture": "shapes", "picture": False, "calls": [
        ("assets.add", {"ids": ["$rect", "$circle"]})]},
    "assets.remove": {"title": "Take an asset out of the panel", "fixture": "shapes", "picture": False, "calls": [
        ("added:assets", "assets.add", {"ids": ["$rect", "$circle"]}),
        ("assets.remove", {"assets": "$added"})]},
    "assets.rename": {"title": "Name an asset", "fixture": "shapes", "picture": False, "calls": [
        ("assets.add", {"ids": ["$circle"]}),
        ("assets.rename", {"asset": 4, "name": "logo-circle"})]},
    "assets.list": {"title": "The assets in the panel", "fixture": "shapes", "picture": False, "calls": [
        ("assets.add", {"ids": ["$rect", "$circle"]}),
        ("assets.list", {})]},
    "assets.export": {"title": "Export every asset as PNG at 2x", "fixture": "shapes", "picture": False, "calls": [
        ("assets.add", {"ids": ["$rect", "$circle"]}),
        ("assets.export", {"folder": "/tmp", "prefix": "sx-docs-", "formats": [{"format": "png", "scale": 2}]})]},
    "assets.settings.set": {"title": "Export assets at 1x, 2x and 3x", "fixture": "shapes", "picture": False, "calls": [
        ("assets.settings.set", {"preset": "mobile"})]},
}
