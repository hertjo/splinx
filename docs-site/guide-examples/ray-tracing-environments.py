import math
from splinx import draw as sx

TOP = 120  # the table top in each panel

def ball(cx, r=20):
    """A half circle, revolved into a sphere resting on the table."""
    return [(cx + r * math.cos(a), TOP - r + r * math.sin(a)) for a in (math.pi * (k / 40 - 0.5) for k in range(41))]

with sx.doc("ray-tracing-environments", 600, 172):
    for k, env in enumerate(["studio", "sunset", "overcast", "night"]):
        x0 = 150 * k
        table = sx.extrude(sx.rect(x0 + 16, TOP, 118, 6, fill="#d8d2ca", stroke=None), depth=150, material="matte",
                           offset_z=10)
        sx.solids(
            table,
            sx.revolve(ball(x0 + 46), offset_z=-30, segments=64, fill="#dfe3e8", material="metal", roughness=4),
            sx.revolve(ball(x0 + 104), offset_z=-30, segments=64, fill="#e2b04a", material="metal", roughness=18),
            turn=(-14, 0, 0), perspective=24, render="raytraced", samples=48, denoise=True,
            environment={"preset": env})
        sx.text(env.capitalize(), x0 + 75, 164, 12, "#16143C", anchor="center")
