"""A ray-traced turntable: five balls on a table (polished steel, hammered copper, wood, glass, jade) spun once
round, 6 s at 24 fps. Run from the app's Script panel, the finished frames fill its Timeline (play, scrub, loop);
anywhere, it writes OUT/turntable.mp4.

    python examples/three/turntable.py [OUT]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import raytracing_still_life as SL  # noqa: E402
from splinx import draw as sx  # noqa: E402
from splinx.three import turntable  # noqa: E402

TOP = SL.TOP


def build(angle):
    table = sx.extrude(sx.rect(180, TOP, 600, 10, fill="#cdbfae", stroke=None), depth=600, material="matte", offset_z=50)

    def ball(x, z, **kw):
        return sx.revolve(SL.sphere(x, 46), offset_z=z, segments=72, **kw)

    sx.solids(
        table,
        ball(330, -120, fill="#d9dde2", material="metal", roughness=10),
        ball(480, -60, fill="#d98a5a", material="metal", roughness=15,
             detail={"pattern": "hammered", "scale": 10, "bump": 45, "roughness": 30}),
        ball(630, -120, fill="#b07a4a", material="plastic", roughness=40,
             detail={"pattern": "wood", "scale": 7, "bump": 25, "color": 55}),
        ball(400, -260, fill="#f4f8fb", material="glass", opacity=5),
        ball(560, -260, fill="#2f7d4f", material="plastic", roughness=10, subsurface=100, scatter_distance=8),
        turn=(-16, 0, 0), spin=angle, perspective=26, render="raytraced", samples=64, denoise=True,
        environment={"preset": "studio"})


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else sx.OUT
    turntable(build, SL.W, SL.H, seconds=6.0, fps=24, path=os.path.join(out, "turntable.mp4"), workers=4)
