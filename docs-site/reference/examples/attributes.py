"""Examples for the attributes.* commands."""

EXAMPLES = {
    "attributes.info": {"title": "The Attributes panel's values for a shape", "fixture": "shapes", "picture": False,
                        "calls": [("attributes.info", {"ids": ["$rect"]})]},
    "attributes.set": {"title": "Give a shape a link and a note", "fixture": "shapes", "picture": False, "calls": [
        ("attributes.set", {"ids": ["$rect"], "url": "https://example.com", "note": "Step one",
                            "showCenter": True})]},
}
