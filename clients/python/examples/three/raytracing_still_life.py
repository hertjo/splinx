"""A ray-traced still life: a glass carafe of water, a tumbler, a gold sphere and a ceramic figure on a stone table,
lit by studio softboxes. It renders the README's ray tracing picture and the frames the explainer
(raytracing_explainer.py) shows.

    python examples/three/raytracing_still_life.py OUT [--model bunny.obj] [--explainer]

``OUT/hero.png``: 512 samples per pixel at 1920 × 1080. ``--explainer`` also renders the build steps
(``stage-flat.png``, ``stage-shaped.png``, ``stage-materials.png``), ``prog-1.png`` … ``prog-256.png`` (1, 4, 16, 64 and
256 samples, not denoised) and ``dn-4.png`` (4 samples, denoised) at 960 × 540; ``--pour`` a 4.5 s pour into the empty
carafe, a frame every 0.1 s (``pour-00.png`` …).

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


def stage(s, model, step):
    """The still life as it is built, for the explainer: ``"flat"`` the flat shapes drawn on the page (the table's
    rectangle, the vessels' wall profiles, the ball's half circle, the model's frame), ``"shaped"`` those turned into
    solids (revolved, extruded, the model placed) in plain white, ``"materials"`` with their materials, all drawn as
    vector faces."""
    sx.use(s)
    sx.rect(0, 0, W, H, fill="#f3f1ee", stroke=None)
    c_glass, c_water = carafe(330)
    t_glass, t_water = tumbler(520)
    ball = sphere(655, 36)
    if step == "flat":
        ink = dict(fill="#dfe6f3", stroke="#3b5bdb", width=1.4)
        sx.rect(-20, TOP, W + 40, 10, **ink)
        for d in (c_glass, c_water, t_glass, t_water):
            sx.session().queue("path.create", d=d, closed=True, appearance={"fill": "#dfe6f3", "stroke": "#3b5bdb", "width": 1.4})
        sx.poly(ball, True, **ink)
        sx.rect(690, TOP - 205, 215, 205, fill=None, stroke="#3b5bdb", width=1.2, dash=[5, 4])
        return None
    white = step == "shaped"
    look = lambda m, c, **kw: dict(material="plastic", fill="#f2f2f2") if white else dict(material=m, fill=c, **kw)  # noqa: E731
    table = sx.extrude(sx.rect(-900, TOP, W + 1800, 10, fill="#fbfaf8" if white else "#cdbfae", stroke=None), depth=1150,
                       bevel="round", bevel_width=3, bevel_height=3, material="matte", offset_z=480)
    parts = [
        table,
        sx.revolve(c_glass, offset_z=-300, segments=96, **look("glass", "#f4f8fb", opacity=12)),
        sx.revolve(c_water, offset_z=-300, segments=96, **look("water", "#9ccbe6", melt=False, opacity=30)),
        sx.revolve(t_glass, offset_z=-160, segments=96, **look("glass", "#f4f8fb", opacity=12)),
        sx.revolve(t_water, offset_z=-160, segments=96, **look("water", "#9ccbe6", melt=False, opacity=30)),
        sx.revolve(ball, offset_z=-130, segments=72, **look("metal", "#e3b14d")),
        figure(model) if model else None,
    ]
    return sx.solids(*[p for p in parts if p is not None], turn=(-13, -4, 0), perspective=22, lights="studio",
                     light_angle=145, light_height=32, ambient=38)


def render(model, out, samples, denoise, scale):
    with Session() as s:
        s.call("engine.execute", {"command": "file.new", "params": {"width": W, "height": H}})
        build(s, model=model, samples=samples, denoise=denoise)
        s.flush()
        t = time.time()
        s.call("engine.execute", {"command": "document.export", "params": {"path": out, "format": "png", "scale": scale}})
        print(f"{os.path.basename(out)}: {samples or 'best'} samples, {time.time() - t:.0f} s", flush=True)


def export(build_fn, out, scale):
    with Session() as s:
        s.call("engine.execute", {"command": "file.new", "params": {"width": W, "height": H}})
        build_fn(s)
        s.flush()
        s.call("engine.execute", {"command": "document.export", "params": {"path": out, "format": "png", "scale": scale}})
        print(os.path.basename(out), flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("out")
    ap.add_argument("--model")
    ap.add_argument("--explainer", action="store_true")
    ap.add_argument("--pour", action="store_true", help="also render the pour: pour-00.png … one frame per 0.1 s")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    if a.explainer:
        for step in ("flat", "shaped", "materials"):
            export(lambda s: stage(s, a.model, step), os.path.join(a.out, f"stage-{step}.png"), 1.0)
        for n in (1, 4, 16, 64, 256):
            render(a.model, os.path.join(a.out, f"prog-{n}.png"), n, False, 1.0)
        render(a.model, os.path.join(a.out, "dn-4.png"), 4, True, 1.0)
    if a.pour:
        for k in range(0, 46):
            export(lambda s: build(s, model=a.model, samples=24, pour=k / 10), os.path.join(a.out, f"pour-{k:02d}.png"), 1.0)
    render(a.model, os.path.join(a.out, "hero.png"), 512, True, 2.0)
