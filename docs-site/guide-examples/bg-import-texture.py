import io
import json
import struct

import numpy as np
from PIL import Image

from splinx import draw as sx

# How a base colour texture reaches the page. (a) The nautilus's texture with a patch of its mesh's triangles drawn in
# texture space; (b) the same triangles on the page, each filled by the affine map that takes its three texture
# points to its three corners; (c) a simplified mesh instead: each vertex takes the mean colour of a box a third of
# its triangles' size round it (from a summed-area table, in linear light), and the colours blend across the faces.
INK, DIM, FAINT, ORANGE, BLUE = "#16143C", "#6B6F86", "#C9CCDA", "#E8590C", "#3B5BDB"


def texture(path, material):
    with open(path, "rb") as f:
        data = f.read()
    n = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + n])
    binary = data[20 + n + 8:]
    m = next(m for m in doc["materials"] if m["name"] == material)
    img = doc["images"][doc["textures"][m["pbrMetallicRoughness"]["baseColorTexture"]["index"]]["source"]]
    view = doc["bufferViews"][img["bufferView"]]
    o = view.get("byteOffset", 0)
    return np.asarray(Image.open(io.BytesIO(binary[o:o + view["byteLength"]])).convert("RGB")).astype(float) / 255


tex = texture("still-life.glb", "Nacre")
H, W, _ = tex.shape
# a patch of texture space: u in [0.62, 0.78], v in [0.05, 0.45], a 4 × 3 grid of quads, two triangles each
U0, U1, V0, V1 = 0.62, 0.78, 0.05, 0.45
nu, nv = 4, 3
uv = np.array([[U0 + (U1 - U0) * i / nu, V0 + (V1 - V0) * j / nv] for j in range(nv + 1) for i in range(nu + 1)])
tris = []
for j in range(nv):
    for i in range(nu):
        a = j * (nu + 1) + i
        tris += [(a, a + 1, a + nu + 2), (a, a + nu + 2, a + nu + 1)]


def page_point(u, v):
    """Where a texture point lands on the page: the patch bent round a shell-like bulge, seen in perspective."""
    s, t = (u - U0) / (U1 - U0), (v - V0) / (V1 - V0)
    a = (t - 0.5) * 2.0
    x, y, z = 150 * (s - 0.5) * (1 + 0.25 * t), 110 * np.sin(a) * 0.9, 60 * np.cos(a)
    k = 420 / (420 - z)
    return np.array([x * k, y * k + 0.25 * x * k * (t - 0.5)])


page = np.array([page_point(*q) for q in uv])


def sample(u, v):
    x = np.clip((u % 1) * W, 0, W - 1).astype(int)
    y = np.clip((v % 1) * H, 0, H - 1).astype(int)
    return tex[y, x]


def warp(pts, box, scale=2):
    """The page patch drawn by the per-triangle affine maps (inverse: page pixel → texture point)."""
    x0, y0, w, h = box
    gw, gh = int(w * scale), int(h * scale)
    X, Y = np.meshgrid(x0 + (np.arange(gw) + 0.5) / scale, y0 + (np.arange(gh) + 0.5) / scale)
    out = np.ones((gh, gw, 4))
    out[..., 3] = 0
    for t in tris:
        P, Q = pts[list(t)], uv[list(t)]
        M = np.array([[P[1, 0] - P[0, 0], P[2, 0] - P[0, 0]], [P[1, 1] - P[0, 1], P[2, 1] - P[0, 1]]])
        Mi = np.linalg.inv(M)
        dx, dy = X - P[0, 0], Y - P[0, 1]
        b1 = Mi[0, 0] * dx + Mi[0, 1] * dy
        b2 = Mi[1, 0] * dx + Mi[1, 1] * dy
        inside = (b1 >= -1e-3) & (b2 >= -1e-3) & (b1 + b2 <= 1 + 1e-3)
        u = Q[0, 0] + b1 * (Q[1, 0] - Q[0, 0]) + b2 * (Q[2, 0] - Q[0, 0])
        v = Q[0, 1] + b1 * (Q[1, 1] - Q[0, 1]) + b2 * (Q[2, 1] - Q[0, 1])
        c = sample(u, v)
        out[inside, :3] = c[inside]
        out[inside, 3] = 1
    return (out * 255).astype(np.uint8)


def lin(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def enc(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, 12.92 * c, 1.055 * c ** (1 / 2.4) - 0.055)


# summed-area table of the texture in linear light
L = lin(tex)
sat = np.zeros((H + 1, W + 1, 3))
sat[1:, 1:] = L.cumsum(0).cumsum(1)


def box_mean(cx, cy, half):
    x0, x1 = int(max(0, cx - half)), int(min(W, cx + half + 1))
    y0, y1 = int(max(0, cy - half)), int(min(H, cy + half + 1))
    s = sat[y1, x1] - sat[y0, x1] - sat[y1, x0] + sat[y0, x0]
    return enc(s / ((x1 - x0) * (y1 - y0)))


# each vertex's box: a third of its triangles' mean size in pixels (half-width a sixth)
size = np.zeros(len(uv))
count = np.zeros(len(uv))
for t in tris:
    q = uv[list(t)] * [W, H]
    e = max(np.hypot(*(q[(k + 1) % 3] - q[k])) for k in range(3))
    for i in t:
        size[i] += e
        count[i] += 1
half = np.clip(size / count / 6, 0.5, max(W, H) / 4)
vcol = np.array([box_mean(u * W, v * H, h) for (u, v), h in zip(uv, half)])

with sx.doc("bg-import-texture", 900, 330):
    # (a) texture space
    sx.text("a", 16, 22, 14, INK, weight="bold")
    ax, ay, aw = 40, 40, 250
    ah = aw * (V1 - V0 + 0.1) / (U1 - U0 + 0.04) * (H / W)
    crop = (U0 - 0.02, V0 - 0.05, U1 + 0.02, V1 + 0.05)
    cx0, cy0, cx1, cy1 = int(crop[0] * W), int(crop[1] * H), int(crop[2] * W), int(crop[3] * H)
    ah = aw * (cy1 - cy0) / (cx1 - cx0)
    sx.image((tex[cy0:cy1, cx0:cx1] * 255).astype(np.uint8), ax, ay, aw, ah, smooth=True)
    T = lambda q: (ax + aw * (q[0] * W - cx0) / (cx1 - cx0), ay + ah * (q[1] * H - cy0) / (cy1 - cy0))
    for t in tris:
        sx.poly([T(uv[i]) for i in t], closed=True, stroke="#FFFFFF", width=0.7)
    hi = tris[9]
    sx.poly([T(uv[i]) for i in hi], closed=True, stroke=ORANGE, width=2.0)
    for k, i in enumerate(hi):
        sx.circle(*T(uv[i]), 3.5, fill=ORANGE, stroke="#FFFFFF", width=1.2)
    sx.tex(r"$(u, v)$", ax + aw / 2, ay + ah + 20, 12, INK, anchor="center")
    # (b) the page: piecewise affine
    sx.text("b", 330, 22, 14, INK, weight="bold")
    bx, by = 470, 165
    P = page + [bx, by]
    lo, hi_ = P.min(0) - 4, P.max(0) + 4
    img = warp(P, (lo[0], lo[1], hi_[0] - lo[0], hi_[1] - lo[1]))
    sx.image(img, lo[0], lo[1], hi_[0] - lo[0], hi_[1] - lo[1], smooth=True)
    for t in tris:
        sx.poly([tuple(P[i]) for i in t], closed=True, stroke="#FFFFFF", width=0.7)
    sx.poly([tuple(P[i]) for i in hi], closed=True, stroke=ORANGE, width=2.0)
    for i in hi:
        sx.circle(*P[i], 3.5, fill=ORANGE, stroke="#FFFFFF", width=1.2)
    sx.arrow((ax + aw + 14, ay + ah / 2), (lo[0] - 10, by), col=ORANGE, w=1.0, head=5, bend=-0.15)
    sx.tex(r"$(x, y)$", bx, hi_[1] + 20, 12, INK, anchor="center")
    # (c) vertex colours from box means
    sx.text("c", 620, 22, 14, INK, weight="bold")
    cx = 770
    Pc = page + [cx, by]
    for t in tris:
        col = vcol[list(t)].mean(0)
        sx.poly([tuple(Pc[i]) for i in t], closed=True, fill="#" + "".join(f"{round(255 * c):02X}" for c in col),
                stroke="#FFFFFF", width=0.7)
    for i, q in enumerate(Pc):
        sx.circle(*q, 4.5, fill="#" + "".join(f"{round(255 * c):02X}" for c in vcol[i]), stroke=INK, width=0.9)
    # the boxes in texture space that gave the colours
    for (u, v), h in zip(uv, half):
        x, y = T((u, v))
        s = aw * h / (cx1 - cx0)
        sx.rect(x - s, y - s, 2 * s, 2 * s, fill=None, stroke=BLUE, width=0.9)
    sx.tex(r"$(x, y)$", cx, hi_[1] + 20, 12, INK, anchor="center")
    print(f"box half-widths: {half.min():.1f}–{half.max():.1f} px on a {W}×{H} texture")
