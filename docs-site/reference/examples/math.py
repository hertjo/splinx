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
    "math-thales": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("fig", "math.construction.create", {"x": 0, "y": 0, "width": 320, "height": 200, "span": 6, "objects": {
            "O": {"kind": "point", "x": 0, "y": 0}, "B": {"kind": "point", "x": 2, "y": 0},
            "c": {"kind": "circle", "of": ["O", "B"]}, "A": {"kind": "reflect", "of": ["B", "O"]},
            "P": {"kind": "on", "of": ["c"], "t": 2.0}, "ab": {"kind": "segment", "of": ["A", "B"]},
            "pa": {"kind": "segment", "of": ["P", "A"]}, "pb": {"kind": "segment", "of": ["P", "B"]},
            "right": {"kind": "angle", "of": ["A", "P", "B"]}}}),
    ],
    "math-field": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("field", "math.field", {"x": 0, "y": 0, "width": 320, "height": 200, "preset": "vortex", "spacing": 12,
                                 "nullclines": False, "separatrices": False}),
    ],
    "math-plane": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("plane", "math.linearPlane", {"x": 0, "y": 0, "width": 320, "height": 200, "span": 8, "matrix": [[1, 0], [0, 1]]}),
    ],
}
FIXTURE_NOTES = {
    "math-field": "a 320 × 200 document filled with the phase portrait of a draining vortex (math.field)",
    "math-domain": "a 320 × 200 document with the domain colouring of (z² − a)/(z² + 1), a = 1, filling it",
    "math-art": "a dark 320 × 200 document with a violet five-pointed star in the middle",
    "math-plane": "a 320 × 200 document filled by a plane under the identity (math.linearPlane), 40 pt per unit",
    "math-thales": "a 320 × 200 document filled by a construction: a circle about O through B, its diameter AB, P on the circle, PA, PB and the angle at P",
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
    "math.construction.eval": {"title": "Euclid I.1: the apex of the equilateral triangle", "picture": False, "calls": [
        ("math.construction.eval", {"objects": {
            "A": {"kind": "point", "x": -2, "y": 0}, "B": {"kind": "point", "x": 2, "y": 0},
            "ca": {"kind": "circle", "of": ["A", "B"]}, "cb": {"kind": "circle", "of": ["B", "A"]},
            "C": {"kind": "intersect", "of": ["ca", "cb"], "which": 0}, "ac": {"kind": "length", "of": ["A", "C"]}}})]},
    "math.construction.create": {"title": "A triangle with its circumcircle and orthocentre", "calls": [
        ("file.new", {"width": 320, "height": 200}),
        ("math.construction.create", {"x": 0, "y": 0, "width": 320, "height": 200, "span": 9, "labelSize": 11, "objects": {
            "A": {"kind": "point", "x": -3, "y": -1.5}, "B": {"kind": "point", "x": 3, "y": -1.6},
            "C": {"kind": "point", "x": 0.6, "y": 2.2},
            "tri": {"kind": "polygon", "of": ["A", "B", "C"], "style": {"fill": "#1EAAF3"}},
            "cc": {"kind": "circumcircle", "of": ["A", "B", "C"]},
            "H": {"kind": "orthocenter", "of": ["A", "B", "C"]}}})]},
    "math.construction.add": {"title": "The tangents from a point to the circle", "fixture": "math-thales", "calls": [
        ("math.construction.add", {"id": "$fig", "objects": {
            "Q": {"kind": "point", "x": 2.7, "y": 1.5},
            "t0": {"kind": "tangent", "of": ["c", "Q"], "which": 0, "style": {"stroke": "#1EAAF3"}},
            "t1": {"kind": "tangent", "of": ["c", "Q"], "which": 1, "style": {"stroke": "#6B67EE"}}}})]},
    "math.construction.move": {"title": "P slides along the circle; the right angle stays", "fixture": "math-thales", "calls": [
        ("math.construction.move", {"id": "$fig", "name": "P", "t": 0.9})]},
    "math.construction.remove": {"title": "P and what is built from it go", "fixture": "math-thales", "calls": [
        ("math.construction.remove", {"id": "$fig", "names": ["P"]})]},
    "math.construction.list": {"title": "The construction's values and free numbers", "fixture": "math-thales", "picture": False, "calls": [
        ("math.construction.list", {"id": "$fig"})]},
    "math.construction.expand": {"title": "The figure as plain paths", "fixture": "math-thales", "calls": [
        ("math.construction.expand", {"id": "$fig"})]},
    "math.proof": {"title": "Three steps of Thales' proof", "fixture": "math-thales", "picture": False, "calls": [
        ("math.proof", {"id": "$fig", "statements": False, "steps": [
            {"kind": "given", "show": ["c", "ab", "A", "B", "P"]},
            {"kind": "claim", "show": ["pa", "pb"]},
            {"kind": "qed", "mark": ["right"]}]})]},
    "math.proof.template": {"title": "Thales' theorem, ready to play", "calls": [
        ("file.new", {"width": 480, "height": 270}),
        ("shape.rectangle", {"x": 0, "y": 0, "width": 480, "height": 270, "appearance": {"fill": "#08072A", "stroke": None}}),
        ("math.proof.template", {"name": "thales", "statements": False})]},
    "math.integrate": {"title": "The pendulum from (0.5, 2.3) for 5 time units, adaptive", "picture": False, "calls": [
        ("math.integrate", {"preset": "pendulum", "start": [0.5, 2.3], "t1": 5, "method": "rk45", "tol": 1e-9, "every": 20})]},
    "math.fixedPoints": {"title": "The Duffing oscillator's two wells and the saddle between them", "picture": False, "calls": [
        ("math.fixedPoints", {"preset": "duffing"})]},
    "math.streamlines": {"title": "Evenly spaced stream lines of a rotation", "picture": False, "calls": [
        ("math.streamlines", {"f": "[-y, x]", "window": [-1, -1, 1, 1], "spacing": 0.25})]},
    "math.separation": {"title": "Two Lorenz trajectories 1e-8 apart, and the Lyapunov exponent", "picture": False, "calls": [
        ("math.separation", {"preset": "lorenz", "t1": 25, "every": 500})]},
    "math.field": {"title": "The damped pendulum's phase portrait with one trajectory", "calls": [
        ("file.new", {"width": 320, "height": 200}),
        ("math.field", {"x": 0, "y": 0, "width": 320, "height": 200, "preset": "pendulum", "spacing": 12,
                        "trajectories": [[-6, 2.6]], "arrowGap": 70, "arrowSize": 4})]},
    "math.flow": {"title": "Comets running over a vortex's stream lines", "fixture": "math-field", "calls": [
        ("math.flow", {"over": "$field", "count": 1500, "trail": 0.5, "time": 3, "blend": "add", "size": 1, "tailWidth": 1})]},
    "math.flow3d": {"title": "The Lorenz attractor up to t = 30", "calls": [
        ("file.new", {"width": 320, "height": 200}),
        ("shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 200, "appearance": {"fill": "#08072A", "stroke": None}}),
        ("math.flow3d", {"preset": "lorenz", "time": 30, "unit": 3.4, "rotateX": -14, "lineWidth": 0.8})]},
    "math.separationPlot": {"title": "Two Lorenz trajectories 1e-9 apart, on a log scale", "calls": [
        ("file.new", {"width": 320, "height": 200}),
        ("shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 200, "appearance": {"fill": "#08072A", "stroke": None}}),
        ("math.separationPlot", {"x": 50, "y": 20, "width": 250, "height": 140, "labelSize": 9})]},
}
