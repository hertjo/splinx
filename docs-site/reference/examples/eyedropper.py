"""Examples for the eyedropper.* commands."""

EXAMPLES = {
    "eyedropper.setOptions": {"title": "Pick up fill colour only", "picture": False, "calls": [
        ("eyedropper.setOptions", {"sampleSize": 3, "pickUp": {"appearance": {"transparency": False,
                                                                             "fill": {"color": True}, "stroke": False},
                                                              "character": False, "paragraph": False}})]},
}
