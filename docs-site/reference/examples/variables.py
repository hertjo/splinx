"""Examples for the variables.* commands (Window › Variables: data-driven graphics)."""

import os

os.makedirs("/tmp/sx-docs/variables", exist_ok=True)

FIXTURES = {
    "variables-card": [
        (None, "file.new", {"width": 320, "height": 120}),
        ("title", "text.create", {"x": 30, "y": 60, "text": "Control", "size": 28}),
        ("dot", "shape.ellipse", {"x": 250, "y": 35, "width": 36, "height": 36, "appearance": {"fill": "#E8590C", "stroke": None}}),
        (None, "variables.add", {"name": "title", "id": "$title"}),
        (None, "variables.add", {"name": "highlight", "id": "$dot"}),
        (None, "variables.import", {"text": "dataset,title,#highlight\ncontrol,Control,false\ndrug-a,Drug A,true\n"}),
    ],
}
FIXTURE_NOTES = {"variables-card": "a title bound to the text variable title, an orange dot to the visibility variable highlight, and two data sets, control and drug-a"}

EXAMPLES = {
    "variables.list": {"title": "The variables and data sets", "fixture": "variables-card", "picture": False, "calls": [
        ("variables.list", {})]},
    "variables.add": {"title": "Make a label's words a variable", "calls": [
        ("label", "text.create", {"x": 40, "y": 100, "text": "Sample 1", "size": 24}),
        ("variables.add", {"name": "sample", "id": "$label"})]},
    "variables.bind": {"title": "Bind a variable to another object", "fixture": "variables-card", "calls": [
        ("other", "text.create", {"x": 30, "y": 100, "text": "Second title", "size": 14}),
        ("variables.bind", {"name": "title", "id": "$other"})]},
    "variables.remove": {"title": "Delete a variable", "fixture": "variables-card", "picture": False, "calls": [
        ("variables.remove", {"name": "highlight"})]},
    "variables.capture": {"title": "Keep what the figure shows as a data set", "fixture": "variables-card", "picture": False, "calls": [
        ("text.setText", {"id": "$title", "text": "Drug B"}),
        ("variables.capture", {"name": "drug-b"})]},
    "variables.setDataSet": {"title": "Add a data set by hand", "fixture": "variables-card", "picture": False, "calls": [
        ("variables.setDataSet", {"set": "drug-c", "values": {"title": "Drug C", "highlight": True}})]},
    "variables.removeDataSet": {"title": "Delete a data set", "fixture": "variables-card", "picture": False, "calls": [
        ("variables.removeDataSet", {"set": "control"})]},
    "variables.apply": {"title": "Show the drug-a data set", "fixture": "variables-card", "calls": [
        ("variables.apply", {"set": "drug-a"})]},
    "variables.import": {"title": "Data sets from CSV", "fixture": "variables-card", "picture": False, "calls": [
        ("variables.import", {"text": "dataset,title\ndrug-b,Drug B\ndrug-c,Drug C\n"})]},
    "variables.export": {"title": "The data sets as CSV", "fixture": "variables-card", "picture": False, "calls": [
        ("variables.export", {"format": "csv"})]},
    "variables.batch": {"title": "One SVG per data set", "fixture": "variables-card", "picture": False, "calls": [
        ("variables.batch", {"folder": "/tmp/sx-docs/variables", "format": "svg"})]},
}
