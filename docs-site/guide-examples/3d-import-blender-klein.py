import json
import math
import os
import struct

import numpy as np

from splinx import draw as sx
from splinx.anim import keys, space

# The glass Klein bottle is a loop of circles: the base is a surface of revolution (the inner tube runs down the axis,
# flares into the flat bottom and rises as the body's wall), and from the bulb's shoulder a tube sweeps up, over and
# down through the wall back into the inner tube. That construction, computed here as in the build script, is drawn
# over the imported glass as a wireframe of lines in space. A point then travels once round the loop with the
# surface's normal: it comes back to where it started with the normal pointing the other way. The surface has one side.
CREAM, ORANGE, TEAL, INK = "#F3EEE6", "#FF8A3D", "#7FD4C1", "#1E1A17"



def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)

def node_matrix(path, name):
    """The 4 × 4 world matrix of a top-level node of a .glb (glTF's axes: y up, z to the front)."""
    data = open(path, "rb").read()
    doc = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
    nd = next(n for n in doc["nodes"] if n.get("name") == name)
    x, y, z, w = nd.get("rotation", [0, 0, 0, 1])
    R = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                  [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                  [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
    M = np.eye(4)
    M[:3, :3] = R * np.array(nd.get("scale", [1, 1, 1]))
    M[:3, 3] = nd.get("translation", [0, 0, 0])
    return M


def on_stage(room, q):
    """A point of the file (metres, glTF's axes) as a scene point: x, y on the page, z up off it."""
    s, (ox, oy) = room.scale, room.origin
    return (ox + s * q[0], oy + s * q[2], s * q[1])


def catmull(points, n):
    P = [np.array(p, float) for p in points]
    P = [2 * P[0] - P[1]] + P + [2 * P[-1] - P[-2]]
    out = []
    for k in range(1, len(P) - 2):
        p0, p1, p2, p3 = P[k - 1], P[k], P[k + 1], P[k + 2]
        for t in np.linspace(0, 1, n, endpoint=False):
            out.append(0.5 * (2 * p1 + (p2 - p0) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t + (3 * p1 - p0 - 3 * p2 + p3) * t ** 3))
    out.append(P[-2])
    return out


def rings():
    """The bottle's circles (centre, e1, e2, radius) in Blender's local axes, as the build script makes them."""
    ex, ey = np.array([1.0, 0, 0]), np.array([0, 1.0, 0])
    base = [(0.012, 0.050), (0.012, 0.030), (0.016, 0.014), (0.026, 0.005), (0.038, 0.0015), (0.050, 0.004),
            (0.060, 0.016), (0.066, 0.040), (0.066, 0.066), (0.060, 0.092), (0.046, 0.114), (0.030, 0.130),
            (0.020, 0.145), (0.016, 0.160)]
    out = [(np.array([0, 0, z]), ex, ey, r) for r, z in catmull(base, 8)]
    neck = [(0, 0, 0.160), (0, 0, 0.185), (0.012, 0, 0.212), (0.045, 0, 0.226), (0.080, 0, 0.212), (0.100, 0, 0.180),
            (0.100, 0, 0.140), (0.088, 0, 0.110), (0.060, 0, 0.088), (0.030, 0, 0.072), (0.008, 0, 0.060), (0, 0, 0.050)]
    pts = catmull(neck, 12)
    e1 = ex.copy()
    for k in range(1, len(pts)):
        t = pts[min(k + 1, len(pts) - 1)] - pts[k - 1]
        t /= np.linalg.norm(t)
        e1 = e1 - t * np.dot(e1, t)
        e1 /= np.linalg.norm(e1)
        q = k / (len(pts) - 1)
        r = 0.016 + (0.011 - 0.016) * min(1, q / 0.12) + (0.012 - 0.011) * max(0, (q - 0.85) / 0.15)
        out.append((pts[k], e1.copy(), np.cross(t, e1), r))
    return out


def surface(ring, phi):
    c, e1, e2, r = ring
    return c + r * (math.cos(phi) * e1 + math.sin(phi) * e2)


with sx.doc("3d-import-blender-klein", 960, 540):
    backdrop(960, 540)
    room = sx.import_scene("still-life.glb", animation=False)
    s = sx.session()
    bottle = room.member("Klein Bottle")
    space.frame(list(room), t=0.0)
    space.frame([bottle], t=1.6, margin=0.1)
    M = node_matrix("still-life.glb", "Klein Bottle")
    to_scene = lambda p: on_stage(room, (M @ np.array([p[0], p[2], -p[1], 1.0]))[:3])   # Blender local → glTF → stage
    R = rings()
    wires = []
    for ring in R[::6]:
        wires.append(space.line([to_scene(surface(ring, f)) for f in np.linspace(0, 2 * math.pi, 33)], width=0.6, color=CREAM, scene=room.id))
    for f in np.linspace(0, 2 * math.pi, 9)[:-1]:
        wires.append(space.line([to_scene(surface(ring, f)) for ring in R], width=0.6, color=CREAM, scene=room.id))
    for w in wires:
        keys.key(w, "opacity", 1.6, 0, ease="linear")
        keys.key(w, "opacity", 2.4, 55)
    # once round the loop along φ = π/2, with the surface's normal carried continuously
    path, normals = [], []
    phi, d = math.pi / 2, 0.02
    for i in range(1, len(R) - 1):
        p = surface(R[i], phi)
        n = np.cross(surface(R[i + 1], phi) - surface(R[i - 1], phi), surface(R[i], phi + d) - surface(R[i], phi - d))
        n /= np.linalg.norm(n)
        if normals and np.dot(n, normals[-1]) < 0:
            n = -n
        path.append(p)
        normals.append(n)
    print(f"normal at the start {np.round(normals[0], 2)}, back at the start {np.round(normals[-1], 2)}")
    space.line([to_scene(p) for p in path], width=1.8, color=ORANGE, dash=[3, 2], scene=room.id)
    arrow = space.line([to_scene(path[0]), to_scene(path[0] + 0.045 * normals[0])], width=3.0, color=TEAL, scene=room.id)
    dot = sx.circle(*to_scene(path[0])[:2], 0.7, fill=ORANGE, stroke=CREAM, width=0.25)
    room.add(dot, z=to_scene(path[0])[2], face=True)
    x0, y0, _ = to_scene(path[0])
    T0, T1 = 2.6, 7.6
    for i in range(0, len(path), 3):
        t = T0 + (T1 - T0) * i / (len(path) - 1)
        a, b = to_scene(path[i]), to_scene(path[i] + 0.045 * normals[i])
        for k in range(3):
            keys.key(arrow, f"effect:threeD.line:/points/0/{k}", t, a[k], ease="linear")
            keys.key(arrow, f"effect:threeD.line:/points/1/{k}", t, b[k], ease="linear")
        keys.key(dot, "x", t, a[0] - x0, ease="linear")
        keys.key(dot, "y", t, a[1] - y0, ease="linear")
        keys.key(dot, "z", t, a[2], ease="linear")
    eq = s.ex("equation.create", latex=r"$\mathbf{p}(s, \varphi) = \mathbf{c}(s) + r(s)\,(\cos\varphi\,\mathbf{e}_1 + \sin\varphi\,\mathbf{e}_2)$",
              x=36, y=60, size=20, color=CREAM)["id"]
    s.ex("equation.steps", id=eq, steps=[{"latex": r"$\mathbf{n}(\text{once round}) = -\,\mathbf{n}(\text{start})$", "t": 7.9}])
    s.ex("anim.settings", duration=9.5, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "3d-import-blender-klein.mp4"), scale=2)
