import os

import numpy as np

from splinx import draw as sx
from splinx.anim import keys, space

# The orrery's motion, read from the Blender file's keys, measured live. Each planet carries a native label that
# follows it through space (expressions on the label's x, y and z read the planet's). On the right, each planet's
# turn against time: a dot per planet rides its curve, its height an expression reading the planet's turnZ, over the
# whole curve sampled from the same keys. Then Kepler's third law steps to the angular rates, and the periods build
# up as a chart against arm length with T = 12 s · (a / 5.5 cm)^{3/2} through them.
CREAM, DIM, INK = "#F3EEE6", "#9A948C", "#1E1A17"
COLORS = {"Mercury": "#B8B0A6", "Venus": "#E8C98A", "Earth": "#6FA8E8", "Jupiter": "#E0A070", "Saturn": "#F0D890"}
ARMS = {"Mercury": 5.5, "Venus": 8.3, "Earth": 11.2, "Jupiter": 14.8, "Saturn": 18.5}   # cm
T_END = 9.0



def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)

def text(s, x, y, size, color):
    i = sx.session().ex("text.create", x=x, y=y, text=s, size=size)["id"]
    sx.session().ex("paint.setFill", ids=[i], color=color)
    return i


with sx.doc("3d-import-blender-orrery", 960, 540):
    backdrop(960, 540)
    room = sx.import_scene("still-life.glb")
    keys.clear(room.id)                     # the Blender camera's move: this clip moves the camera itself
    s = sx.session()
    orrery = [m for m in room if any(w in m.source for w in ("Orrery/",))]
    space.frame(orrery, margin=0.06)
    room.set(view_x=320, view_y=315)
    # labels that follow their planets: x, y and z expressions read the planet's own
    for k, name in enumerate(ARMS):
        planet = room.member(name)
        x, y, z = planet.at()
        lab = text(name, x - 6, y, 4.5, COLORS[name])
        room.add(lab, z=z + 6, face=True)
        keys.expression(lab, "x", f"prop({planet.id}, 'x')")
        keys.expression(lab, "y", f"prop({planet.id}, 'y')")
        keys.expression(lab, "z", f"prop({planet.id}, 'z') + {z + 6 - z:.3f} + {z:.3f}")
    # turn against time, on the page
    px, py, pw, ph = 640, 60, 290, 190
    sx.rect(px - 10, py - 30, pw + 20, ph + 60, radius=10, fill="#2A2420", stroke=None)
    sx.text("turn (°)", px, py - 12, 10, DIM)
    ts = np.linspace(0, T_END, 91)
    turns = {n: [keys.value_at(room.member(n), "effect:threeD.model:turnZ", float(t)) for t in ts] for n in ARMS}
    lo = min(min(v) - v[0] for v in turns.values())
    hi = max(max(v) - v[0] for v in turns.values())
    X = lambda t: px + pw * t / T_END
    Y = lambda d: py + ph - ph * (d - lo) / (hi - lo)
    sx.line(px, py + ph, px + pw, py + ph, stroke=DIM, width=0.7)
    for t in range(0, int(T_END) + 1, 3):
        sx.text(f"{t} s", X(t), py + ph + 14, 9, DIM, anchor="center")
    for name, v in turns.items():
        sx.poly([(X(t), Y(a - v[0])) for t, a in zip(ts, v)], stroke=COLORS[name], width=1.0, opacity=45)
        dot = sx.circle(X(0), Y(0), 3.2, fill=COLORS[name], stroke=INK, width=0.6)
        keys.expression(dot, "x", f"{pw / T_END:.5f} * min(t, {T_END})")
        keys.expression(dot, "y", f"-{ph / (hi - lo):.5f} * (prop({room.member(name).id}, 'effect:threeD.model:turnZ') - {v[0]:.4f})")
    # Kepler's third law, stepped to the rates
    eq = s.ex("equation.create", latex=r"$T^2 \propto a^3$", x=36, y=48, size=20, color=CREAM)["id"]
    s.ex("equation.steps", id=eq, steps=[
        {"latex": r"$T = T_\mathrm{M}\left(\dfrac{a}{a_\mathrm{M}}\right)^{3/2}$", "t": 2.5},
        {"latex": r"$\omega = \dfrac{2\pi}{T} \propto a^{-3/2}$", "t": 4.5},
    ])
    # the periods against arm length, building up, with the law through them
    cx, cy, cw, ch = 640, 330, 290, 150
    sx.rect(cx - 10, cy - 30, cw + 20, ch + 66, radius=10, fill="#2A2420", stroke=None)
    sx.text("period (s)", cx, cy - 12, 10, DIM)
    A = lambda a: cx + cw * (a - 4) / 16
    P = lambda T: cy + ch - ch * T / 80
    sx.line(cx, cy + ch, cx + cw, cy + ch, stroke=DIM, width=0.7)
    for a in (5, 10, 15, 20):
        sx.text(f"{a} cm", A(a), cy + ch + 14, 9, DIM, anchor="center")
    law = sx.poly([(A(a), P(12 * (a / 5.5) ** 1.5)) for a in np.linspace(4.5, 19.5, 60)], stroke=CREAM, width=1.2,
                  dash=[3, 2])
    keys.key(law, "opacity", 7.2, 0, ease="linear")
    keys.key(law, "opacity", 7.8, 100)
    for k, (name, a) in enumerate(ARMS.items()):
        T = 12 * (a / 5.5) ** 1.5
        bar = sx.rect(A(a) - 5, P(T), 10, P(0) - P(T), fill=COLORS[name], stroke=None)
        keys.key(bar, "opacity", 5.6 + 0.3 * k, 0, ease="linear")
        keys.key(bar, "opacity", 5.9 + 0.3 * k, 100)
        num = sx.text(f"{T:.0f}", A(a), P(T) - 6, 9, COLORS[name], anchor="center")
        keys.key(num, "opacity", 5.6 + 0.3 * k, 0, ease="linear")
        keys.key(num, "opacity", 5.9 + 0.3 * k, 100)
    s.ex("anim.settings", duration=T_END, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "3d-import-blender-orrery.mp4"), scale=2)
