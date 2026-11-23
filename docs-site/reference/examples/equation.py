"""Examples for the equation.* commands."""

GAUSS = r"$\displaystyle\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}$"

FIXTURES = {
    "equation-one": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("eq", "equation.create", {"latex": GAUSS, "x": 160, "y": 110, "size": 24, "anchor": "center"}),
    ],
}
FIXTURE_NOTES = {"equation-one": "a document with the Gaussian integral typeset in 24 pt, selected"}

EXAMPLES = {
    "equation.create": {"title": "The Gaussian integral", "calls": [
        ("equation.create", {"latex": GAUSS, "x": 160, "y": 110, "size": 24, "anchor": "center",
                             "color": "#1F2A44"})]},
    "equation.edit": {"title": "Change the source and colour", "fixture": "equation-one", "calls": [
        ("equation.edit", {"id": "$eq", "latex": r"$\displaystyle\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6}$",
                           "color": "#3B5BDB"})]},
    "equation.preamble": {"title": "Set every equation in Euler", "fixture": "equation-one", "calls": [
        ("equation.preamble", {"font": "euler"})]},
    "equation.inspect": {"title": "Read an equation's source and size", "fixture": "equation-one", "picture": False,
                         "calls": [("equation.inspect", {"id": "$eq"})]},
    "equation.glyphs": {"title": "The glyphs, atoms and terms of a source", "fixture": "equation-one", "picture": False,
                        "calls": [("equation.glyphs", {"latex": "2x + 3 = 7", "spans": True})]},
    "equation.match": {"title": "Which glyph becomes which when 3 changes side", "fixture": "equation-one", "picture": False,
                       "calls": [("equation.match", {"a": "2x + 3 = 7", "b": "2x = 7 - 3"})]},
    "equation.list": {"title": "Every equation in the document", "fixture": "equation-one", "picture": False,
                      "calls": [
        ("equation.create", {"latex": r"$E = mc^2$", "x": 160, "y": 170, "size": 18, "anchor": "center"}),
        ("equation.list", {})]},
}
