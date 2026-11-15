"""Examples for the guide.* commands: ruler guides by index."""

EXAMPLES = {
    "guide.add": {"title": "Add a vertical and a horizontal guide", "picture": False, "calls": [
        ("guide.add", {"vertical": True, "pos": 160}),
        ("guide.add", {"vertical": False, "pos": 100})]},
    "guide.remove": {"title": "Remove a guide", "picture": False, "calls": [
        ("guide.add", {"vertical": True, "pos": 160}),
        ("guide.add", {"vertical": False, "pos": 100}),
        ("guide.remove", {"index": 0})]},
    "guide.move": {"title": "Move a guide", "picture": False, "calls": [
        ("guide.add", {"vertical": True, "pos": 160}),
        ("guide.move", {"index": 0, "pos": 40})]},
}
