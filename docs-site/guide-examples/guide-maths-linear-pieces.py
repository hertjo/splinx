from splinx import draw as sx
import splinx.math as sm

# One matrix, M = [[1.5, 1], [0.5, 1.2]], four ways, each a native plane (math.linearPlane): the basis vectors and the
# unit cell with det; the eigenlines with their eigenvalues; the unit circle, its ellipse and the singular vectors;
# the row view with a probe vector and its column walk.
M = [[1.5, 1], [0.5, 1.2]]
W, H = 960, 560
with sx.doc("guide-maths-linear-pieces", W, H):
    views = [
        ("basis, cell, det", {}),
        ("eigen", {"eigen": True, "cell": False, "det": False}),
        ("svd", {"svd": True, "cell": False, "det": False, "basis": False}),
        ("rows, probe", {"rows": True, "probe": [1, -1], "cell": False, "det": False}),
    ]
    for i, (name, opts) in enumerate(views):
        x, y = 10 + (i % 2) * 475, 10 + (i // 2) * 275
        P = sx.Plot(x, y, 465, 265, (-4.4, 4.4), (-2.5, 2.5))
        sm.linear_plane(P, M, label_size=12, **opts)
        sx.text(name, x + 12, y + 252, 13, "#ECE9FF")
