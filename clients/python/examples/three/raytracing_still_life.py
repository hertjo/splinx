"""A ray-traced still life: a glass carafe of water, a tumbler, a gold sphere and a ceramic figure on a stone table,
lit by studio softboxes. It renders the README's ray tracing picture and the frames the explainer
(raytracing_explainer.py) shows.

    python examples/three/raytracing_still_life.py OUT [--model bunny.obj] [--explainer]

``OUT/hero.png``: 512 samples per pixel at 1920 × 1080. ``--explainer`` also renders ``prog-1.png`` … ``prog-256.png``
(1, 4, 16, 64 and 256 samples, not denoised) and ``dn-4.png`` (4 samples, denoised) at 960 × 540.

The glass is modelled as glass is made: the carafe and the tumbler are hollow (each a closed profile of their wall
turned about their axis), with a flared lip and a thick base, and the water inside each is its own solid reaching a
hair into the wall, its surface below the rim (still water: ``melt=False``). Where they overlap the glass wins (nested
dielectrics), so light meets a true glass–water interface.
"""
import argparse
import math
import os
import time

from splinx import Session, draw as sx

W, H = 960, 540
TOP = 400  # the table's top (y points down)


def profile(axis, pts):
    """A closed profile as an SVG path: points (out from the axis, up from the table top)."""
    return "M" + " L".join(f"{axis + x:.2f},{TOP - y:.2f}" for x, y in pts) + " Z"


def carafe(axis):
    glass = [(0, 0), (54, 0), (60, 6), (62, 40), (63, 110), (56, 150), (34, 185), (26, 215), (27, 250), (31, 258),
             (29, 261), (25, 258), (23, 250), (22, 215), (30, 185), (51, 150), (58, 110), (57, 40), (53, 14), (48, 10),
             (0, 10)]
    water = [(0, 9.4), (48.6, 9.4), (53.6, 13.4), (57.6, 40), (58.6, 110), (57.6, 128), (0, 128)]
    return profile(axis, glass), profile(axis, water)


def tumbler(axis):
    glass = [(0, 0), (40, 0), (43, 4), (46.5, 118), (44.5, 120), (42.6, 118), (40, 21), (36.5, 16), (0, 16)]
    water = [(0, 15.4), (37.2, 15.4), (40.6, 19.6), (42.7, 72), (0, 72)]
    return profile(axis, glass), profile(axis, water)


def sphere(cx, r):
    return [(cx + r * math.cos(a), TOP - r + r * math.sin(a)) for a in [math.pi * (k / 48 - 0.5) for k in range(49)]]


def figure(model):
    """The ceramic figure at the right: a 3D model (OBJ/PLY, e.g. the Stanford bunny) or, without one, a vase."""
    if model:
        return sx.model(model, 690, TOP - 205, 215, 205, fill="#f1ece4", offset_z=-330)
    vase = [(0, 0), (34, 0), (52, 30), (60, 80), (48, 130), (30, 165), (34, 185), (0, 185)]
    return sx.revolve(profile(800, vase), fill="#f1ece4", offset_z=-330, segments=96)


def build(s, model=None, samples=None, denoise=True, quality="best", turn=(-13, -4, 0), pour=None):
    """The still life; with ``pour`` (seconds), the carafe starts empty and water pours into it from above, shown
    that many seconds in (a 3D liquid simulation)."""
    sx.use(s)
    sx.rect(0, 0, W, H, fill="#f3f1ee", stroke=None)
    table = sx.extrude(sx.rect(-900, TOP, W + 1800, 10, fill="#cdbfae", stroke=None), depth=1150, bevel="round",
                       bevel_width=3, bevel_height=3, material="matte", offset_z=480)
    # the wall behind: a thin slab standing at the table's back edge, the colour of the page
    wall = sx.extrude(sx.rect(-900, -700, W + 1800, TOP + 710, fill="#efece7", stroke=None), depth=8, material="matte",
                      offset_z=-670)
    c_glass, c_water = carafe(330)
    t_glass, t_water = tumbler(520)
    parts = [
        table,
        wall,
        sx.revolve(c_glass, fill="#f4f8fb", material="glass", opacity=6, offset_z=-300, segments=96),
        *([] if pour is not None else
          [sx.revolve(c_water, fill="#b9dcef", material="water", melt=False, opacity=16, offset_z=-300, segments=96)]),
        sx.revolve(t_glass, fill="#f4f8fb", material="glass", opacity=6, offset_z=-160, segments=96),
        sx.revolve(t_water, fill="#b9dcef", material="water", melt=False, opacity=16, offset_z=-160, segments=96),
        sx.revolve(sphere(655, 36), fill="#e3b14d", material="metal", offset_z=-130, segments=72),
        figure(model),
    ]
    opts = dict(turn=turn, perspective=22, lights="studio", light_angle=145, light_height=32, ambient=38, render="raytraced", quality=quality, denoise=denoise)
    if samples:
        opts["samples"] = samples
    if pour is not None:
        # a stream through the carafe's neck from above its rim
        opts["pour"] = {"at": [330, TOP - 300, -300], "radius": 12, "speed": 220, "stop": 3.4, "spacing": 5.0,
                        "color": "#c4e2f2"}
        opts["time"] = pour
    return sx.solids(*parts, **opts)


def render(model, out, samples, denoise, scale):
    with Session() as s:
        s.call("engine.execute", {"command": "file.new", "params": {"width": W, "height": H}})
        build(s, model=model, samples=samples, denoise=denoise)
        s.flush()
        t = time.time()
        s.call("engine.execute", {"command": "document.export", "params": {"path": out, "format": "png", "scale": scale}})
        print(f"{os.path.basename(out)}: {samples or 'best'} samples, {time.time() - t:.0f} s", flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("out")
    ap.add_argument("--model")
    ap.add_argument("--explainer", action="store_true")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    if a.explainer:
        for n in (1, 4, 16, 64, 256):
            render(a.model, os.path.join(a.out, f"prog-{n}.png"), n, False, 1.0)
        render(a.model, os.path.join(a.out, "dn-4.png"), 4, True, 1.0)
    render(a.model, os.path.join(a.out, "hero.png"), 512, True, 2.0)
