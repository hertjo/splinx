import os

from splinx import draw as sx
import splinx.math as sm

# A triangle with its circumcircle, centroid, orthocentre and the Euler line through them, natively: one
# Construction effect. Its vertex C is keyed round a loop, as a drag would move it; everything else is worked out
# from A, B and C in every frame.
W, H = 960, 540
objects = {
    "A": {"kind": "point", "x": -3.2, "y": -1.6},
    "B": {"kind": "point", "x": 3.0, "y": -1.8},
    "C": {"kind": "point", "x": 0.4, "y": 2.4},
    "tri": {"kind": "polygon", "of": ["A", "B", "C"], "style": {"fill": "#1EAAF3", "width": 2.2}},
    "cc": {"kind": "circumcircle", "of": ["A", "B", "C"], "style": {"stroke": "#6B67EE", "width": 1.8}},
    "O": {"kind": "circumcenter", "of": ["A", "B", "C"], "style": {"fill": "#6B67EE"}},
    "G": {"kind": "centroid", "of": ["A", "B", "C"], "style": {"fill": "#C9C6FF"}},
    "H": {"kind": "orthocenter", "of": ["A", "B", "C"], "style": {"fill": "#FFFFFF"}},
    "euler": {"kind": "line", "of": ["O", "H"], "style": {"stroke": "#C9C6FF", "dash": True, "width": 1.4}},
    "ma": {"kind": "midpoint", "of": ["B", "C"], "style": {"label": False, "r": 2.5}},
    "mb": {"kind": "midpoint", "of": ["C", "A"], "style": {"label": False, "r": 2.5}},
    "mc": {"kind": "midpoint", "of": ["A", "B"], "style": {"label": False, "r": 2.5}},
    "nine": {"kind": "circumcircle", "of": ["ma", "mb", "mc"], "style": {"stroke": "#9C9AE8", "width": 1.2, "dash": True}},
}
with sx.doc("guide-maths-construct-drag", W, H):
    P = sx.Plot(0, 0, W, H, (-8.0, 8.0), (-4.5, 4.5))
    G = sm.construction(P, objects, label_size=18, point_size=4.5, line_width=1.8)
    path = [(0.4, 2.4), (-2.2, 2.9), (-3.6, 0.8), (-1.0, 3.6), (2.6, 2.6), (1.6, 0.4), (0.4, 2.4)]
    for k, (x, y) in enumerate(path):
        G.key("C", "x", 0.5 + 1.2 * k, x, ease="smooth")
        G.key("C", "y", 0.5 + 1.2 * k, y, ease="smooth")
    s = sx.session()
    s.ex("anim.settings", duration=8.4, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-construct-drag.mp4"), scale=2, audio=False)
