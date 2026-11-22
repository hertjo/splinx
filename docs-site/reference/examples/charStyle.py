"""Examples for the charStyle.* commands."""

FIXTURES = {
    "charStyle-pair": [
        (None, "file.new", {"width": 600, "height": 200}),
        ("before", "text.create", {"x": 30, "y": 110, "text": "Ship it today", "size": 32}),
        ("after", "text.create", {"x": 330, "y": 110, "text": "Ship it today", "size": 32}),
        (None, "select.set", {"ids": []}),
    ],
    "charStyle-line": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("line", "text.create", {"x": 30, "y": 110, "text": "Ship it today", "size": 32}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"charStyle-line": "a document with the line “Ship it today” in 32 pt",
                 "charStyle-pair": "the line “Ship it today” twice, before (left) and after (right)"}

EMPHASIS = ("charStyle.new", {"name": "Emphasis", "attrs": {"size": 40, "all_caps": True}})
APPLIED = [EMPHASIS, ("charStyle.apply", {"name": "Emphasis", "id": "$line", "start": 8, "end": 13})]

EXAMPLES = {
    "charStyle.list": {"title": "The character styles", "fixture": "charStyle-line", "picture": False, "calls": [
        *APPLIED,
        ("charStyle.list", {})]},
    "charStyle.new": {"title": "An underlined bold style, given by its attributes", "fixture": "charStyle-line", "calls": [
        ("charStyle.new", {"name": "Key word", "attrs": {"font_style": "Bold", "underline": True}}),
        ("charStyle.apply", {"name": "Key word", "id": "$line", "start": 0, "end": 4})]},
    "charStyle.apply": {"title": "Style one word", "fixture": "charStyle-line", "calls": APPLIED},
    "charStyle.redefine": {"title": "Update a style from styled text", "fixture": "charStyle-line", "calls": [
        *APPLIED,
        ("text.setRangeStyle", {"id": "$line", "start": 8, "end": 13, "tracking": 100}),
        ("charStyle.redefine", {"name": "Emphasis", "id": "$line", "start": 8})]},
    "charStyle.setAttrs": {"title": "Change a style everywhere it is used", "fixture": "charStyle-line", "calls": [
        *APPLIED,
        ("charStyle.setAttrs", {"name": "Emphasis", "attrs": {"size": 40, "all_caps": False, "tracking": 150}})]},
    "charStyle.duplicate": {"title": "Copy a style", "fixture": "charStyle-line", "picture": False, "calls": [
        EMPHASIS,
        ("charStyle.duplicate", {"name": "Emphasis"})]},
    "charStyle.rename": {"title": "Rename a style", "fixture": "charStyle-line", "picture": False, "calls": [
        EMPHASIS,
        ("charStyle.rename", {"name": "Emphasis", "to": "Highlight"})]},
    "charStyle.delete": {"title": "Delete a style, keeping the look", "fixture": "charStyle-pair", "calls": [
        EMPHASIS,
        ("charStyle.apply", {"name": "Emphasis", "id": "$before", "start": 8, "end": 13}),
        ("charStyle.apply", {"name": "Emphasis", "id": "$after", "start": 8, "end": 13}),
        ("charStyle.delete", {"name": "Emphasis"}),
        ("text.create", {"x": 30, "y": 160, "text": "styled: Emphasis", "size": 12, "color": "#62667E"}),
        ("text.create", {"x": 330, "y": 160, "text": "style deleted, look kept", "size": 12, "color": "#62667E"}),
        ("select.none", {})]},
}
