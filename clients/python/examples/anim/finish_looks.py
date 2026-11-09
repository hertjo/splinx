"""The finish pass: one scene (the Lorenz attractor's glowing trails) through seven looks in turn, blending from one
to the next: as drawn, glow (bloom), dream, film, teal and orange, noir, and a lens with fringing. The finish is
applied by the app to the frame's pixels, so the canvas and the exported video look the same.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/finish_looks.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
LOOKS = ["neutral", "glow", "dream", "film", "teal_orange", "noir", "lens"]
NAMES = ["as drawn", "glow", "dream", "film", "teal & orange", "noir", "lens"]
DEFAULTS = dict(exposure=0, contrast=0, saturation=0, temperature=0, tint=0, bloom=0, bloom_threshold=0.75,
                bloom_radius=18, aberration=0, vignette=0, vignette_softness=0.5, grain=0, grain_size=1)
starts = np.array([[0.1, 0.0, 20.0], [0.101, 0.0, 20.0], [0.1, 0.001, 20.0]])
path = sm.trajectories("lorenz", starts, dt=0.005, steps=7200)
box = ((-24, 24), (-30, 30), (0, 54))
u = sx.Value(0.0)      # the attractor's progress
look = sx.Value(0.0)   # 0 … 6: which look, fractions blending to the next


def settings(k):
    return {**DEFAULTS, **{k_: v for k_, v in sx.FINISH_PRESETS[LOOKS[k]].items() if k_ != "tone"}}


def finish_pass():
    """This frame's finish: the two neighbouring looks blended."""
    x = look()
    i = min(int(x), len(LOOKS) - 2)
    a = x - i
    s0, s1 = settings(i), settings(i + 1)
    mix = {k: (1 - a) * s0[k] + a * s1[k] for k in DEFAULTS}
    tone = sx.FINISH_PRESETS[LOOKS[i + 1] if a > 0.5 else LOOKS[i]].get("tone", "none")
    sx.finish("neutral", tone=tone, **mix)


def scene():
    S = sx.Scene3D(W - 290, H, camera=sx.orbit(0.3 * u(), az0=-95, el=10, zoom=1.55), box=box, aspect=(1, 1, 1.15),
                   ox=290, res=0.25)
    sm.attractor_trails(S, path, upto=int(u() * (len(path) - 1)), length=900, w=1.8,
                        colors=[t.sky, t.lilac, t.violet])


def caption():
    x = look()
    k = int(round(x))
    sx.text("finish", 40, 70, 15, t.soft)
    sx.text(NAMES[k], 40, 104, 30, t.ink)
    sx.text(f"sx.finish(\"{LOOKS[k]}\")", 40, 138, 14, t.sky)
    for j, name in enumerate(NAMES):
        on = abs(x - j) < 0.5
        sx.text(name, 40, 200 + 26 * j, 14, t.ink if on else t.ghost)


sx.background(t.bg)
sx.add(caption, scene, finish_pass)
sx.play(u.to(0.2), duration=2.5, ease="linear", label="as drawn")
for k in range(1, len(LOOKS)):
    sx.play(look.to(float(k)), u.to(0.2 + 0.8 * k / (len(LOOKS) - 1) - 0.06), duration=1.0, ease="smooth",
            label=NAMES[k])
    sx.play(u.to(0.2 + 0.8 * k / (len(LOOKS) - 1)), duration=1.6, ease="linear")
sx.Anim("finish_looks", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
