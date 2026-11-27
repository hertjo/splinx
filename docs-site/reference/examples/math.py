"""Examples for the math.* commands."""

FIXTURES = {
    "math-domain": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("d", "math.domainColor", {"f": "(z^2 - a)/(z^2 + 1)", "a": 1, "x": 10, "y": 10, "width": 300, "height": 180,
                                   "span": 4}),
    ],
    "math-art": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("bg", "shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 200, "appearance": {"fill": "#08072A", "stroke": None}}),
        ("star", "shape.star", {"cx": 160, "cy": 100, "radius1": 80, "radius2": 36, "points": 5,
                                "appearance": {"fill": "#6B67EE", "stroke": "#C9C6FF", "width": 2}}),
    ],
    "math-plane": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("plane", "math.linearPlane", {"x": 0, "y": 0, "width": 320, "height": 200, "span": 8, "matrix": [[1, 0], [0, 1]]}),
    ],
}
FIXTURE_NOTES = {
    "math-domain": "a 320 × 200 document with the domain colouring of (z² − a)/(z² + 1), a = 1, filling it",
    "math-art": "a dark 320 × 200 document with a violet five-pointed star in the middle",
    "math-plane": "a 320 × 200 document filled by a plane under the identity (math.linearPlane), 40 pt per unit",
}

EXAMPLES = {
    "math.eval": {"title": "Values of f at points", "picture": False, "calls": [
        ("math.eval", {"f": "(z^2 - a)/(z^2 + 1)", "z": [[0.5, 0.25], [2, 0], [0, 1]], "params": {"a": 1, "aIm": 0.5}})]},
    "math.zeros": {"title": "Zeros and poles with their orders", "picture": False, "calls": [
        ("math.zeros", {"f": "(z - 1)^2 * (z + 1) / (z^2 + 1)", "window": [-2, -2, 2, 2]})]},
    "math.domainColor": {"title": "A rational function with its zeros and poles marked", "calls": [
        ("file.new", {"width": 320, "height": 200}),
        ("math.domainColor", {"f": "(z - 1)^2 * (z + 1) / (z^2 + 1)", "x": 0, "y": 0, "width": 320, "height": 200,
                              "span": 4.4, "marks": True, "phaseLines": 6})]},
    "math.grid": {"title": "A grid bent by exp(z)", "calls": [
        ("file.new", {"width": 320, "height": 200}),
        ("shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 200, "appearance": {"fill": "#08072A", "stroke": None}}),
        ("math.grid", {"f": "exp(z)", "x": 60, "y": 0, "width": 200, "height": 200, "span": 4, "step": 0.25, "minor": 1})]},
    "math.conformalMap": {"title": "A star pushed halfway through z²", "fixture": "math-art", "calls": [
        ("math.conformalMap", {"ids": ["$star"], "f": "z^2", "t": 0.6, "span": 3})]},
    "math.eigen": {"title": "What a symmetric matrix does", "picture": False, "calls": [
        ("math.eigen", {"matrix": [[2, 1], [1, 2]]})]},
    "math.matrixPath": {"title": "Why the auto path turns rather than shrinks", "picture": False, "calls": [
        ("math.matrixPath", {"to": [[0.5, -1.5], [1.5, 0.5]], "t": [0, 0.5, 1]})]},
    "math.linearPlane": {"title": "A shear with its eigenline, unit cell and det", "calls": [
        ("file.new", {"width": 320, "height": 200}),
        ("math.linearPlane", {"x": 0, "y": 0, "width": 320, "height": 200, "span": 8, "matrix": [[1, 1], [0, 1]],
                              "eigen": True, "labelSize": 10})]},
    "math.linearMap": {"title": "A star through a shear, half way", "fixture": "math-art", "calls": [
        ("math.linearMap", {"ids": ["$star"], "matrix": [[1, 1], [0, 1]], "t": 0.5})]},
    "math.linearSequence": {"title": "A shear, then a quarter turn of it, then back", "fixture": "math-plane", "picture": False, "calls": [
        ("math.linearSequence", {"id": "$plane", "apply": [[[1, 1], [0, 1]], [[0, -1], [1, 0]]], "inverse": True,
                                 "duration": 1, "hold": 0.5})]},
    "math.linearSpace": {"title": "The unit cube sheared into a parallelepiped", "calls": [
        ("file.new", {"width": 320, "height": 200}),
        ("shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 200, "appearance": {"fill": "#08072A", "stroke": None}}),
        ("math.linearSpace", {"matrix": [[1, 0, 0.8], [0, 1, 0.5], [0, 0, 1]], "unit": 36, "lattice": 1})]},
}
