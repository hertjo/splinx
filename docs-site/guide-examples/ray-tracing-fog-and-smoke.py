from splinx import draw as sx

W, H, FLOOR = 540, 245, 150
TW, TH, TD, T = 120, 130, 120, 2  # a glass case: width, height, depth, wall thickness

def case(cx, fog):
    """A glass case on a black floor, the fog held inside it."""
    x0, y0 = cx - TW / 2, FLOOR - TH
    glass = dict(fill="#f4f8fb", stroke=None)
    g = dict(material="glass", opacity=4)
    parts = [
        sx.extrude(sx.rect(cx - 100, FLOOR, 200, 6, fill="#000000", stroke=None), depth=900, material="plastic",
                   roughness=12, offset_z=300),
        sx.extrude(sx.rect(x0 - 4, FLOOR - 6, TW + 8, 6, fill="#0d0d0f", stroke=None), depth=TD + 8,
                   material="metal", roughness=35, offset_z=TD / 2 + 4),
        sx.extrude(sx.rect(x0, y0, TW, TH - 6, **glass), depth=T, offset_z=TD / 2, **g),
        sx.extrude(sx.rect(x0, y0, TW, TH - 6, **glass), depth=T, offset_z=-TD / 2 + T, **g),
        sx.extrude(sx.rect(x0, y0, T, TH - 6, **glass), depth=TD, offset_z=TD / 2, **g),
        sx.extrude(sx.rect(x0 + TW - T, y0, T, TH - 6, **glass), depth=TD, offset_z=TD / 2, **g),
        sx.extrude(sx.rect(x0, y0 - T, TW, T, **glass), depth=TD, offset_z=TD / 2, **g),
    ]
    return sx.solids(*parts, turn=(-14, -10, 0), perspective=26, lights="standard", light_angle=128,
                     light_height=42, light_intensity=620, ambient=6, render="raytraced", samples=256,
                     denoise=True, caustics=False, fog=fog)

with sx.doc("ray-tracing-fog-and-smoke", W, H):
    sx.background("#000000")
    sx.rect(-2, -2, W + 4, H + 4, fill="#000000", stroke=None)
    case(130, {"density": 98, "forward": 45, "color": "#f4f4f4", "smoke": "plume", "smokeCover": 75,
               "smokeScale": 11, "smokeDetail": 5, "smokeTime": 3, "inside": True})
    case(400, {"density": 92, "forward": 40, "color": "#f4f4f4", "smoke": "wisps", "smokeCover": 62,
               "smokeScale": 30, "smokeDetail": 5, "smokeTime": 3, "inside": True})
    sx.text("Plume", 112, 232, 13, "#9a9aa6", anchor="center")
    sx.text("Wisps", 382, 232, 13, "#9a9aa6", anchor="center")
