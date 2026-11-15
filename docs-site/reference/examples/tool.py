"""Examples for the tool.* commands: the active tool and its options."""

EXAMPLES = {
    "tool.select": {"title": "Switch to the Pen tool", "picture": False, "calls": [
        ("tool.select", {"tool": "pen"})]},
    "tool.setOption": {"title": "Set the Warp tool's brush", "picture": False, "calls": [
        ("tool.select", {"tool": "warp"}),
        ("tool.setOption", {"values": {"width": 64, "detail": 6}})]},
}
