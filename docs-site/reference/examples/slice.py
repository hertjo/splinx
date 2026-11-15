"""Examples for the slice.* commands."""

EXAMPLES = {
    "slice.list": {"title": "The slices of a document", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("object.slice.make", {}),
        ("object.slice.create", {"x": 30, "y": 40, "width": 120, "height": 90}),
        ("slice.list", {})]},
}
