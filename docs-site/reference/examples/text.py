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

STEPS = "Sample a noisy backbone\nDenoise it step by step\nRefine the structure"
LIST_AREA = {"width": 240, "height": 90}
FIXTURES["text-list"] = [
    (None, "file.new", {"width": 320, "height": 200}),
    ("steps", "text.create", {"x": 40, "y": 50, "text": STEPS, "size": 14, "area": LIST_AREA}),
    (None, "select.set", {"ids": []}),
]
FIXTURES["text-bullets"] = [
    (None, "file.new", {"width": 320, "height": 200}),
    ("steps", "text.create", {"x": 40, "y": 50, "text": STEPS, "size": 14, "area": LIST_AREA}),
    (None, "text.list.bullets", {"id": "$steps"}),
    (None, "select.set", {"ids": []}),
]
FIXTURES["text-two-lists"] = [
    (None, "file.new", {"width": 320, "height": 200}),
    ("first", "text.create", {"x": 40, "y": 30, "text": "Sample\nDenoise", "size": 14, "area": {"width": 240, "height": 50}}),
    (None, "text.list.numbers", {"id": "$first"}),
    ("second", "text.create", {"x": 40, "y": 110, "text": "Refine\nScore", "size": 14, "area": {"width": 240, "height": 50}}),
    (None, "text.list.numbers", {"id": "$second"}),
    (None, "select.set", {"ids": []}),
]
FIXTURE_NOTES["text-list"] = "a document with three steps as paragraphs of area type"
FIXTURE_NOTES["text-bullets"] = "a document with three steps as a bulleted list"
FIXTURE_NOTES["text-two-lists"] = "a document with two numbered lists of two items each, one above the other"
DENOISE = STEPS.index("Denoise")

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
    "text.thread.remove": {"title": "Break a thread, then enlarge the left frame's text: none of it flows on",
                           "fixture": "text-frames", "calls": [
        *THREADED,
        ("text.thread.remove", {}),
        ("text.setRangeStyle", {"id": "$left", "size": 16})]},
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
    # lists
    "text.list.set": {"title": "Numbered steps with lettered sub-steps", "fixture": "text-list", "calls": [
        ("text.list.set", {"id": "$steps", "kind": "number", "numbers": ["1.", "a)"]}),
        ("text.list.indent", {"id": "$steps", "start": DENOISE, "end": DENOISE})]},
    "text.list.bullets": {"title": "Bullet the steps", "fixture": "text-list", "calls": [
        ("text.list.bullets", {"id": "$steps"})]},
    "text.list.numbers": {"title": "Number the steps", "fixture": "text-list", "calls": [
        ("text.list.numbers", {"id": "$steps"})]},
    "text.list.none": {"title": "Back to plain paragraphs", "fixture": "text-bullets", "calls": [
        ("text.list.none", {"id": "$steps"})]},
    "text.list.indent": {"title": "Nest the second item", "fixture": "text-bullets", "calls": [
        ("text.list.indent", {"id": "$steps", "start": DENOISE, "end": DENOISE})]},
    "text.list.outdent": {"title": "Bring a nested item back out", "fixture": "text-bullets", "calls": [
        ("text.list.indent", {"id": "$steps"}),
        ("text.list.outdent", {"id": "$steps", "start": 0, "end": 0})]},
    "text.list.continue": {"title": "Number on from the list above", "fixture": "text-two-lists", "calls": [
        ("text.list.continue", {"id": "$second"})]},
    "text.list.restart": {"title": "Start a list at 5", "fixture": "text-list", "calls": [
        ("text.list.numbers", {"id": "$steps"}),
        ("text.list.restart", {"id": "$steps", "start": 5})]},
    # citations, footnotes and fields
    "text.insertCitation": {"title": "Cite two works at the end of a sentence", "fixture": "bib-works", "calls": [
        ("claim", "text.create", {"x": 20, "y": 60, "text": "Structure prediction now reaches near-experimental accuracy.",
                                  "size": 11, "area": {"width": 320, "height": 40}}),
        ("text.insertCitation", {"id": "$claim", "keys": ["jumper2021", "watson2023"], "at": 59})]},
    "text.editField": {"title": "Cite one work instead of two", "fixture": "bib-cited", "calls": [
        ("text.editField", {"id": "$caption", "at": 39, "keys": ["watson2023"]})]},
    "text.insertFootnote": {"title": "A footnote in a text frame",
                            # the note is set at the foot of its own frame, inside the frame's bounds
                            "lint_ok": True, "calls": [
        ("note", "text.create", {"x": 40, "y": 40, "text": "Every sample took 40 denoising steps.", "size": 12,
                                 "area": {"width": 240, "height": 60}}),
        ("text.insertFootnote", {"id": "$note", "at": 36, "note": "On one GPU, about two seconds per sample."})]},
    "text.nudgeStyle": {"title": "Four steps larger", "fixture": "text", "calls": [
        ("text.nudgeStyle", {"id": "$label", "attr": "size", "steps": 4})]},
    "text.glyphGuides": {"title": "The baseline, x-height and cap height of a label", "fixture": "text", "picture": False,
                         "calls": [("text.glyphGuides", {"id": "$label"})]},
}
