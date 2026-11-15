import math
from splinx import draw as sx

TOP = 115  # the table top

def ball(cx, r=22):
    """A half circle, revolved into a sphere resting on the table."""
    return [(cx + r * math.cos(a), TOP - r + r * math.sin(a)) for a in (math.pi * (k / 40 - 0.5) for k in range(41))]

colours = ["#E8862A", "#3B5BDB", "#e2b04a", "#2F9E44", "#E64980"]

with sx.doc("ray-tracing-depth-of-field", 520, 200):
    table = sx.extrude(sx.rect(20, TOP, 480, 8, fill="#d8d2ca", stroke=None), depth=700, material="matte",
                       offset_z=200)
    # five balls in a diagonal row, from near (left) to far (right)
    balls = [sx.revolve(ball(90 + 85 * k), offset_z=110 - 90 * k, segments=64, fill=c, material="plastic")
             for k, c in enumerate(colours)]
    sx.solids(table, *balls, turn=(-12, 0, 0), perspective=30, lights="studio", render="raytraced",
              samples=96, denoise=True, aperture=60, focus=85, blades=6)
