"""Examples for the splats.* commands. They read a small Gaussian splat scene generated here (a coloured spiral)."""

import math
from pathlib import Path

PLY = "/tmp/sx-docs/splats/spiral.ply"


def _write_spiral(path: str, n: int = 400) -> None:
    """An ASCII 3DGS .ply: n round splats on a spiral, hue running along it."""
    props = ["x", "y", "z", "f_dc_0", "f_dc_1", "f_dc_2", "opacity",
             "scale_0", "scale_1", "scale_2", "rot_0", "rot_1", "rot_2", "rot_3"]
    head = ["ply", "format ascii 1.0", f"element vertex {n}", *[f"property float {p}" for p in props], "end_header"]
    rows = []
    for i in range(n):
        t = i / n
        a = t * 6 * math.pi
        r = 0.3 + 0.7 * t
        x, y, z = r * math.cos(a), (t - 0.5) * 0.6, r * math.sin(a)
        rgb = [0.5 + 0.5 * math.cos(2 * math.pi * (t + k / 3)) for k in range(3)]
        dc = [(c - 0.5) / 0.28209479 for c in rgb]
        s = math.log(0.04 + 0.03 * t)
        rows.append(" ".join(f"{v:.5f}" for v in (x, y, z, *dc, 3.0, s, s, s, 1, 0, 0, 0)))
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text("\n".join(head + rows) + "\n")


_write_spiral(PLY)

FIXTURES = {"splats-file": [(None, "file.new", {"width": 320, "height": 200})]}
FIXTURE_NOTES = {"splats-file": "a new 320 × 200 pt document; spiral.ply holds a small splat scene (400 splats)"}

EXAMPLES = {
    "splats.import": {"title": "A splat scene as soft render and vector ellipses", "fixture": "splats-file", "calls": [
        ("splats.import", {"path": PLY, "camera": {"elevation": 35, "azimuth": 20}, "maxVector": 400,
                           "resolution": 96, "crop": "none"})]},
    "splats.info": {"title": "What a splat file holds", "fixture": "none", "picture": False, "calls": [
        ("splats.info", {"path": PLY})]},
}
