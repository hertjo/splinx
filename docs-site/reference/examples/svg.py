"""Examples for the svg.* commands (Window › SVG Interactivity: event handlers, titles and scripts in SVG output)."""

FIXTURES = {
    "svg-bar": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("bar", "shape.rectangle", {"x": 120, "y": 60, "width": 80, "height": 100}),
        (None, "paint.setFill", {"color": "#3B5BDB"}),
    ],
}
FIXTURE_NOTES = {"svg-bar": "a document with one blue bar, selected"}

EXAMPLES = {
    "svg.setInteractivity": {"title": "A tooltip and a click handler on a bar", "fixture": "svg-bar", "calls": [
        ("svg.setInteractivity", {"title": "Thursday: 22 samples", "events": {"onclick": "show('Thu', 22)"}})]},
    "svg.interactivity": {"title": "What a bar runs, and the linked scripts", "fixture": "svg-bar", "picture": False, "calls": [
        ("svg.setInteractivity", {"events": {"onmouseover": "evt.target.style.opacity = 0.7"}}),
        ("svg.interactivity", {})]},
    "svg.setScripts": {"title": "Link the page's script", "fixture": "svg-bar", "picture": False, "calls": [
        ("svg.setScripts", {"scripts": ["bars.js"]})]},
}
