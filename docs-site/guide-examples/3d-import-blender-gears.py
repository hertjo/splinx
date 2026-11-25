import math
import os

import numpy as np

from splinx import draw as sx
from splinx.anim import keys, space

# The orrery driven by its own mechanism in Splinx, with the Blender file's keys left out. One number is keyed: the
# crank's turn θ, eased from rest up to speed and back to rest. Every other part follows by an expression through
# the gear train: the lay shaft and its five gears turn with the crank; each planet's gear, meshing with its lay gear,
# turns the other way at z_lay / z_sun of the crank's rate, and its tube, arm, post and planet with it; the Moon's arm
# turns four times about the Earth for each turn of the Earth's. The tooth counts (z_sun + z_lay = 120 for every pair)
# give rates within 2 % of Kepler's third law, ω ∝ a^(-3/2).
TEETH = {"Mercury": (40, 80), "Venus": (58, 62), "Earth": (71, 49), "Jupiter": (83, 37), "Saturn": (91, 29)}
MOON_RATE = 4.0
TURN = "effect:threeD.model:turnZ"
CREAM, INK = "#F3EEE6", "#1E1A17"


def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)


def turn_of(m):
    return keys.value_at(m, TURN, 0.0)


with sx.doc("3d-import-blender-gears", 960, 540):
    backdrop(960, 540)
    room = sx.import_scene("still-life.glb", animation=False)
    s = sx.session()
    orrery = [m for m in room if "Orrery/" in m.source]
    space.frame(orrery, margin=0.04)
    room.set(view_x=560, view_y=300)
    crank = room.member("Crank")
    th0 = turn_of(crank)
    # the file's angles: a stage turn of +γ is Blender's turn of sign·γ (the axes' mirror decides which)
    sign = 1.0 if abs(((turn_of(room.member("Mercury Rod")) - 20.0) + 180) % 360 - 180) < 1.0 else -1.0
    dtheta = f"(prop({crank.id}, '{TURN}') - {th0:.4f})"               # the crank's turn since rest, in stage degrees
    # the crank: eased up to speed and back to rest, one and a half turns
    keys.key(crank, TURN, 0.4, th0, ease="smooth")
    keys.key(crank, TURN, 7.4, th0 + 540.0)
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
    # from the tooth counts to the periods
    eq = s.ex("equation.create", latex=r"$\omega_k = -\dfrac{z_{\mathrm{lay},k}}{z_{\mathrm{sun},k}}\,\omega_\theta$",
              x=40, y=70, size=20, color=CREAM)["id"]
    s.ex("equation.steps", id=eq, steps=[
        {"latex": r"$\dfrac{T_\mathrm{Saturn}}{T_\mathrm{Mercury}} = \dfrac{91/29}{40/80} = 6.28$", "t": 3.0},
        {"latex": r"$\left(\dfrac{18.5}{5.5}\right)^{3/2} = 6.17$", "t": 5.2},
    ])
    s.ex("anim.settings", duration=8.0, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "3d-import-blender-gears.mp4"), scale=2, motionBlur=1.0, blurSamples=8)
