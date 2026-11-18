"""Examples for the template.* commands. Saved templates go to a scratch support folder here."""

EXAMPLES = {
    "template.list": {"title": "The starting figures and looks", "picture": False, "calls": [
        ("template.list", {})]},
    "template.new": {"lint_ok": "the legend sits clear of the curves; only the confidence band's bounding box reaches under it", "title": "A results plot", "fixture": "none", "calls": [
        ("template.new", {"template": "results"})]},
    "template.save": {"title": "Keep a document as your template", "fixture": "shapes", "picture": False, "calls": [
        ("template.save", {"name": "Two shapes"})]},
    "template.delete": {"title": "Remove one of your templates", "fixture": "shapes", "picture": False, "calls": [
        ("saved:path", "template.save", {"name": "Two shapes"}),
        ("template.delete", {"path": "$saved"})]},
    "template.restore": {"title": "Bring back a template you deleted", "fixture": "shapes", "picture": False, "calls": [
        ("saved:path", "template.save", {"name": "Draft figure"}),
        ("gone:deleted", "template.delete", {"path": "$saved"}),
        ("template.restore", {"deleted": "$gone"})]},
}
