"""Examples for the type.* commands."""

FIXTURES = {
    "type-big": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("word", "text.create", {"x": 40, "y": 110, "text": "Results", "size": 48}),
    ],
}
FIXTURE_NOTES = {"type-big": "a document with the word “Results” in 48 pt, selected"}

EXAMPLES = {
    "type.orientation.vertical": {"title": "Vertical writing", "calls": [
        ("word", "text.create", {"x": 160, "y": 20, "text": "縦書きの文字", "size": 24}),
        ("type.orientation.vertical", {"ids": ["$word"]})]},
    "type.orientation.horizontal": {"title": "Back to horizontal writing", "calls": [
        ("word", "text.create", {"x": 60, "y": 110, "text": "Horizontal", "size": 32, "vertical": True}),
        ("type.orientation.horizontal", {"ids": ["$word"]})]},
    "type.createOutlines": {"title": "Turn text into outlines", "fixture": "type-big", "calls": [
        ("type.createOutlines", {}),
        ("paint.setFill", {"color": "#3B5BDB"})]},
    "type.changeCase": {"title": "Change to upper case", "fixture": "type-big", "calls": [
        ("type.changeCase", {"case": "upper", "ids": ["$word"]})]},
    "type.smartPunctuation": {"title": "Curly quotes and dashes", "calls": [
        ("quote", "text.create", {"x": 30, "y": 110, "text": "\"Pages 10--12...\"", "size": 28}),
        ("type.smartPunctuation", {"scope": "document"})]},
    "type.convertToAreaType": {"title": "Point type to area type", "fixture": "type-big", "calls": [
        ("type.convertToAreaType", {"ids": ["$word"]})]},
    "type.convertToPointType": {"title": "Area type to point type", "calls": [
        ("box", "text.create", {"x": 40, "y": 40, "text": "Wrapped lines become line breaks", "size": 20,
                                "area": {"width": 180, "height": 100}}),
        ("type.convertToPointType", {"ids": ["$box"]})]},
    "type.pathOptions": {"title": "Skewed type on a curve", "calls": [
        ("wave", "shape.arc", {"x1": 30, "y1": 150, "x2": 290, "y2": 50}),
        ("onpath", "text.createInPath", {"path": "$wave", "mode": "onPath", "text": "Type rides the curve",
                                         "size": 20}),
        ("type.pathOptions", {"ids": ["$onpath"], "start": 0.1, "effect": "skew"})]},
    "type.fillPlaceholder": {"title": "Fill a frame with placeholder text", "calls": [
        ("box", "text.create", {"x": 40, "y": 40, "text": "", "size": 11, "area": {"width": 240, "height": 120}}),
        ("type.fillPlaceholder", {"ids": ["$box"]})]},
    "type.insert": {"title": "Append a registered sign", "fixture": "type-big", "calls": [
        ("type.insert", {"char": "registered"})]},
    "type.fitHeadline": {"title": "Fit a headline to its frame width", "calls": [
        ("head", "text.create", {"x": 40, "y": 60, "text": "SUMMER", "size": 32, "area": {"width": 240, "height": 60}}),
        ("type.fitHeadline", {"ids": ["$head"]})]},
    "type.touch": {"title": "Lift one letter and turn another", "fixture": "type-big", "calls": [
        ("type.touch", {"id": "$word", "index": 1, "dy": -12}),
        ("type.touch", {"id": "$word", "index": 6, "rotate": -20, "scaleX": 1.2, "scaleY": 1.2})]},
    "type.touchInfo": {"title": "The boxes of a word's characters", "fixture": "type-big", "picture": False, "calls": [
        ("type.touchInfo", {"id": "$word", "index": 0})]},
    "type.opticalMargin": {"title": "Hang a quotation's marks outside the frame", "calls": [
        ("quote", "text.create", {"x": 60, "y": 40, "size": 16, "area": {"width": 200, "height": 120},
                                  "text": "“A plotted line is a claim.” Each axis should help a reader test it."}),
        ("type.opticalMargin", {"on": True})]},
}
