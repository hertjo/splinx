"""Examples for the command.* commands."""

EXAMPLES = {
    "command.batch": {"title": "Draw and colour a badge in one undo step", "calls": [
        ("command.batch", {"label": "Badge", "commands": [
            {"command": "shape.ellipse", "params": {"x": 110, "y": 50, "width": 100, "height": 100}},
            {"command": "paint.setFill", "params": {"color": "#3B5BDB"}},
            {"command": "shape.star", "params": {"cx": 160, "cy": 102, "radius1": 36, "radius2": 15, "points": 5}},
            {"command": "paint.setFill", "params": {"color": "#FFFFFF"}}]})]},
}
