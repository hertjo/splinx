"""Examples for the diagram.* commands."""

BOX = {"width": 70, "height": 32, "radius": 6, "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 1.5}}

EXAMPLES = {
    "diagram.layout": {"title": "Lay out a small tree", "calls": [
        ("a", "shape.rectangle", {"x": 10, "y": 10, **BOX}),
        ("b", "shape.rectangle", {"x": 200, "y": 150, **BOX}),
        ("c", "shape.rectangle", {"x": 30, "y": 120, **BOX}),
        ("d", "shape.rectangle", {"x": 220, "y": 20, **BOX}),
        ("connector.create", {"from": "$a", "to": "$b"}),
        ("connector.create", {"from": "$a", "to": "$c"}),
        ("connector.create", {"from": "$b", "to": "$d"}),
        ("diagram.layout", {"kind": "tree", "direction": "down", "gap": 30, "layerGap": 40})]},
}
