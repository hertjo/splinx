"""A fly-around of a 3D Gaussian Splatting capture: a live splat scene (``sx.splat_scene``) whose orbit camera the
animation moves every frame. First the clean-up comes on: the biggest splats
(the soft blobs a capture leaves in its sky) drop away. Then it swings across the side the photos were taken from (a
capture breaks up into streaks far from them) and back.

Give it a capture (a 3DGS ``.ply`` or a ``.splat``): ``python examples/three/splat_flyaround.py scene.splat`` (writes
figs/*.mp4), or set ``SCENE`` below and run it from the app's Script panel to watch it on the timeline. The camera
numbers suit the Tanks and Temples "Train" capture (the 3D panel shows any scene's: orbit it there, then copy them).
"""
import os
import sys

from splinx import draw as sx

SCENE = sys.argv[1] if len(sys.argv) > 1 else os.environ.get("SPLAT_SCENE", "train.splat")
W, H = 1280, 720
# where the camera looks, and the box of the scene kept (scene units: the capture's own)
TARGET, CROP = [0.0, -1.0, 0.0], {"min": [-8.0, -6.0, -8.0], "max": [8.0, 2.0, 8.0]}

azimuth, elevation, distance, clean, title = sx.Value(112.0), sx.Value(14.0), sx.Value(10.5), sx.Value(0.0), sx.Value(0.0)


def scene():
    sx.background("#f3f1ee")
    sx.splat_scene(SCENE, 0, 0, W, H, camera={"target": TARGET, "fov": 50}, crop=CROP,
                   turn=(elevation(), azimuth()), distance=distance(), drop_largest=clean())
    t = title()
    if t > 0:
        sx.rect(40, H - 112, 470, 72, fill="#0b0d1a", stroke=None, opacity=70 * t)
        sx.text("3D Gaussian Splatting, live", 64, H - 82, 26, "#ffffff", opacity=100 * t)
        sx.text("a million splats, re-rendered on the GPU every frame", 64, H - 54, 15, "#c9cbe0", opacity=100 * t)


sx.add(scene)
sx.play(title.to(1.0), azimuth.to(120.0), duration=2.0, ease="in_out_sine", label="the capture, as it comes")
sx.play(clean.to(3.0), duration=2.0, ease="in_out_sine", label="the soft blobs drop away")
sx.play(azimuth.to(160.0), elevation.to(10.0), distance.to(9.0), duration=5.0, ease="in_out_sine", label="flying round it")
sx.play(azimuth.to(118.0), elevation.to(14.0), distance.to(10.0), title.to(0.0), duration=5.0, ease="in_out_sine",
        label="back across")
sx.wait(0.5)
sx.Anim("splat_flyaround", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
