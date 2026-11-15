"""Examples for the connector.* commands."""

EXAMPLES = {
    "connector.create": {"title": "Connect two shapes with a labelled arrow", "fixture": "shapes", "calls": [
        ("connector.create", {"from": "$rect", "to": "$circle", "label": "next"})]},
    "connector.set": {"title": "Route a connector with elbows", "fixture": "shapes", "calls": [
        ("link", "connector.create", {"from": "$rect", "to": "$circle"}),
        ("connector.set", {"ids": ["$link"], "route": "elbow", "fromSide": "bottom", "toSide": "bottom"})]},
    "connector.list": {"title": "The connectors in the document", "fixture": "shapes", "picture": False, "calls": [
        ("connector.create", {"from": "$rect", "to": "$circle"}),
        ("connector.list", {})]},
}
