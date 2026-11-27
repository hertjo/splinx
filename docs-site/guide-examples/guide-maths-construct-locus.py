import math
import os

from splinx import draw as sx
import splinx.math as sm

# A locus traced: P runs once round the circle; the tangent at P turns with it, and the foot F of the
# perpendicular from the fixed point Q to that tangent leaves its trail, a limaçon (the circle's pedal curve).
W, H = 960, 540
objects = {
    "O": {"kind": "point", "x": -0.8, "y": 0, "style": {"fill": "#C9C6FF"}},
    "K": {"kind": "point", "x": 1.4, "y": 0, "style": {"show": False}},
    "c": {"kind": "circle", "of": ["O", "K"], "style": {"stroke": "#6B67EE", "width": 2.0}},
    "P": {"kind": "on", "of": ["c"], "t": 0},
    "tan": {"kind": "tangent", "of": ["c", "P"], "style": {"stroke": "#9C9AE8", "width": 1.2}},
    "Q": {"kind": "point", "x": 0.6, "y": 0, "style": {"fill": "#FFFFFF"}},
    "F": {"kind": "foot", "of": ["Q", "tan"], "style": {"fill": "#1EAAF3"}},
    "qf": {"kind": "segment", "of": ["Q", "F"], "style": {"stroke": "#1EAAF3", "width": 1.4, "dash": True}},
    "trail": {"kind": "locus", "of": ["F", "P"], "param": "t", "from": 0, "to": 2 * math.pi, "n": 480, "trace": True,
              "style": {"stroke": "#1EAAF3", "width": 3.0}},
}
with sx.doc("guide-maths-construct-locus", W, H):
    P = sx.Plot(0, 0, W, H, (-6.4, 6.4), (-3.6, 3.6))
    G = sm.construction(P, objects, label_size=18, point_size=4.5)
    G.key("P", "t", 0.4, 0.0, ease="linear")
    G.key("P", "t", 6.4, 2 * math.pi)
    s = sx.session()
    s.ex("anim.settings", duration=7.4, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-construct-locus.mp4"), scale=2, audio=False)
