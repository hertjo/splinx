"""Examples for the prefs.* commands. They change a scratch preferences file here, not yours."""

EXAMPLES = {
    "prefs.get": {"title": "Read one preference", "picture": False, "calls": [
        ("prefs.get", {"key": "unitsGeneral"})]},
    "prefs.set": {"title": "Use millimetres everywhere", "picture": False, "calls": [
        ("prefs.set", {"key": "unitsGeneral", "value": "Millimeters"})]},
    "prefs.reset": {"title": "Go back to the default preferences", "picture": False, "calls": [
        ("prefs.set", {"key": "unitsGeneral", "value": "Millimeters"}),
        ("prefs.reset", {})]},
    "prefs.list": {"title": "Every preference", "picture": False, "calls": [("prefs.list", {})]},
}
