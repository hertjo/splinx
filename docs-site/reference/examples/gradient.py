"""Examples for the gradient.* commands."""

EXAMPLES = {
    "gradient.selectStop": {"title": "Select the middle stop, then recolour it", "calls": [
        ("shape.rectangle", {"x": 30, "y": 50, "width": 260, "height": 100, "appearance": {"stroke": None}}),
        ("paint.setFill", {"gradient": {"kind": "linear", "stops": [
            {"offset": 0, "color": "#3B5BDB"}, {"offset": 0.5, "color": "#FFFFFF"}, {"offset": 1, "color": "#3B5BDB"}]}}),
        ("gradient.selectStop", {"index": 1}),
        ("paint.sampleColor", {"color": "#FAB005", "stop": 1})]},
}
