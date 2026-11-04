"""A fly as a 3D Gaussian Splatting capture: Dany Bittel's cluster fly (Pollenia; 110 perspectives of 16-image focus
stacks; CC BY 4.0, https://danybittel.ch), 624,180 splats in a live splat scene (``sx.splat_scene``) whose orbit
camera the animation turns once round, rising over it and pushing in towards the compound eye.

Download "cluster.fly.zip" from https://github.com/danybittel/splats/releases (tag "splat") and unzip it, then:
``python examples/three/splat_fly.py "cluster fly XL.ply"`` (writes figs/*.webp; the smaller
"cluster fly M.ply" renders faster), or set ``SCENE`` below and run it from the app's Script panel.
"""
import math
import os
import sys

from splinx import draw as sx

SCENE = sys.argv[1] if len(sys.argv) > 1 else os.environ.get("SPLAT_SCENE", "cluster fly XL.ply")
W, H = 1280, 720
turn, rise, near = sx.Value(0.0), sx.Value(0.0), sx.Value(0.0)


def scene():
    sx.background("#ffffff")
    t = turn()
    # a clean capture: nothing cropped (the default robust crop would trim its thin legs' tips)
    sx.splat_scene(SCENE, 0, 0, W, H, camera={"target": [0.037, -0.045, -0.003], "fov": 40}, crop="none",
                   turn=(14 + 14 * rise(), 30 + 360 * t), distance=0.46 * (1 - 0.12 * near()))
    sx.text("Cluster fly · Dany Bittel · CC BY 4.0", W - 24, H - 24, 15, "#8a8a99", anchor="right")


sx.add(scene)
# one turn round it, rising over its back and coming in close as it passes the head, then back to where it began
sx.play(turn.to(1.0), rise.to(1.0, ease=lambda x: math.sin(math.pi * x) ** 2), near.to(1.0, ease=lambda x: math.sin(math.pi * x) ** 2),
        duration=10.0, ease="linear", label="once round the fly")
# (its ease rises and falls back: rise and near are 0 again at the end, so the loop closes)
sx.Anim("splat_fly", W, H, fps=30, loop=True).webp(scale=1.0, quality=82)   # from the app's Script panel: also its timeline
