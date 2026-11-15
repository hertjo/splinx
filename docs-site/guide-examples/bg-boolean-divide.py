import numpy as np
from splinx import draw as sx
from splinx.geo.booleans import _engine, _node_d

# Three overlapping discs cut into the faces of their arrangement by the engine's own Divide. Each face is tinted
# by the set of discs that cover it, read off at a point inside the face: these are the flags every Pathfinder
# operation and the Shape Builder decide on.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
R = 70
C = {"a": (275.0, 95.0), "b": (365.0, 95.0), "c": (320.0, 170.0)}
TINT = {1: "#EEF1FB", 2: "#C8D2F5", 3: "#8FA3EC"}


def disc_d(cx, cy):
    k = 0.5523 * R
    return (f"M{cx + R},{cy} C{cx + R},{cy + k} {cx + k},{cy + R} {cx},{cy + R} "
            f"C{cx - k},{cy + R} {cx - R},{cy + k} {cx - R},{cy} C{cx - R},{cy - k} {cx - k},{cy - R} {cx},{cy - R} "
            f"C{cx + k},{cy - R} {cx + R},{cy - k} {cx + R},{cy} Z")


s = _engine()
r = s.ex("file.new", width=640, height=300)
try:
    ids = [s.ex("path.create", d=disc_d(*C[k]), closed=True)["id"] for k in "abc"]
    s.ex("select.set", ids=ids)
    res = s.ex("object.pathfinder.divide")
    faces = []

    def collect(node):
        kids = node.get("kind", {}).get("group", {}).get("children") if isinstance(node.get("kind"), dict) else None
        if kids is None:
            kids = node.get("kind", {}).get("children")
        if kids and "path" not in node.get("kind", {}):
            for k in kids:
                collect(k)
        else:
            faces.append(_node_d(node))

    for i in res["ids"]:
        collect(s.ex("document.node", id=i))
finally:
    s.ex("file.close", index=r["index"])


def inside_point(d):
    # the centroid of the face's on-curve points is inside these convex-ish faces
    nums = [float(t) for t in d.replace("M", " ").replace("C", " ").replace("Z", " ").replace(",", " ").split()]
    P = np.array(nums).reshape(-1, 2)
    return P.mean(axis=0)


with sx.doc("bg-boolean-divide", 640, 262):
    labels = []
    for d in faces:
        q = inside_point(d)
        cover = "".join(k for k in "abc" if np.hypot(*(q - np.array(C[k]))) < R)
        sx.session().queue("path.create", d=d, closed=True,
                           appearance={"fill": TINT[len(cover)], "stroke": "#FFFFFF", "width": 2.0, "join": "round"})
        labels.append((q, cover))
    for q, cover in labels:
        sx.tex("$" + cover + "$", q[0], q[1], 14, INK, anchor="center", valign="middle")
    sx.tex(r"$a$", C["a"][0] - R - 12, C["a"][1], 14, BLUE, anchor="right", valign="middle")
    sx.tex(r"$b$", C["b"][0] + R + 12, C["b"][1], 14, BLUE, anchor="left", valign="middle")
    sx.tex(r"$c$", C["c"][0], C["c"][1] + R + 8, 14, BLUE, anchor="center", valign="top")
