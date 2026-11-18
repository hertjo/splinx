"""Examples for the graph.* commands."""

QUARTERS = {"series": ["2025", "2026"], "categories": ["Q1", "Q2", "Q3", "Q4"],
            "rows": [[12, 15], [18, 21], [16, 24], [22, 29]]}

FIXTURES = {
    "graph-columns": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("chart", "graph.create", {"type": "column", "x": 20, "y": 20, "width": 230, "height": 160, **QUARTERS}),
    ],
}
FIXTURE_NOTES = {"graph-columns": "a document with a column graph of quarterly sales for two years"}

EXAMPLES = {
    "graph.create": {"title": "Quarterly sales as columns", "calls": [
        ("graph.create", {"type": "column", "x": 20, "y": 20, "width": 230, "height": 160, **QUARTERS})]},
    "graph.setData": {"title": "New data from CSV", "fixture": "graph-columns", "calls": [
        ("graph.setData", {"id": "$chart", "csv": ",North,South\nJan,8,5\nFeb,11,7\nMar,14,12\nApr,13,16"})]},
    "graph.setType": {"title": "The same data as a line graph", "fixture": "graph-columns", "calls": [
        ("graph.setType", {"id": "$chart", "type": "line", "markPoints": True, "legend": True})]},
    "graph.design": {"title": "Save a small drop as a graph design", "picture": False, "calls": [
        ("drop", "shape.ellipse", {"x": 280, "y": 20, "width": 12, "height": 16, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("graph.design", {"name": "Drop", "ids": ["$drop"]})]},
    "graph.design.list": {"title": "The document's graph designs", "picture": False, "calls": [
        ("drop", "shape.ellipse", {"x": 280, "y": 20, "width": 12, "height": 16}),
        ("graph.design", {"name": "Drop", "ids": ["$drop"]}),
        ("graph.design.list", {})]},
    "graph.design.edit": {"title": "Rename a design", "picture": False, "calls": [
        ("drop", "shape.ellipse", {"x": 280, "y": 20, "width": 12, "height": 16}),
        ("graph.design", {"name": "Drop", "ids": ["$drop"]}),
        ("graph.design.edit", {"name": "Drop", "newName": "Rain drop"})]},
    "graph.column": {"title": "Columns as stacks of drops", "fixture": "graph-columns", "calls": [
        ("drop", "shape.ellipse", {"x": 280, "y": 20, "width": 12, "height": 16, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("graph.design", {"name": "Drop", "ids": ["$drop"]}),
        ("select.set", {"ids": ["$drop"]}), ("edit.clear", {}),
        ("graph.column", {"id": "$chart", "design": "Drop", "style": "repeat", "unit": 5})]},
    "graph.marker": {"title": "Stars as the markers of a line graph",
                     "lint_ok": "a line graph's first category label sits under the value axis, below its 0, as every line graph draws it",
                     "calls": [
        ("star", "shape.star", {"cx": 290, "cy": 30, "radius1": 8, "radius2": 3.5, "points": 5, "appearance": {"fill": "#E8590C", "stroke": None}}),
        ("graph.design", {"name": "Star", "ids": ["$star"]}),
        ("select.set", {"ids": ["$star"]}), ("edit.clear", {}),
        ("chart", "graph.create", {"type": "line", "x": 50, "y": 20, "width": 200, "height": 150,
                                   "csv": ",Mean\nMon,12\nTue,14\nWed,11\nThu,15"}),
        ("graph.marker", {"id": "$chart", "design": "Star"})]},
}
