"""Smoke and fog in glass cases: two cases on a glossy black floor in a dark studio under one hard key light. Left, a
plume of smoke rises from a vent in the case's floor, billowing and tearing as it climbs; right, fog rolls through
its case. Both are ray traced fog held inside the case (`fog={..., "smoke": ..., "inside": True}`), drifting as
`smokeTime` runs.

``python examples/three/smoke_and_fog.py still out.png 2`` renders one frame (2560 × 1440 px);
``python examples/three/smoke_and_fog.py video 1.5 6 24`` renders a 6 s video at 1920 × 1080 (in the app's Script
panel its frames fill the Timeline). Both render on the GPU where there is one (``SPLINX_GPU_EXPORT=1``; set it to
0 for the CPU's pixels).
"""
import os
import sys

# headless engines render ray-traced exports on the GPU (much faster); the CPU's when unset to 0
os.environ.setdefault("SPLINX_GPU_EXPORT", "1")

from splinx import draw as sx  # noqa: E402
from splinx.three import render_video  # noqa: E402

W, H = 1280, 720
HALF = W // 2
FLOOR = 440
TW, TH, TD, T = 250, 270, 250, 3          # the tank: width, height, depth, wall thickness

SMOKE = {"density": 98, "forward": 45, "color": "#f4f4f4", "smoke": "plume", "smokeCover": 75, "smokeScale": 11,
         "smokeDetail": 5, "inside": True}
FOG = {"density": 92, "forward": 40, "color": "#f4f4f4", "smoke": "wisps", "smokeCover": 62, "smokeScale": 30,
       "smokeDetail": 5, "inside": True}


def tank(cx, fog, quality):
    # (an extrusion runs back from offset_z by its depth: offset_z = TD / 2 puts one centred on z = 0)
    x0, y0 = cx - TW / 2, FLOOR - TH
    glass = dict(fill="#f4f8fb", stroke=None)
    g = dict(material="glass", opacity=4)
    wall = TH - 10
    parts = [
        # the floor: this half of the page, deep enough to run out of the frame
        # (glossy black: it vanishes into the dark, and the cases' glow reflects in it)
        sx.extrude(sx.rect(cx - HALF / 2, FLOOR, HALF, 8, fill="#000000", stroke=None), depth=2200, material="plastic",
                   roughness=12, offset_z=700),
        # the case's black base, and the vent the smoke rises from
        sx.extrude(sx.rect(x0 - 6, FLOOR - 10, TW + 12, 10, fill="#0d0d0f", stroke=None), depth=TD + 12, material="metal", roughness=35,
                   offset_z=TD / 2 + 6),
        sx.extrude(sx.rect(cx - 22, FLOOR - 16, 44, 6, fill="#040405", stroke=None), depth=44, material="matte", offset_z=22),
        # glass walls: front and back, left and right, and the lid
        sx.extrude(sx.rect(x0, y0, TW, wall, **glass), depth=T, offset_z=TD / 2, **g),
        sx.extrude(sx.rect(x0, y0, TW, wall, **glass), depth=T, offset_z=-TD / 2 + T, **g),
        sx.extrude(sx.rect(x0, y0, T, wall, **glass), depth=TD, offset_z=TD / 2, **g),
        sx.extrude(sx.rect(x0 + TW - T, y0, T, wall, **glass), depth=TD, offset_z=TD / 2, **g),
        sx.extrude(sx.rect(x0, y0 - T, TW, T, **glass), depth=TD, offset_z=TD / 2, **g),
    ]
    return sx.solids(*parts, turn=(-14, -10, 0), perspective=26, lights="standard", light_angle=128, light_height=42,
                     light_intensity=480, ambient=0, render="raytraced", quality=quality, caustics=False, fog=fog)


def frame(t, quality="best", seconds=8.0):
    sx.background("#000000")
    sx.rect(0, 0, W, H, fill="#000000", stroke=None)
    drift = 2.0 + 1.5 * seconds * t
    tank(HALF / 2, dict(SMOKE, smokeTime=round(drift, 4)), quality)
    tank(HALF + HALF / 2, dict(FOG, smokeTime=round(drift * 0.6, 4)), quality)
    # the labels over the cases (the camera's turn moves them left of their halves' middles)
    sx.text("SMOKE", HALF / 2 - 75, FLOOR - TH + 12, 15, "#7c7c88", anchor="center")
    sx.text("FOG", HALF + HALF / 2 - 75, FLOOR - TH + 12, 15, "#7c7c88", anchor="center")


if __name__ == "__main__":
    if sys.argv[1] == "still":
        # one frame, to check the look: python smoke_and_fog.py still out.png [scale]
        s = sx.session()
        s.call("engine.execute", {"command": "file.new", "params": {"width": W, "height": H}})
        frame(float(os.environ.get("T", "0.3")))
        s.flush()
        s.call("engine.execute", {"command": "document.export", "params": {"path": sys.argv[2], "format": "png",
                                                                            "scale": float(sys.argv[3]) if len(sys.argv) > 3 else 1}})
    else:
        # the video: python smoke_and_fog.py video [scale] [seconds] [fps]
        scale, seconds, fps = float(sys.argv[2]), float(sys.argv[3]), int(sys.argv[4])
        render_video(lambda t: frame(t, seconds=seconds), W, H, seconds, fps, scale=scale, workers=int(os.environ.get("WORKERS", "2")),
                     name="smoke-and-fog", loop=False, bg="#000000",
                     path=os.environ.get("OUT_MP4"), keep=os.environ.get("KEEP"))
