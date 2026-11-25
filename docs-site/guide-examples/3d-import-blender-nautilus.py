import json
import math
import os
import struct

import numpy as np

from splinx import draw as sx
from splinx.anim import keys, space

# The nautilus's growth law drawn on the shell itself. The shell was modelled in Blender as a tube swept along the
# spiral r = a e^{bθ} (a = 5.2 cm, b = ln 3 / 2π) in its own plane; the node's place and turn in the file carry that
# spiral into the scene, where it is drawn as lines in space over the imported shell, turn by turn. The septa of the
# shell's chambers are marked one by one, and the equation steps to the growth per turn.
A_CM, B = 5.2, math.log(3) / (2 * math.pi)
ORANGE, CREAM, INK = "#FF8A3D", "#F3EEE6", "#1E1A17"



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


def spiral(room, M, th):
    """The shell's spiral at angle θ, lifted off the coil's plane towards the camera to just outside the shell's flank
    (its tube reaches 0.47 r out of the plane), so it is drawn over the shell."""
    r = A_CM / 100 * math.exp(B * th)
    local = np.array([r * math.cos(th), 0.9 * r, -r * math.sin(th), 1.0])     # Blender's (x, y, z) in glTF's axes
    return on_stage(room, (M @ local)[:3])


with sx.doc("3d-import-blender-nautilus", 960, 540):
    backdrop(960, 540)
    room = sx.import_scene("still-life.glb", animation=False)
    s = sx.session()
    shell, stand = room.member("Nautilus"), room.member("Shell Stand")
    shell.set(detail=20000)                                       # its full mesh, for the close-up
    space.frame(list(room), t=0.0)
    space.frame([shell, stand], t=1.6, margin=0.16)
    M = node_matrix("still-life.glb", "Nautilus")
    # the spiral, a turn at a time: three turns, oldest first
    for k in range(6):
        th = np.linspace(-6 * math.pi + k * math.pi, -5 * math.pi + k * math.pi, 40)
        seg = space.line([spiral(room, M, t) for t in th], width=2.2, color=ORANGE, scene=room.id)
        keys.key(seg, "opacity", 1.8 + 0.35 * k, 0, ease="linear")
        keys.key(seg, "opacity", 2.1 + 0.35 * k, 100)
    # the septa: a chamber every 30° over the last turn and a half, marked in order
    dots = []
    for k, th in enumerate(np.arange(-3 * math.pi, 0.01, math.pi / 6)):
        x, y, z = spiral(room, M, th)
        d = sx.circle(x, y, 0.5, fill=CREAM, stroke=ORANGE, width=0.3)
        dots.append((d, z, k))
    room.add(*[d for d, _, _ in dots], face=True)
    for d, z, k in dots:
        space.place(d, z=z, face=True)
        keys.key(d, "opacity", 3.9 + 0.12 * k, 0, ease="linear")
        keys.key(d, "opacity", 4.1 + 0.12 * k, 100)
    # the growth law, stepped to the growth per turn
    eq = s.ex("equation.create", latex=r"$r = a\,e^{b\theta}$", x=110, y=80, size=24, color=CREAM)["id"]
    s.ex("equation.steps", id=eq, steps=[
        {"latex": r"$\dfrac{r(\theta + 2\pi)}{r(\theta)} = e^{2\pi b}$", "t": 4.4},
        {"latex": r"$e^{2\pi b} = 3, \quad b = \dfrac{\ln 3}{2\pi} = 0.175$", "t": 6.4},
    ])
    s.ex("anim.settings", duration=8.5, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "3d-import-blender-nautilus.mp4"), scale=2)
