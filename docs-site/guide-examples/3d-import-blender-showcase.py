import json
import math
import os
import struct

import numpy as np

from splinx import draw as sx
from splinx.anim import keys, space

# The page's showcase: one imported scene and one 36 s Timeline. The camera visits the orrery (labels that follow
# the planets, Kepler's law stepping), the nautilus (its growth spiral drawn on the shell), the Klein bottle (its
# construction as a wireframe, a normal carried once round the loop and coming back reversed) and the orrery's gear
# train, where the crank runs up to speed and every gear and arm follows through the train; then it pulls back to the
# whole table. One number is keyed for the whole orrery, the crank's turn; every
# other move is a key or an expression. Its opening and its gear-train segment are ray traced (SX_SHOWCASE_TRACED
# writes the document they are rendered from); the rest is drawn as vector faces.
A_CM, B = 5.2, math.log(3) / (2 * math.pi)
CREAM, ORANGE, TEAL, INK = "#F3EEE6", "#FF8A3D", "#7FD4C1", "#1E1A17"
COLORS = {"Mercury": "#B8B0A6", "Venus": "#E8C98A", "Earth": "#6FA8E8", "Jupiter": "#E0A070", "Saturn": "#F0D890"}
ARMS = {"Mercury": 5.5, "Venus": 8.3, "Earth": 11.2, "Jupiter": 14.8, "Saturn": 18.5}
LEVELS = [("Orrery Base", "Base Ring", "Ring Leg 1", "Ring Leg 2", "Ring Leg 3", "Lay Bearing"),
          ("Zodiac Ring", "Ring Ticks"), ("Column",), ("Crank", "Crank Arm", "Crank Knob", "Lay Shaft")]
for name in ("Saturn", "Jupiter", "Earth", "Venus", "Mercury"):            # the gear pairs, lowest first
    LEVELS.append((f"{name} Gear", f"{name} Lay Gear"))
for name in ("Mercury", "Venus", "Earth", "Jupiter", "Saturn"):
    LEVELS.append(tuple(f"{name} {part}" for part in ("Tube", "Rod", "Joint", "Post")) + (name,) +
                  (("Moon Rod", "Moon") if name == "Earth" else ()) + (("Saturn Ring",) if name == "Saturn" else ()))
LEVELS.append(("Sun",))
T = 36.0
TEETH = {"Mercury": (40, 80), "Venus": (58, 62), "Earth": (71, 49), "Jupiter": (83, 37), "Saturn": (91, 29)}
MOON_RATE = 4.0
TURN = "effect:threeD.model:turnZ"


def turn_of(m):
    return keys.value_at(m, TURN, 0.0)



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


def drive(room, crank_keys):
    """The orrery turned by its crank through the gear train (as in the gears example); crank_keys: (t, degrees)."""
    crank = room.member("Crank")
    th0 = turn_of(crank)
    # the file's angles: a stage turn of +γ is Blender's turn of sign·γ (the axes' mirror decides which)
    sign = 1.0 if abs(((turn_of(room.member("Mercury Rod")) - 20.0) + 180) % 360 - 180) < 1.0 else -1.0
    dtheta = f"(prop({crank.id}, '{TURN}') - {th0:.4f})"               # the crank's turn since rest, in stage degrees
    for t, turn in crank_keys:
        keys.key(crank, TURN, t, th0 + turn, ease="smooth")
    # the lay shaft's gears turn with it
    for m in room:
        if m.source.startswith("Orrery/Drive/") and m.id != crank.id:
            keys.expression(m, TURN, f"{turn_of(m):.4f} + {dtheta}")
    sx_c, sy_c, _ = room.member("Sun").at()
    for name, (zs, zl) in TEETH.items():
        rate = -zl / zs                                                 # meshing gears turn the other way
        for m in room:
            if m.source.startswith(f"Orrery/{name} Arm/") and m.name in (f"{name} Gear", f"{name} Tube", f"{name} Rod",
                                                                          f"{name} Post", f"{name} Joint"):
                keys.expression(m, TURN, f"{turn_of(m):.4f} + {rate} * {dtheta}")
        # the planet (and Saturn's ring) carried round the axis on the page: its angle there turns by -Δγ·sign
        movers = [room.member(name)] + ([room.member("Saturn Ring")] if name == "Saturn" else [])
        for m in movers:
            x, y, _ = m.at()
            r, a0 = math.hypot(x - sx_c, y - sy_c), math.degrees(math.atan2(y - sy_c, x - sx_c))
            ang = f"(({a0:.4f} - {sign} * {rate} * {dtheta}) * pi / 180)"
            keys.expression(m, "x", f"{sx_c:.4f} + {r:.4f} * cos{ang} - {x:.4f}")
            keys.expression(m, "y", f"{sy_c:.4f} + {r:.4f} * sin{ang} - {y:.4f}")
    # the Moon: carried with the Earth and turned about it, 4 turns per turn of the Earth's arm
    earth, moon, mrod = room.member("Earth"), room.member("Moon"), room.member("Moon Rod")
    ex, ey, _ = earth.at()
    e_rate = -TEETH["Earth"][1] / TEETH["Earth"][0]
    for m in (moon, mrod):
        keys.expression(m, "x", f"prop({earth.id}, 'x')" + ("" if m is mrod else ""))
        keys.expression(m, "y", f"prop({earth.id}, 'y')")
    keys.expression(mrod, TURN, f"{turn_of(mrod):.4f} + {(1 + MOON_RATE) * e_rate} * {dtheta}")
    mx, my, _ = moon.at()
    r, a0 = math.hypot(mx - ex, my - ey), math.degrees(math.atan2(my - ey, mx - ex))
    ang = f"(({a0:.4f} - {sign} * {(1 + MOON_RATE) * e_rate} * {dtheta}) * pi / 180)"
    keys.expression(moon, "x", f"prop({earth.id}, 'x') + {r:.4f} * cos{ang} - {mx - ex:.4f}")
    keys.expression(moon, "y", f"prop({earth.id}, 'y') + {r:.4f} * sin{ang} - {my - ey:.4f}")


def show(obj, t_in, t_out, fade=0.4, to=100):
    """Fade an object in at t_in and out at t_out."""
    keys.key(obj, "opacity", 0.0, 0, ease="hold")
    keys.key(obj, "opacity", t_in, 0, ease="smooth")
    keys.key(obj, "opacity", t_in + fade, to)
    keys.key(obj, "opacity", t_out, to, ease="smooth")
    keys.key(obj, "opacity", t_out + fade, 0)


def equation(latex, steps, t_in, t_out, size=24):
    s = sx.session()
    eq = s.ex("equation.create", latex=latex, x=40, y=66, size=size, color=CREAM)["id"]
    if steps:
        s.ex("equation.steps", id=eq, steps=[{"latex": l, "t": t} for l, t in steps])
    show(eq, t_in, t_out)


with sx.doc("3d-import-blender-showcase", 960, 540):
    backdrop(960, 540)
    room = sx.import_scene("still-life.glb", animation=False, detail=20000)
    s = sx.session()
    everything = list(room)
    orrery = [m for m in room if "Orrery/" in m.source]
    shell, stand, bottle = room.member("Nautilus"), room.member("Shell Stand"), room.member("Klein Bottle")
    shell.set(detail=20000)
    # the camera's visits
    train = [m for m in room if m.name.endswith(("Gear", "Lay Gear")) or m.name in ("Crank", "Crank Arm", "Crank Knob",
                                                                                     "Lay Shaft", "Column")]
    for t, what, margin in ((0.0, everything, 0.0), (3.5, everything, 0.0), (5.0, orrery, 0.06), (10.6, orrery, 0.06),
                            (12.0, [shell, stand], 0.16), (17.4, [shell, stand], 0.16), (18.8, [bottle], 0.1),
                            (24.6, [bottle], 0.1), (26.2, train, 0.08), (31.0, train, 0.08), (32.6, orrery, 0.06),
                            (34.2, everything, 0.0)):
        space.frame(what, t=t, margin=margin)
    # the orrery turned by its crank: slowly while the camera is on it, at rest meanwhile, and up to speed at the gears
    drive(room, [(0.0, 0.0), (4.0, 0.0), (10.6, 180.0), (26.0, 180.0), (31.4, 900.0), (36.0, 900.0)])
    # the opening: the camera swings 12° round the table onto the shot
    turn = room.camera["params"]["rotateZ"]
    room.key("rotate_z", 0.0, turn - 12, ease="out")
    room.key("rotate_z", 3.5, turn)
    # 1. the orrery: labels that follow the planets, Kepler's law
    for name in ARMS:
        planet = room.member(name)
        x, y, z = planet.at()
        lab = s.ex("text.create", x=x - 6, y=y, text=name, size=4.5)["id"]
        s.ex("paint.setFill", ids=[lab], color=COLORS[name])
        room.add(lab, z=z + 6, face=True)
        keys.expression(lab, "x", f"prop({planet.id}, 'x')")
        keys.expression(lab, "y", f"prop({planet.id}, 'y')")
        keys.expression(lab, "z", f"prop({planet.id}, 'z') + 6")
        show(lab, 5.2, 10.4)
    equation(r"$T^2 \propto a^3$", [(r"$T = T_\mathrm{M}\left(\dfrac{a}{a_\mathrm{M}}\right)^{3/2}$", 7.6),
                                     (r"$\omega = \dfrac{2\pi}{T} \propto a^{-3/2}$", 9.6)], 5.4, 10.6)
    # 2. the nautilus: its spiral, a half turn at a time, the septa, the growth per turn
    M = node_matrix("still-life.glb", "Nautilus")
    for k in range(6):
        th = np.linspace(-6 * math.pi + k * math.pi, -5 * math.pi + k * math.pi, 40)
        seg = space.line([spiral(room, M, t) for t in th], width=2.2, color=ORANGE, scene=room.id)
        show(seg, 12.2 + 0.35 * k, 17.0)
    for k, th in enumerate(np.arange(-3 * math.pi, 0.01, math.pi / 6)):
        x, y, z = spiral(room, M, th)
        d = sx.circle(x, y, 0.5, fill=CREAM, stroke=ORANGE, width=0.3)
        room.add(d, z=z, face=True)
        show(d, 14.4 + 0.12 * k, 17.0, fade=0.2)
    equation(r"$r = a\,e^{b\theta}$", [(r"$\dfrac{r(\theta + 2\pi)}{r(\theta)} = e^{2\pi b}$", 14.8),
                                        (r"$e^{2\pi b} = 3$", 16.2)], 12.4, 17.0, size=28)
    # 3. the Klein bottle: its construction as a wireframe, a normal carried once round
    Mk = node_matrix("still-life.glb", "Klein Bottle")
    to_scene = lambda p: on_stage(room, (Mk @ np.array([p[0], p[2], -p[1], 1.0]))[:3])
    R = rings()
    wires = [space.line([to_scene(surface(r, f)) for f in np.linspace(0, 2 * math.pi, 33)], width=0.6, color=CREAM,
                        scene=room.id) for r in R[::6]]
    wires += [space.line([to_scene(surface(r, f)) for r in R], width=0.6, color=CREAM, scene=room.id)
              for f in np.linspace(0, 2 * math.pi, 9)[:-1]]
    for w in wires:
        show(w, 19.0, 24.4, fade=0.8, to=55)
    path, normals = [], []
    for i in range(1, len(R) - 1):
        n = np.cross(surface(R[i + 1], math.pi / 2) - surface(R[i - 1], math.pi / 2),
                     surface(R[i], math.pi / 2 + 0.02) - surface(R[i], math.pi / 2 - 0.02))
        n /= np.linalg.norm(n)
        if normals and np.dot(n, normals[-1]) < 0:
            n = -n
        path.append(surface(R[i], math.pi / 2))
        normals.append(n)
    trail = space.line([to_scene(p) for p in path], width=1.8, color=ORANGE, dash=[3, 2], scene=room.id)
    show(trail, 19.6, 24.4)
    arrow = space.line([to_scene(path[0]), to_scene(path[0] + 0.045 * normals[0])], width=3.0, color=TEAL, scene=room.id)
    show(arrow, 19.8, 24.4)
    for i in range(0, len(path), 3):
        t = 20.0 + 3.8 * i / (len(path) - 1)
        a, b = to_scene(path[i]), to_scene(path[i] + 0.045 * normals[i])
        for k in range(3):
            keys.key(arrow, f"effect:threeD.line:/points/0/{k}", t, a[k], ease="linear")
            keys.key(arrow, f"effect:threeD.line:/points/1/{k}", t, b[k], ease="linear")
    equation(r"$\mathbf{n}(\text{start})$", [(r"$\mathbf{n}(\text{once round}) = -\,\mathbf{n}(\text{start})$", 23.9)], 19.2, 24.4)
    # 4. the climax: the gear train close up, the crank up to speed, the ratios stepped to Kepler's law
    equation(r"$\omega_k = -\dfrac{z_{\mathrm{lay},k}}{z_{\mathrm{sun},k}}\,\omega_\theta$",
             [(r"$\dfrac{T_\mathrm{Saturn}}{T_\mathrm{Mercury}} = \dfrac{91/29}{40/80} = 6.28$", 28.4),
              (r"$\left(\dfrac{18.5}{5.5}\right)^{3/2} = 6.17$", 30.0)], 26.4, 31.6, size=22)
    s.ex("anim.settings", duration=T, fps=30)
    if os.environ.get("SX_SHOWCASE_TRACED"):
        # the ray-traced segments (the opening, 0–3.5 s, and the gear train, 26.2–31.4 s) are rendered from this
        # document elsewhere and cut into the clip
        room.set(render="raytraced", samples=32, denoise=True,
                 environment={"file": "reading_room_1k.hdr", "rotate": 110, "strength": 35, "keepLights": True})
        s.ex("document.export", path=os.environ["SX_SHOWCASE_TRACED"])
    else:
        s.ex("anim.export", path=os.path.join(sx.OUT, "3d-import-blender-showcase.mp4"), scale=2)
