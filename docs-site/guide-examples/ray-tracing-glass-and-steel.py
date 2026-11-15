import math
from splinx import draw as sx

TOP = 150  # the table top

def ball(cx, r=46):
    """A half circle, revolved into a sphere resting on the table."""
    return [(cx + r * math.cos(a), TOP - r + r * math.sin(a)) for a in (math.pi * (k / 48 - 0.5) for k in range(49))]

with sx.doc("glass-and-steel", 520, 210):
    table = sx.extrude(sx.rect(60, TOP, 400, 10, fill="#cdbfae", stroke=None), depth=400, material="matte", offset_z=40)
    sx.solids(
        table,
        sx.revolve(ball(190), offset_z=-60, segments=72, fill="#d9dde2", material="metal", roughness=10),
        sx.revolve(ball(330), offset_z=-60, segments=72, fill="#f4f8fb", material="glass", opacity=5),
        turn=(-16, 0, 0), perspective=26, render="raytraced", samples=64, denoise=True,
        environment={"preset": "studio"})
