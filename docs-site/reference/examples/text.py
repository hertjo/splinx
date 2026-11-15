"""Examples for the text.* commands."""

BODY = ("Splinx sets type along a path, in frames and in columns. Text flows from one frame "
        "to the next and reflows when a frame changes size.")

FIXTURES = {
    "text-area": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("story", "text.create", {"x": 40, "y": 40, "text": BODY + " " + BODY, "size": 12, "area": {"width": 240, "height": 120}}),
        (None, "select.set", {"ids": []}),
    ],
    "text-frames": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("left", "text.create", {"x": 30, "y": 40, "text": BODY + " " + BODY, "size": 12,
                                 "area": {"width": 120, "height": 120}}),
        ("right", "text.create", {"x": 170, "y": 40, "text": "", "size": 12, "area": {"width": 120, "height": 120}}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"text-area": "a document with a paragraph of area type",
                 "text-frames": "a document with two text frames side by side, the left one overfull"}

THREADED = [
    ("select.set", {"ids": ["$left", "$right"]}),
    ("text.thread.create", {}),
]

EXAMPLES = {
    "text.create": {"title": "A headline", "calls": [
        ("text.create", {"x": 40, "y": 110, "text": "Annual Report", "size": 40, "font": "Source Serif 4",
                         "color": "#1F2A44"})]},
    "text.setText": {"title": "Replace the words of a label", "fixture": "text", "calls": [
        ("text.setStyle", {"ids": ["$label"], "size": 32}),
        ("text.setText", {"id": "$label", "text": "Results 2026"})]},
    "text.areaOptions": {"title": "Two columns of area type", "fixture": "text-area", "calls": [
        ("select.set", {"ids": ["$story"]}),
        ("text.areaOptions", {"ids": ["$story"], "columns": 2, "gutter": 16, "height": 140})]},
    "text.reshapeArea": {"title": "Narrow a type area by its right edge", "fixture": "text-area", "calls": [
        ("text.reshapeArea", {"id": "$story", "anchors": [[0, 1], [0, 2]], "dx": -60, "dy": 0})]},
    "text.fitHeadline": {"title": "Track a headline to fill its frame", "calls": [
        ("head", "text.create", {"x": 40, "y": 60, "text": "Field Notes", "size": 28,
                                 "area": {"width": 240, "height": 60}}),
        ("text.fitHeadline", {"ids": ["$head"]})]},
    "text.setStyle": {"title": "Font, size, tracking and colour", "fixture": "text", "calls": [
        ("text.setStyle", {"ids": ["$label"], "font": "Source Serif 4", "size": 40, "tracking": 120,
                           "fill": "#3B5BDB"})]},
    "text.editRange": {"title": "Insert words at the start", "fixture": "text", "calls": [
        ("text.setStyle", {"ids": ["$label"], "size": 32}),
        ("text.editRange", {"id": "$label", "start": 0, "end": 0, "insert": "Final "})]},
    "text.setRangeStyle": {"title": "Colour and enlarge the first letter", "fixture": "text", "calls": [
        ("text.setStyle", {"ids": ["$label"], "size": 32}),
        ("text.setRangeStyle", {"id": "$label", "start": 0, "end": 1, "size": 48, "fill": "#E8590C"})]},
    "text.getRange": {"title": "Read part of a text and its styles", "fixture": "text", "picture": False, "calls": [
        ("text.getRange", {"id": "$label", "start": 0, "end": 3})]},
    "text.createInPath": {"title": "Type along a circle", "calls": [
        ("ring", "shape.ellipse", {"x": 90, "y": 30, "width": 140, "height": 140}),
        ("text.createInPath", {"path": "$ring", "mode": "onPath", "text": "Around the circle we go, again and again ·",
                               "size": 14})]},
    "text.discardEmpty": {"title": "Remove an empty text object", "picture": False, "calls": [
        ("empty", "text.create", {"x": 40, "y": 100, "text": ""}),
        ("text.discardEmpty", {"id": "$empty"})]},
    "text.fonts": {"title": "Fonts used in the document", "fixture": "text", "picture": False, "calls": [
        ("text.fonts", {})]},
    "text.replaceFont": {"title": "Swap one font for another", "fixture": "text", "calls": [
        ("text.setStyle", {"ids": ["$label"], "size": 40}),
        ("text.replaceFont", {"from": {"family": "Source Sans 3"}, "to": {"family": "Source Serif 4"}})]},
    "text.fontList": {"title": "The styles of a font family", "picture": False, "calls": [
        ("text.fontList", {"family": "Source Sans 3"})]},
    "text.rescanFonts": {"title": "Look for newly installed fonts", "fixture": "none", "picture": False, "calls": [
        ("text.rescanFonts", {})]},
    "text.thread.create": {"title": "Flow text from one frame into the next", "fixture": "text-frames",
                           "calls": THREADED},
    "text.thread.releaseSelection": {"title": "Take a frame out of its thread", "fixture": "text-frames", "calls": [
        *THREADED,
        ("select.set", {"ids": ["$right"]}),
        ("text.thread.releaseSelection", {})]},
    "text.thread.remove": {"title": "Break a thread, keeping the text in place", "fixture": "text-frames", "calls": [
        *THREADED,
        ("text.thread.remove", {})]},
    "text.thread.info": {"title": "List the threads", "fixture": "text-frames", "picture": False, "calls": [
        *THREADED,
        ("text.thread.info", {})]},
    "text.tabs.set": {"title": "A price list with dot leaders", "calls": [
        ("menu", "text.create", {"x": 40, "y": 40, "text": "Coffee\t3.50\nTea\t2.80\nCake\t4.20", "size": 16,
                                 "area": {"width": 240, "height": 120}}),
        ("text.tabs.set", {"ids": ["$menu"], "stops": [{"position": 220, "align": "right", "leader": ". "}]})]},
    "text.tabs.get": {"title": "Read the tab stops", "picture": False, "calls": [
        ("menu", "text.create", {"x": 40, "y": 40, "text": "Coffee\t3.50", "size": 16}),
        ("text.tabs.set", {"ids": ["$menu"], "stops": [{"position": 160, "align": "decimal", "alignOn": "."}]}),
        ("text.tabs.get", {"ids": ["$menu"]})]},
    "text.tabs.clear": {"title": "Clear the tab stops", "calls": [
        ("menu", "text.create", {"x": 40, "y": 100, "text": "Coffee\t3.50", "size": 20}),
        ("text.tabs.set", {"ids": ["$menu"], "stops": [{"position": 200, "align": "right"}]}),
        ("text.tabs.clear", {"ids": ["$menu"]})]},
    "text.setFormat": {"title": "Small capitals, set wide", "fixture": "text", "calls": [
        ("text.setStyle", {"ids": ["$label"], "size": 36}),
        ("text.setFormat", {"ids": ["$label"], "smallCaps": True, "hScale": 120})]},
}
