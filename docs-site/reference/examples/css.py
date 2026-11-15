"""Examples for the css.* commands. Files are written to /tmp."""

EXAMPLES = {
    "css.selection": {"title": "CSS for the selected circle", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("css.selection", {"position": True})]},
    "css.generate": {"title": "CSS for the whole document", "fixture": "shapes", "picture": False, "calls": [
        ("css.generate", {})]},
    "css.export": {"title": "Write the document's CSS to a file", "fixture": "shapes", "picture": False, "calls": [
        ("css.export", {"path": "/tmp/sx-docs-shapes.css", "scope": "all"})]},
}
