import numpy as np
import splinx.math as sm
from splinx import draw as sx

# three regular polyhedra as line drawings: their edges as plain paths, the hidden ones dashed
with sx.doc("3d-wireframes-polyhedra", 600, 230):
    for k, (name, turn) in enumerate([("cube", (-24, 32, 0)), ("dodecahedron", (-24, 32, 0)), ("icosahedron", (0, 20, 0))]):
        V, F = sm.PLATONIC[name]
        # the box the model is fitted in, so that every polyhedron turns within the same circle
        box = 160 * np.ptp(V, axis=0).max() / (2 * np.linalg.norm(V, axis=1).max())
        cx = 100 + 200 * k
        solid = sx.model((V, F), cx - box / 2, 95 - box / 2, box, box, turn=turn)
        # outline: the edges between faces that meet at an angle (no triangulation diagonals)
        sx.expand_wireframes(solid, edges="outline", hidden="dash", color="#16143C", width=1.2)
        sx.text(name, cx, 210, 14, "#16143C", anchor="center")
