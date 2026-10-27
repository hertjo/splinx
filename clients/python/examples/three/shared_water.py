"""One water per scene: two blocks of water melting into a glass basin while a stream pours between them, simulated
together in 3D (they meet, merge and settle as one pool) and ray traced.

    python examples/three/shared_water.py OUT 0 0.5 1.0 1.6 2.4 4.0

renders OUT/shared-<t>.png for each time t (seconds).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import raytracing_still_life as SL  # noqa: E402
from splinx import draw as sx  # noqa: E402

TOP = SL.TOP


def scene(s, t, samples=48, z=-300):
    sx.use(s)
    sx.rect(0, 0, SL.W, SL.H, fill="#f3f1ee", stroke=None)
    table = sx.extrude(sx.rect(-900, TOP, SL.W + 1800, 10, fill="#cdbfae", stroke=None), depth=1150, bevel="round",
                       bevel_width=3, bevel_height=3, material="matte", offset_z=480)
    wall = sx.extrude(sx.rect(-900, -700, SL.W + 1800, TOP + 710, fill="#efece7", stroke=None), depth=8,
                      material="matte", offset_z=-670)
    basin = [(0, 0), (150, 0), (156, 6), (160, 110), (156, 112), (152, 110), (146, 14), (140, 10), (0, 10)]
    glass = sx.revolve(SL.profile(480, basin), fill="#f4f8fb", material="glass", opacity=6, offset_z=z, segments=96)

    # a block of water: a solid that melts (it stands as water at time 0, then flows)
    def block(x):
        return sx.extrude(sx.rect(x, TOP - 195, 70, 70, fill="#b9dcef", stroke=None), depth=70, material="water",
                          melt=True, opacity=16, offset_z=z + 35)

    return sx.solids(table, wall, glass, block(360), block(530), turn=(-13, -4, 0), perspective=22, lights="studio",
                     light_angle=145, light_height=32, ambient=38, render="raytraced", samples=samples, denoise=True,
                     time=t, pour={"at": [480, TOP - 300, z], "radius": 9, "speed": 200, "stop": 1.6, "spacing": 5.0,
                                   "color": "#c4e2f2"})


if __name__ == "__main__":
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for t in map(float, sys.argv[2:] or ["0", "1.0", "4.0"]):
        SL.export(lambda s: scene(s, t), os.path.join(out, f"shared-{t:.1f}.png"), 1.0)
