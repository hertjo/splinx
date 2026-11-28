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
    "equation.steps": {"title": "Solve 2x + 3 = 7 in three steps", "fixture": "equation-one", "picture": False,
                       "calls": [("equation.create", {"latex": "2x + 3 = 7", "x": 160, "y": 170, "size": 18, "anchor": "center"}),
                                 ("equation.steps", {"steps": [{"latex": "2x + 3 = 7", "t": 0}, {"latex": "2x = 7 - 3", "t": 1.5},
                                                                    {"latex": "2x = 4", "t": 3}, {"latex": "x = 2", "t": 4.5}]})]},
    "equation.stepOptions": {"title": "Make one step quicker", "fixture": "equation-one", "picture": False,
                             "calls": [("equation.steps", {"id": "$eq", "steps": [{"latex": r"\displaystyle\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}", "t": 0},
                                                                                {"latex": r"\displaystyle\left(\int_{-\infty}^{\infty} e^{-x^2}\,dx\right)^2 = \pi", "t": 2}]}),
                                       ("equation.stepOptions", {"id": "$eq", "t": 2, "duration": 0.6, "ease": "out"})]},
    "equation.insertStep": {"title": "Copy a step to edit into the next", "fixture": "equation-one", "picture": False,
                            "calls": [("equation.create", {"latex": "2x + 3 = 7", "x": 160, "y": 170, "size": 18, "anchor": "center"}),
                                      ("equation.steps", {"steps": [{"latex": "2x + 3 = 7", "t": 0}, {"latex": "2x = 7 - 3", "t": 1.5}]}),
                                      ("equation.insertStep", {"t": 1.5, "latex": "2x = 4"})]},
    "equation.list": {"title": "Every equation in the document", "fixture": "equation-one", "picture": False,
                      "calls": [
        ("equation.create", {"latex": r"$E = mc^2$", "x": 160, "y": 170, "size": 18, "anchor": "center"}),
        ("equation.list", {})]},
}
