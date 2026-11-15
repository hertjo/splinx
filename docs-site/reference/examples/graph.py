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
}
