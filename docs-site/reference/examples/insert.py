"""Examples for the insert.* commands."""

EXAMPLES = {
    "insert.list": {"title": "The built-in pieces", "picture": False, "calls": [("insert.list", {})]},
    "insert.item": {"title": "A labelled brace", "calls": [("insert.item", {"item": "brace", "x": 160, "y": 100})]},
    "insert.save": {"title": "Keep two shapes as your own piece", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("insert.save", {"name": "Two shapes"})]},
    "insert.mine": {"title": "Your pieces", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("insert.save", {"name": "Blue box"}),
        ("insert.mine", {})]},
    "insert.delete": {"title": "Remove one of your pieces", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("saved:path", "insert.save", {"name": "Circle"}),
        ("insert.delete", {"path": "$saved"})]},
}
