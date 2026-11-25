import io
import json
import struct

import numpy as np
from PIL import Image

from splinx import draw as sx

# How a glTF material becomes a Splinx material kind, on the still life's own 28 materials. (a) Each material at its
# metallic factor (times the mean of its metallic-roughness texture, where it has one) against its transmission, in
# its own colour: transmission ≥ 0.5 is glass or water, else metallic ≥ 0.5 is metal, else plastic. (b) The
# transmitting materials by index of refraction: within 0.03 of 1.333 is water. (c) Eleven of the materials as Splinx
# makes them, spheres ray traced together.
INK, DIM, LINE, CARD, PAPER = "#16143C", "#6C6A8E", "#E5E4EF", "#FFFFFF", "#F7F3EA"
ORANGE, SKY, VIOLET = "#E8590C", "#1EAAF3", "#6B67EE"
TINT = {"plastic": "#EFEEF5", "metal": "#FCEBDD", "glass": "#E2F3FC", "water": "#C9E9FA"}
SHOWN = [("Brass", "brass"), ("Polished steel", "steel"), ("Marble", "marble"), ("Black stone", "black stone"),
         ("Green glass", "Klein glass"), ("Glass", "carafe glass"), ("Water", "water"), ("Velvet", "velvet"),
         ("Brown Binding", "leather"), ("Walnut", "walnut"), ("Nacre", "shell")]


def panel(x, y, w, h, letter):
    sx.rect(x + 2, y + 3, w, h, radius=12, fill=INK, stroke=None, opacity=6)
    sx.rect(x, y, w, h, radius=12, fill=CARD, stroke=LINE, width=0.8)
    sx.text(letter, x + 16, y + 26, 13, INK, weight="bold")


def materials(path):
    """(name, metallic, transmission, ior, sRGB colour, roughness) of every material in a .glb. A metallic-roughness
    texture scales the factors by its mean (blue: metal, green: roughness); a base colour texture gives its mean."""
    data = open(path, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + n])
    binary = data[20 + n + 8:]

    def image(tex):
        img = doc["images"][doc["textures"][tex["index"]]["source"]]
        view = doc["bufferViews"][img["bufferView"]]
        o = view.get("byteOffset", 0)
        return np.asarray(Image.open(io.BytesIO(binary[o:o + view["byteLength"]])).convert("RGB"), float) / 255

    out = []
    for m in doc.get("materials", []):
        pbr = m.get("pbrMetallicRoughness", {})
        ext = m.get("extensions", {})
        metal, rough = pbr.get("metallicFactor", 1.0), pbr.get("roughnessFactor", 1.0)
        if "metallicRoughnessTexture" in pbr:
            t = image(pbr["metallicRoughnessTexture"])
            metal, rough = metal * t[..., 2].mean(), rough * t[..., 1].mean()
        lin = np.array(pbr.get("baseColorFactor", [1, 1, 1, 1])[:3])
        if "baseColorTexture" in pbr:
            srgb = image(pbr["baseColorTexture"]).reshape(-1, 3).mean(0)
            lin = lin * np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)
        srgb = np.where(lin <= 0.0031308, 12.92 * lin, 1.055 * np.clip(lin, 0, 1) ** (1 / 2.4) - 0.055)
        colour = "#" + "".join(f"{round(255 * float(c)):02X}" for c in np.clip(srgb, 0, 1))
        out.append((m.get("name", "?"), float(metal), ext.get("KHR_materials_transmission", {}).get("transmissionFactor", 0.0),
                    ext.get("KHR_materials_ior", {}).get("ior", 1.5), colour, float(rough)))
    return out


def kind(metal, trans, ior):
    if trans >= 0.5:
        return "water" if abs(ior - 1.333) < 0.03 else "glass"
    return "metal" if metal >= 0.5 else "plastic"


def sphere(cx, cy, r, colour, material, rough):
    u, v = np.meshgrid(np.linspace(0, np.pi, 24), np.linspace(0, 2 * np.pi, 48), indexing="ij")
    V = np.c_[(np.sin(u) * np.cos(v)).ravel(), (np.sin(u) * np.sin(v)).ravel(), np.cos(u).ravel()]
    F = [(i * 48 + j, i * 48 + (j + 1) % 48, (i + 1) * 48 + (j + 1) % 48, (i + 1) * 48 + j) for i in range(23) for j in range(48)]
    F = [t for q in F for t in ((q[0], q[1], q[2]), (q[0], q[2], q[3]))]
    return sx.model((V, F), cx - r, cy - r, 2 * r, 2 * r, fill=colour, material=material, roughness=round(100 * rough))


mats = materials("still-life.glb")
by_name = {m[0]: m for m in mats}
with sx.doc("bg-import-materials", 960, 560):
    sx.rect(0, 0, 960, 560, fill=PAPER, stroke=None)
    # (a) metallic against transmission
    panel(20, 20, 440, 330, "a")
    x0, y0, S = 90, 66, 236
    X = lambda m: x0 + S * m
    Y = lambda t: y0 + S * (1 - t)
    sx.rect(X(0), Y(1), S, S / 2, fill=TINT["glass"], stroke=None)
    sx.rect(X(0), Y(0.5), S / 2, S / 2, fill=TINT["plastic"], stroke=None)
    sx.rect(X(0.5), Y(0.5), S / 2, S / 2, fill=TINT["metal"], stroke=None)
    sx.line(X(0), Y(0.5), X(1), Y(0.5), stroke=DIM, width=0.8, dash=[3, 3])
    sx.line(X(0.5), Y(0), X(0.5), Y(0.5), stroke=DIM, width=0.8, dash=[3, 3])
    sx.rect(X(0), Y(1), S, S, fill=None, stroke=INK, width=0.9)
    for v in (0, 0.5, 1):
        sx.text(f"{v:g}", X(v), Y(0) + 24, 11, DIM, anchor="center")
        sx.text(f"{v:g}", X(0) - 16, Y(v), 11, DIM, anchor="right", valign="middle")
    sx.text("metallic", X(0.5), Y(0) + 42, 12, INK, anchor="center")
    sx.text("transmission", X(0) + 18, Y(1) - 18, 12, INK)
    count = {}
    for name, m, t, ior, colour, _ in mats:
        k = "glass, water" if t >= 0.5 else "metal" if m >= 0.5 else "plastic"
        count[k] = count.get(k, 0) + 1
    for name, (u, v) in (("plastic", (0.25, 0.25)), ("metal", (0.75, 0.25)), ("glass, water", (0.5, 0.75))):
        sx.text(f"{name}  ×{count.get(name, 0)}", X(u), Y(v), 12, INK, anchor="center", valign="middle", weight="bold")
    rng = np.random.default_rng(3)
    for name, m, t, ior, colour, _ in mats:
        # points at the same values spread a little so each shows
        jx, jy = rng.uniform(-5, 5, 2) if (m in (0.0, 1.0) and t in (0.0, 1.0)) else (0, 0)
        sx.circle(X(m) + jx, Y(t) + jy, 5, fill=colour, stroke=INK, width=0.7)
    for name, m, t, *_ in mats:
        if 0.1 < m < 0.9 and t < 0.5:
            sx.text(f"pocket watch {m:.2f}", X(m), Y(t) - 14, 11, ORANGE, anchor="center")
    # (b) index of refraction
    panel(480, 20, 460, 330, "b")
    x1, W1 = 520, 380
    I = lambda n: x1 + W1 * (n - 1.0) / 1.0
    yb, hb = 250, 120
    sx.rect(I(1.0), yb - hb, W1, hb, fill=TINT["glass"], stroke=None)
    sx.rect(I(1.333 - 0.03), yb - hb, I(1.363) - I(1.303), hb, fill=TINT["water"], stroke=SKY, width=0.8)
    sx.line(I(1.0), yb, I(2.0), yb, stroke=INK, width=0.9)
    for n in (1.0, 1.25, 1.5, 1.75, 2.0):
        sx.line(I(n), yb, I(n), yb + 4, stroke=INK, width=0.8)
        sx.text(f"{n:g}", I(n), yb + 17, 11, DIM, anchor="center")
    sx.text("index of refraction", I(1.5), yb + 36, 12, INK, anchor="center")
    sx.text("water", I(1.333), yb - hb - 10, 12, SKY, anchor="center", weight="bold")
    sx.text("1.333 ± 0.03", I(1.333), yb - hb - 26, 10, DIM, anchor="center")
    sx.text("glass", I(1.75), yb - hb - 10, 12, INK, anchor="center", weight="bold")
    seen = {}
    for name, m, t, ior, colour, _ in mats:
        if t >= 0.5:
            k = seen.get(round(ior, 3), 0)
            seen[round(ior, 3)] = k + 1
            sx.circle(I(ior), yb - 16 - 20 * k, 6, fill=colour, stroke=INK, width=0.7)
    # (c) the spheres
    panel(20, 370, 920, 170, "c")
    balls = []
    for k, (name, _) in enumerate(SHOWN):
        _, metal, trans, ior, colour, rough = by_name[name]
        balls.append(sphere(80 + 80 * k, 440, 30, colour, kind(metal, trans, ior), rough))
    sx.solids(*balls, turn=(-14, 0, 0), perspective=20, render="raytraced", samples=48, denoise=True)
    for k, (name, label) in enumerate(SHOWN):
        _, metal, trans, ior, colour, rough = by_name[name]
        x = 40 + 40 + 80 * k
        sx.text(label, x, 508, 11, INK, anchor="center")
        sx.text(kind(metal, trans, ior), x, 524, 10, ORANGE if kind(metal, trans, ior) == "metal" else SKY
                if kind(metal, trans, ior) in ("glass", "water") else DIM, anchor="center")
    for name, *_ in mats:
        print(name)
