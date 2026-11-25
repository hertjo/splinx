import os

import numpy as np

from splinx import draw as sx
from splinx.anim import keys, space

# An exploded view of the orrery: its parts keyed up out of the stand level by level (the crank and lay shaft, the
# five gear pairs, the arms on their tubes), Saturn's gear pair labelled with leader lines that follow the parts up,
# its ratio stepped out beside it, and everything put back together.
# Each part is a member of the imported scene; the keys are ordinary Timeline keys.
CREAM, ORANGE, INK = "#F3EEE6", "#FF8A3D", "#1E1A17"
LEVELS = [("Orrery Base", "Base Ring", "Ring Leg 1", "Ring Leg 2", "Ring Leg 3", "Lay Bearing"),
          ("Zodiac Ring", "Ring Ticks"), ("Column",), ("Crank", "Crank Arm", "Crank Knob", "Lay Shaft")]
for name in ("Saturn", "Jupiter", "Earth", "Venus", "Mercury"):            # the gear pairs, lowest first
    LEVELS.append((f"{name} Gear", f"{name} Lay Gear"))
for name in ("Mercury", "Venus", "Earth", "Jupiter", "Saturn"):
    LEVELS.append(tuple(f"{name} {part}" for part in ("Tube", "Rod", "Joint", "Post")) + (name,) +
                  (("Moon Rod", "Moon") if name == "Earth" else ()) + (("Saturn Ring",) if name == "Saturn" else ()))
LEVELS.append(("Sun",))
STEP = 3.6                                   # pt between levels (1.8 cm at the import's 200 pt per metre)
UP, HOLD, DOWN = (0.8, 2.6), (2.6, 6.2), (6.2, 8.0)


def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)

with sx.doc("3d-import-blender-explode", 960, 540):
    backdrop(960, 540)
    room = sx.import_scene("still-life.glb", animation=False)
    s = sx.session()
    parts = [room.member(n) for level in LEVELS for n in level]
    space.frame(parts, t=0.0, margin=0.05)
    space.frame(parts, t=UP[1], margin=0.34)
    space.frame(parts, t=DOWN[1], margin=0.05)
    for k, level in enumerate(LEVELS):
        for name in level:
            m = room.member(name)
            z = m.at()[2]
            m.key("z", UP[0], z)
            m.key("z", UP[1], z + STEP * k)
            m.key("z", HOLD[1], z + STEP * k)
            m.key("z", DOWN[1], z)
    # the two gears labelled: a label to the side of each, its leader line from the gear, both riding up with it
    for name, teeth, dx in (("Saturn Gear", 91, -34), ("Saturn Lay Gear", 29, 30)):
        gear = room.member(name)
        x, y, z = gear.at()
        lab = s.ex("text.create", x=x + dx - (34 if dx < 0 else 0), y=y, text=f"{teeth} teeth", size=4.5)["id"]
        s.ex("paint.setFill", ids=[lab], color=CREAM)
        room.add(lab, z=z, face=True)
        lead = space.line([gear, (x + dx, y, z)], width=0.9, color=CREAM, follow=True)
        keys.expression(lab, "z", f"prop({gear.id}, 'z')")
        keys.expression(lead, "effect:threeD.line:/points/1/2", f"prop({gear.id}, 'z')")
        for t, o in ((UP[1] - 0.3, 0), (UP[1] + 0.2, 100), (HOLD[1], 100), (HOLD[1] + 0.4, 0)):
            keys.key(lab, "opacity", t, o, ease="linear")
            keys.key(lead, "opacity", t, o, ease="linear")
    eq = s.ex("equation.create", latex=r"$\dfrac{\omega_\mathrm{arm}}{\omega_\mathrm{crank}} = -\dfrac{z_\mathrm{lay}}{z_\mathrm{sun}}$",
              x=40, y=48, size=18, color=CREAM)["id"]
    s.ex("equation.steps", id=eq, steps=[{"latex": r"$\dfrac{\omega_\mathrm{Saturn}}{\omega_\mathrm{crank}} = -\dfrac{29}{91} = -0.319$", "t": 4.4}])
    keys.key(eq, "opacity", UP[1] - 0.2, 0, ease="linear")
    keys.key(eq, "opacity", UP[1] + 0.4, 100)
    s.ex("anim.settings", duration=8.5, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "3d-import-blender-explode.mp4"), scale=2)
