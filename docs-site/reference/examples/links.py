"""Examples for the links.* commands. The linked pictures are written to /tmp first."""

# a second picture, drawn in its own document, then back to the first
NEW_PICTURE = [
    ("file.new", {"width": 320, "height": 200}),
    ("shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 200, "appearance": {"fill": "#F2EBDD", "stroke": None}}),
    ("shape.star", {"cx": 160, "cy": 104, "radius1": 80, "radius2": 34, "points": 5,
                    "appearance": {"fill": "#E8590C", "stroke": None}}),
]

# the linked picture, edited: the same ground and circle, with a navy square drawn over it
EDITED_PICTURE = [
    ("file.new", {"width": 320, "height": 200}),
    ("shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 200, "appearance": {"fill": "#DDEFFA", "stroke": None}}),
    ("shape.ellipse", {"x": 110, "y": 50, "width": 100, "height": 100, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
    ("shape.rectangle", {"x": 175, "y": 95, "width": 80, "height": 80, "appearance": {"fill": "#1B2A6B", "stroke": None}}),
]

FIXTURES = {
    "links-photo": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 200,
                                   "appearance": {"fill": "#DDEFFA", "stroke": None}}),
        (None, "shape.ellipse", {"x": 110, "y": 50, "width": 100, "height": 100,
                                 "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        (None, "document.export", {"path": "/tmp/sx-docs-photo.png", "scale": 1}),
        (None, "select.all", {}),
        (None, "edit.clear", {}),
        (None, "file.place", {"path": "/tmp/sx-docs-photo.png", "rect": [60, 30, 200, 140]}),
    ],
}
FIXTURE_NOTES = {"links-photo": "a document with the picture /tmp/sx-docs-photo.png placed as a link, selected"}

EXAMPLES = {
    "links.check": {"title": "Where each linked file is", "fixture": "links-photo", "picture": False, "calls": [
        ("links.check", {})]},
    "links.update": {"title": "Read a changed picture again", "fixture": "links-photo", "calls": [
        *EDITED_PICTURE,
        ("document.export", {"path": "/tmp/sx-docs-photo.png", "scale": 1}),
        ("document.activate", {"index": 0}),
        ("links.update", {})]},
    "links.relink": {"title": "Link the image to another file", "fixture": "links-photo", "calls": [
        *NEW_PICTURE,
        ("document.export", {"path": "/tmp/sx-docs-star.png", "scale": 1}),
        ("document.activate", {"index": 0}),
        ("links.relink", {"path": "/tmp/sx-docs-star.png"})]},
    "links.list": {"title": "Every image, as the Links panel lists them", "fixture": "links-photo", "picture": False,
                   "calls": [("links.list", {})]},
    "links.goTo": {"title": "Select the linked image", "fixture": "links-photo", "picture": False, "calls": [
        ("links.goTo", {})]},
    "links.embed": {"title": "Embed the linked picture", "fixture": "links-photo", "picture": False, "calls": [
        ("links.embed", {})]},
    "links.unembed": {"title": "Write an embedded picture out and link to it", "fixture": "links-photo",
                      "picture": False, "calls": [
        ("links.embed", {}),
        ("links.unembed", {"path": "/tmp/sx-docs-unembedded.png"})]},
    "links.info": {"title": "The selected image's link info", "fixture": "links-photo", "picture": False, "calls": [
        ("links.info", {})]},
    "links.placementOptions": {"title": "Fit a picture read again to the old bounds", "fixture": "links-photo",
                               "picture": False, "calls": [
        ("links.placementOptions", {"preserve": "fit", "align": "center"})]},
}
