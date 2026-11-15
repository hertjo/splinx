"""Examples for the colorTheme.* commands (saved themes of up to five colours)."""

EXAMPLES = {
    "colorTheme.save": {"title": "Save a theme from a harmony rule", "picture": False, "calls": [
        ("colorTheme.save", {"color": "#3B5BDB", "rule": "analogous", "name": "Cool blues"})]},
    "colorTheme.list": {"title": "The saved themes", "picture": False, "calls": [
        ("colorTheme.save", {"colors": ["#3B5BDB", "#1EAAF3", "#FAB005"], "name": "Brand"}),
        ("colorTheme.list", {})]},
    "colorTheme.delete": {"title": "Delete a theme", "picture": False, "calls": [
        ("colorTheme.save", {"colors": ["#3B5BDB", "#1EAAF3", "#FAB005"], "name": "Brand"}),
        ("colorTheme.delete", {"name": "Brand"})]},
    "colorTheme.addToSwatches": {"title": "Add a theme to the swatches", "picture": False, "calls": [
        ("colorTheme.save", {"colors": ["#3B5BDB", "#1EAAF3", "#FAB005"], "name": "Brand"}),
        ("colorTheme.addToSwatches", {"name": "Brand"})]},
}
