"""Examples for the paraStyle.* commands."""

FIXTURES = {
    "paraStyle-pair": [
        (None, "file.new", {"width": 600, "height": 150}),
        ("before", "text.create", {"x": 20, "y": 30, "size": 14, "area": {"width": 260, "height": 80},
                                   "text": "Introduction\nEvery chapter starts with a short summary of what follows."}),
        ("after", "text.create", {"x": 310, "y": 30, "size": 14, "area": {"width": 260, "height": 80},
                                  "text": "Introduction\nEvery chapter starts with a short summary of what follows."}),
        (None, "select.set", {"ids": []}),
    ],
    "paraStyle-story": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("story", "text.create", {"x": 30, "y": 30, "size": 14, "area": {"width": 260, "height": 150},
                                  "text": "Introduction\nEvery chapter starts with a short summary of what follows."
                                          "\nThe summary is set in the same size as the body."}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"paraStyle-story": "a document with a frame of three paragraphs",
                 "paraStyle-pair": "two frames of the same two paragraphs, before (left) and after (right)"}

CENTERED = ("paraStyle.new", {"name": "Centered", "attrs": {"justify": "Center", "space_after": 8}})
APPLIED = [CENTERED, ("paraStyle.apply", {"name": "Centered", "ids": ["$story"]})]

EXAMPLES = {
    "paraStyle.list": {"title": "The paragraph styles", "fixture": "paraStyle-story", "picture": False, "calls": [
        *APPLIED,
        ("paraStyle.list", {})]},
    "paraStyle.new": {"title": "A style with a first-line indent and space before", "fixture": "paraStyle-story", "calls": [
        ("paraStyle.new", {"name": "Indented", "attrs": {"first_line_indent": 24, "space_before": 10}}),
        ("paraStyle.apply", {"name": "Indented", "ids": ["$story"]})]},
    "paraStyle.apply": {"title": "Centre the paragraphs of a frame", "fixture": "paraStyle-story", "calls": APPLIED},
    "paraStyle.redefine": {"title": "Update a style from a paragraph", "fixture": "paraStyle-story", "calls": [
        *APPLIED,
        ("text.setFormat", {"ids": ["$story"], "spaceAfter": 14}),
        ("paraStyle.redefine", {"name": "Centered", "id": "$story", "start": 0})]},
    "paraStyle.setAttrs": {"title": "Right-align every paragraph that uses a style", "fixture": "paraStyle-story",
                           "calls": [
        *APPLIED,
        ("paraStyle.setAttrs", {"name": "Centered", "attrs": {"justify": "Right", "space_after": 8}})]},
    "paraStyle.duplicate": {"title": "Copy a style", "fixture": "paraStyle-story", "picture": False, "calls": [
        CENTERED,
        ("paraStyle.duplicate", {"name": "Centered"})]},
    "paraStyle.rename": {"title": "Rename a style", "fixture": "paraStyle-story", "picture": False, "calls": [
        CENTERED,
        ("paraStyle.rename", {"name": "Centered", "to": "Body centred"})]},
    "paraStyle.delete": {"title": "Delete a style, keeping the look", "fixture": "paraStyle-pair", "calls": [
        CENTERED,
        ("paraStyle.apply", {"name": "Centered", "ids": ["$before", "$after"]}),
        ("paraStyle.delete", {"name": "Centered"}),
        ("text.create", {"x": 110, "y": 135, "text": "styled: Centered", "size": 12, "color": "#62667E"}),
        ("text.create", {"x": 380, "y": 135, "text": "style deleted, look kept", "size": 12, "color": "#62667E"}),
        ("select.none", {})]},
}
