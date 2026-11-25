# A scientist's still life, built headless and exported as glTF 2.0: the Import from Blender guide's scene.
#
#   blender -b --python blender_still_life.py -- OUT_DIR [ASSETS_DIR]
#
# Writes OUT_DIR/still-life.blend (for the Cycles renders), OUT_DIR/still-life.glb and the generated textures under
# OUT_DIR/tex/. Modelled here: the orrery, the nautilus shell and its stand, the Klein bottle, the carafe, the books,
# the spheres, the table; the velvet is a cloth simulation and the loose objects are lowered onto it until they touch. From Poly
# Haven (CC0), downloaded into ASSETS_DIR (default OUT_DIR/assets) on first use: the pomegranate, lemon, magnifying
# glass and pocket watch, the wood, velvet, marble and leather textures, and the Reading Room HDRI.
import json
import math
import os
import sys
import urllib.request

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

ARGS = sys.argv[sys.argv.index("--") + 1:]
OUT = os.path.abspath(ARGS[0])
ASSETS = os.path.abspath(ARGS[1]) if len(ARGS) > 1 else os.path.join(OUT, "assets")
TEX = os.path.join(OUT, "tex")
os.makedirs(TEX, exist_ok=True)
FPS, FRAMES = 30, 300
POLY_HAVEN = [("hdri", "reading_room", "2k"), ("texture", "wood_table_001", "2k"), ("texture", "velour_velvet", "2k"),
              ("texture", "marble_01", "2k"), ("texture", "brown_leather", "1k"), ("model", "food_pomegranate_01", "1k"),
              ("model", "lemon", "1k"), ("model", "magnifying_glass_01", "1k"), ("model", "pocket_watch", "1k")]


def fetch(kind, aid, res):
    """A Poly Haven asset into ASSETS/<id>/ (models as glTF with their textures; textures as diffuse, ARM, normal)."""
    folder = os.path.join(ASSETS, aid)
    if os.path.isdir(folder):
        return

    def get(url, path=None):
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "asset-fetch/1.0"}), timeout=120) as r:
            data = r.read()
        if path:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as f:
                f.write(data)
        return data

    files = json.loads(get(f"https://api.polyhaven.com/files/{aid}"))
    if kind == "model":
        g = files["gltf"][res]["gltf"]
        get(g["url"], os.path.join(folder, os.path.basename(g["url"])))
        for rel, f in g.get("include", {}).items():
            get(f["url"], os.path.join(folder, rel))
    elif kind == "texture":
        for m in ("Diffuse", "Rough", "nor_gl", "arm", "AO"):
            if m in files and res in files[m] and "jpg" in files[m][res]:
                u = files[m][res]["jpg"]["url"]
                get(u, os.path.join(folder, os.path.basename(u)))
    else:
        u = files["hdri"][res]["hdr"]["url"]
        get(u, os.path.join(folder, os.path.basename(u)))


for item in POLY_HAVEN:
    fetch(*item)

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.fps = FPS
scene.frame_start, scene.frame_end = 1, FRAMES


# ---------------------------------------------------------------- textures (numpy, saved as PNG)

def noise(h, w, cells, octaves=4, seed=0, wrap_x=True):
    """Fractal value noise in [0, 1], tileable along x."""
    rng = np.random.default_rng(seed)
    out = np.zeros((h, w))
    amp, tot = 1.0, 0.0
    for o in range(octaves):
        cy, cx = max(2, cells[0] * 2 ** o), max(2, cells[1] * 2 ** o)
        g = rng.random((cy + 1, cx + 1))
        if wrap_x:
            g[:, -1] = g[:, 0]
        ys = np.linspace(0, cy, h, endpoint=False)
        xs = np.linspace(0, cx, w, endpoint=False)
        y0, x0 = ys.astype(int), xs.astype(int)
        fy, fx = ys - y0, xs - x0
        fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
        a = g[y0][:, x0] * (1 - fx) + g[y0][:, x0 + 1] * fx
        b = g[y0 + 1][:, x0] * (1 - fx) + g[y0 + 1][:, x0 + 1] * fx
        out += amp * (a * (1 - fy[:, None]) + b * fy[:, None])
        tot += amp
        amp *= 0.5
    return out / tot


def save_png(name, rgb):
    """rgb: (h, w, 3) floats in [0, 1], sRGB-encoded, row 0 at the top. Returns the path."""
    h, w, _ = rgb.shape
    img = bpy.data.images.new(name, w, h, alpha=False)
    px = np.ones((h, w, 4), dtype=np.float32)
    px[..., :3] = np.clip(rgb[::-1], 0, 1)
    img.pixels.foreach_set(px.ravel())
    path = os.path.join(TEX, name + ".png")
    img.filepath_raw = path
    img.file_format = "PNG"
    img.save()
    bpy.data.images.remove(img)
    return path


def mix(c0, c1, t):
    t = np.clip(t, 0, 1)[..., None]
    return np.array(c0) * (1 - t) + np.array(c1) * t


def tex_nautilus():
    h, w = 512, 2048
    u = np.linspace(0, 1, w)[None, :]          # along the spiral, 0 = oldest, 1 = aperture
    v = np.linspace(0, 1, h)[:, None]          # round the tube, 0 = outer edge
    phi = 2 * np.pi * v
    n = noise(h, w, (4, 48), 4, 11)
    turns = u * 3.0
    # growth-line flames: transverse bands that zig-zag across the flank
    wave = turns * 26 + 0.9 * np.abs(np.sin(phi)) * 3 + 2.5 * n
    flame = 0.5 + 0.5 * np.sin(2 * np.pi * wave)
    flame = np.clip((flame - 0.35) * 4, 0, 1)
    side = np.clip((np.cos(phi) + 0.75) * 1.6, 0, 1)       # flames on the outer whorl and flanks
    fade = np.clip((2.9 - turns) * 2.5, 0, 1)              # the last half turn is plain
    cream = mix((0.93, 0.88, 0.78), (0.86, 0.80, 0.68), noise(h, w, (8, 64), 3, 12))
    rgb = mix(cream, np.array((0.50, 0.22, 0.09)) * (0.8 + 0.4 * n[..., None]), flame * side * fade)
    fine = 0.96 + 0.04 * np.sin(2 * np.pi * turns * 140)[..., None]
    return save_png("nautilus", rgb * fine)


def tex_planet(name, kind, seed):
    h, w = 512, 1024
    lat = np.linspace(-1, 1, h)[:, None]
    n = noise(h, w, (3, 6), 6, seed)
    if kind == "earth":
        land = n + 0.25 * noise(h, w, (6, 12), 4, seed + 1) > 0.66
        ocean = mix((0.04, 0.16, 0.38), (0.10, 0.32, 0.55), n)
        ground = mix((0.20, 0.38, 0.14), (0.55, 0.47, 0.30), noise(h, w, (8, 16), 3, seed + 2))
        rgb = np.where(land[..., None], ground, ocean)
        ice = np.clip((np.abs(lat) - 0.82) * 12 + (n - 0.5), 0, 1)
        rgb = mix(rgb, (0.92, 0.94, 0.96), np.broadcast_to(ice, (h, w)))
        cloud = np.clip((noise(h, w, (5, 10), 5, seed + 3) - 0.55) * 3, 0, 0.8)
        return save_png(name, mix(rgb, (0.97, 0.97, 0.97), cloud))
    if kind == "jupiter":
        bands = np.sin(lat * 23 + 1.6 * (n - 0.5) * 3) * 0.5 + 0.5
        rgb = mix((0.80, 0.70, 0.56), (0.55, 0.36, 0.22), np.broadcast_to(bands, (h, w)) ** 1.5)
        y, x = np.mgrid[0:h, 0:w]
        spot = np.exp(-(((x - 640) / 60.0) ** 2 + ((y - 330) / 26.0) ** 2))
        return save_png(name, mix(rgb, (0.72, 0.30, 0.18), spot))
    if kind == "saturn":
        bands = np.sin(lat * 15 + (n - 0.5) * 2) * 0.5 + 0.5
        return save_png(name, mix((0.90, 0.82, 0.62), (0.74, 0.62, 0.42), np.broadcast_to(bands, (h, w))))
    if kind == "venus":
        return save_png(name, mix((0.93, 0.84, 0.64), (0.80, 0.64, 0.42), n))
    # rock: mercury and the moon
    crater = np.clip((noise(h, w, (12, 24), 3, seed + 5) - 0.6) * 4, 0, 1)
    return save_png(name, mix((0.62, 0.60, 0.57), (0.36, 0.34, 0.32), np.clip(n + 0.5 * crater - 0.2, 0, 1)))


def tex_pages():
    h, w = 1024, 1024
    y = np.linspace(0, 1, h)[:, None]
    x = np.linspace(0, 1, w)[None, :]
    jitter = 4 * noise(h, w, (2, 6), 2, 21)
    lines = 0.5 + 0.5 * np.sin(2 * np.pi * (y * 420 + jitter))
    lines = lines ** 3                                        # thin dark gaps between leaves
    base = mix((0.86, 0.81, 0.68), (0.74, 0.67, 0.52), noise(h, w, (3, 8), 4, 22))
    edge = np.minimum(np.minimum(x, 1 - x), np.minimum(y, 1 - y))
    grime = np.clip(1 - edge / 0.12, 0, 1) ** 2 * (0.6 + 0.4 * noise(h, w, (6, 6), 3, 23))
    rgb = base * (1 - 0.22 * lines)[..., None]
    return save_png("pages", mix(rgb, (0.50, 0.42, 0.30), grime * 0.55))


def tex_tinted(src, name, scale, add):
    """A copy of a texture, darkened and shifted (the black stone from the marble)."""
    img = bpy.data.images.load(src)
    w, h = img.size
    px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)[::-1, :, :3]
    bpy.data.images.remove(img)
    lum = px.mean(axis=2, keepdims=True)
    return save_png(name, (1 - lum) ** 2.2 * np.array(scale) + np.array(add))


def tex_recolor(src, name, color):
    """A copy of a texture with its luminance laid on a new colour (the velvet in deep blue)."""
    img = bpy.data.images.load(src)
    w, h = img.size
    px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)[::-1, :, :3]
    bpy.data.images.remove(img)
    lum = px.mean(axis=2, keepdims=True)
    return save_png(name, np.clip(lum / lum.mean(), 0, 2) ** 0.8 * np.array(color))


# ---------------------------------------------------------------- materials

def img_node(nt, path, non_color=False):
    n = nt.nodes.new("ShaderNodeTexImage")
    n.image = bpy.data.images.load(path, check_existing=True)
    if non_color:
        n.image.colorspace_settings.name = "Non-Color"
    return n


def material(name, color=(0.8, 0.8, 0.8), metal=0.0, rough=0.5, base_tex=None, arm_tex=None, nor_tex=None,
             uv_scale=None, transmission=0.0, ior=1.45, emission=None, strength=0.0, sheen=0.0, coat=0.0, alpha=1.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    b = nt.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1.0)
    b.inputs["Metallic"].default_value = metal
    b.inputs["Roughness"].default_value = rough
    b.inputs["IOR"].default_value = ior
    b.inputs["Transmission Weight"].default_value = transmission
    b.inputs["Sheen Weight"].default_value = sheen
    b.inputs["Coat Weight"].default_value = coat
    if sheen:
        b.inputs["Sheen Tint"].default_value = (0.35, 0.5, 1.0, 1.0)
        b.inputs["Sheen Roughness"].default_value = 0.35
    if alpha < 1:
        b.inputs["Alpha"].default_value = alpha
    if emission:
        b.inputs["Emission Color"].default_value = (*emission, 1.0)
        b.inputs["Emission Strength"].default_value = strength
    mapping = None
    if uv_scale:
        uv = nt.nodes.new("ShaderNodeTexCoord")
        mapping = nt.nodes.new("ShaderNodeMapping")
        mapping.inputs["Scale"].default_value = (*uv_scale, 1.0)
        nt.links.new(uv.outputs["UV"], mapping.inputs["Vector"])

    def hook(n):
        if mapping:
            nt.links.new(mapping.outputs["Vector"], n.inputs["Vector"])
        return n

    if base_tex:
        t = hook(img_node(nt, base_tex))
        nt.links.new(t.outputs["Color"], b.inputs["Base Color"])
    if arm_tex:
        t = hook(img_node(nt, arm_tex, True))
        sep = nt.nodes.new("ShaderNodeSeparateColor")
        nt.links.new(t.outputs["Color"], sep.inputs["Color"])
        nt.links.new(sep.outputs["Green"], b.inputs["Roughness"])
        nt.links.new(sep.outputs["Blue"], b.inputs["Metallic"])
    if nor_tex:
        t = hook(img_node(nt, nor_tex, True))
        nm = nt.nodes.new("ShaderNodeNormalMap")
        nt.links.new(t.outputs["Color"], nm.inputs["Color"])
        nt.links.new(nm.outputs["Normal"], b.inputs["Normal"])
    return m


def A(*p):
    return os.path.join(ASSETS, *p)


BRASS = material("Brass", (0.80, 0.58, 0.28), metal=1.0, rough=0.22)
BRASS_BRUSHED = material("Brushed brass", (0.76, 0.56, 0.30), metal=1.0, rough=0.42)
STEEL = material("Polished steel", (0.80, 0.80, 0.82), metal=1.0, rough=0.08)
GLASS = material("Glass", (0.96, 0.98, 1.0), rough=0.0, transmission=1.0, ior=1.5)
GLASS_GREEN = material("Green glass", (0.70, 0.88, 0.80), rough=0.02, transmission=1.0, ior=1.5)
WATER = material("Water", (0.92, 0.97, 1.0), rough=0.0, transmission=1.0, ior=1.333)
SUN = material("Sun", (1.0, 0.55, 0.15), metal=0.0, rough=0.3, emission=(1.0, 0.45, 0.08), strength=1.3)
WOOD = material("Walnut", base_tex=A("wood_table_001", "wood_table_001_diff_2k.jpg"),
                arm_tex=A("wood_table_001", "wood_table_001_arm_2k.jpg"),
                nor_tex=A("wood_table_001", "wood_table_001_nor_gl_2k.jpg"), uv_scale=(2.6, 1.6))
WOOD_SMALL = material("Walnut base", base_tex=A("wood_table_001", "wood_table_001_diff_2k.jpg"),
                      arm_tex=A("wood_table_001", "wood_table_001_arm_2k.jpg"), coat=0.25)
VELVET = material("Velvet", base_tex=tex_recolor(A("velour_velvet", "velour_velvet_diff_2k.jpg"), "velvet_blue",
                                                 (0.035, 0.07, 0.21)),
                  arm_tex=A("velour_velvet", "velour_velvet_arm_2k.jpg"),
                  nor_tex=A("velour_velvet", "velour_velvet_nor_gl_2k.jpg"), uv_scale=(3, 3), sheen=0.8)
MARBLE = material("Marble", base_tex=A("marble_01", "marble_01_diff_2k.jpg"), rough=0.08, coat=1.0)
LEATHER = material("Leather", base_tex=A("brown_leather", "brown_leather_albedo_1k.jpg"),
                   arm_tex=A("brown_leather", "brown_leather_arm_1k.jpg"),
                   nor_tex=A("brown_leather", "brown_leather_nor_gl_1k.jpg"), uv_scale=(2, 2))
LEATHER_GREEN = material("Green leather", base_tex=tex_tinted(A("brown_leather", "brown_leather_albedo_1k.jpg"),
                                                              "leather_green", (0.10, 0.20, 0.14), (0.02, 0.05, 0.04)),
                         rough=0.55, nor_tex=A("brown_leather", "brown_leather_nor_gl_1k.jpg"), uv_scale=(2, 2))
PAGES = material("Pages", base_tex=tex_pages(), rough=0.85)


def load_rgb(path):
    img = bpy.data.images.load(path, check_existing=True)
    w, h = img.size
    px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)[::-1, :, :3]
    return px


def resize(px, h, w):
    ys = (np.arange(h) * px.shape[0] / h).astype(int)
    xs = (np.arange(w) * px.shape[1] / w).astype(int)
    return px[ys][:, xs]


def binding(name, leather):
    """One material for a whole book (so it is one object): an atlas with the leather on its left half and the
    pages on its right, and the leather's normal map beside a flat one."""
    left = resize(load_rgb(leather), 1024, 1024)
    right = resize(load_rgb(os.path.join(TEX, "pages.png")), 1024, 1024)
    base = save_png(name + "_atlas", np.concatenate([left, right], axis=1))
    nor = resize(load_rgb(A("brown_leather", "brown_leather_nor_gl_1k.jpg")), 1024, 1024)
    flat = np.ones_like(nor) * np.array([0.5, 0.5, 1.0])
    nmap = save_png(name + "_atlas_nor", np.concatenate([nor, flat], axis=1))
    m = material(name.replace("_", " ").title(), base_tex=base, nor_tex=nmap, rough=0.62)
    bpy.data.images[os.path.basename(nmap)].colorspace_settings.name = "Non-Color"
    return m


BINDING_BROWN = binding("brown_binding", A("brown_leather", "brown_leather_albedo_1k.jpg"))
BINDING_GREEN = binding("green_binding", os.path.join(TEX, "leather_green.png"))
SHELL = material("Nacre", base_tex=tex_nautilus(), rough=0.22, coat=1.0)
STONE_DARK = material("Black stone", base_tex=tex_tinted(A("marble_01", "marble_01_diff_2k.jpg"), "stone_dark",
                                                          (0.12, 0.13, 0.12), (0.01, 0.012, 0.012)), rough=0.06, coat=1.0)
PLANETS = {k: material(k.title(), base_tex=tex_planet(k, kind, s), rough=r)
           for k, kind, s, r in [("mercury", "rock", 31, 0.6), ("venus", "venus", 32, 0.45), ("earth", "earth", 33, 0.35),
                                 ("moon", "rock", 34, 0.7), ("jupiter", "jupiter", 35, 0.4), ("saturn", "saturn", 36, 0.4)]}
RING = material("Saturn ring", (0.80, 0.72, 0.56), rough=0.5)


# ---------------------------------------------------------------- mesh helpers

def new_obj(name, verts, faces, mat=None, smooth=True, parent=None):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], [tuple(f) for f in faces])
    me.update()
    if smooth:
        me.shade_smooth()
    ob = bpy.data.objects.new(name, me)
    scene.collection.objects.link(ob)
    if mat:
        ob.data.materials.append(mat)
    if parent:
        ob.parent = parent
    return ob


def grid_surface(name, fn, nu, nv, mat, wrap_u=False, wrap_v=True, parent=None):
    """A surface p = fn(u, v) over [0,1]², quads; UV = (u, v) on the vertices (seams duplicated)."""
    us = np.linspace(0, 1, nu + 1)
    vs = np.linspace(0, 1, nv + 1)
    verts, uvs = [], []
    for u in us:
        for v in vs:
            verts.append(fn(u, v))
            uvs.append((u, v))
    faces = []
    for i in range(nu):
        for j in range(nv):
            a = i * (nv + 1) + j
            faces.append((a, a + nv + 1, a + nv + 2, a + 1))
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    lay = me.uv_layers.new(name="UVMap")
    idx = np.zeros(len(me.loops), dtype=int)
    me.loops.foreach_get("vertex_index", idx)
    lay.data.foreach_set("uv", np.array(uvs)[idx].ravel())
    me.update()
    me.shade_smooth()
    ob = bpy.data.objects.new(name, me)
    scene.collection.objects.link(ob)
    ob.data.materials.append(mat)
    if parent:
        ob.parent = parent
    return ob


def lathe(name, profile, mat, seg=96, parent=None, loc=(0, 0, 0)):
    """Revolve a profile [(r, z)] about z. UV: u round, v along the profile's length."""
    prof = np.array(profile, dtype=float)
    L = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(prof, axis=0).T))])
    L = L / L[-1]
    ob = grid_surface(name, lambda u, v: (0, 0, 0), seg, len(prof) - 1, mat)
    me = ob.data
    co = []
    for i in range(seg + 1):
        a = 2 * math.pi * i / seg
        for r, z in prof:
            co.append((r * math.cos(a), r * math.sin(a), z))
    me.vertices.foreach_set("co", np.array(co).ravel())
    lay = me.uv_layers[0]
    uv = np.array([(i / seg, L[j]) for i in range(seg + 1) for j in range(len(prof))])
    idx = np.zeros(len(me.loops), dtype=int)
    me.loops.foreach_get("vertex_index", idx)
    lay.data.foreach_set("uv", uv[idx].ravel())
    me.update()
    weld(ob)
    ob.location = loc
    if parent:
        ob.parent = parent
    return ob


def weld(ob, d=1e-6):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=d)
    bm.to_mesh(ob.data)
    bm.free()
    ob.data.shade_smooth()


def modifier(ob, kind, **kw):
    m = ob.modifiers.new(kind.lower(), kind)
    for k, v in kw.items():
        setattr(m, k, v)
    return m


def prim(kind, name, mat, parent=None, smooth=True, **kw):
    getattr(bpy.ops.mesh, f"primitive_{kind}_add")(**kw)
    ob = bpy.context.object
    ob.name = ob.data.name = name
    ob.data.materials.append(mat)
    if smooth:
        bpy.ops.object.shade_smooth()
    if parent:
        mw = ob.matrix_world.copy()
        ob.parent = parent
        ob.matrix_world = mw
    return ob


def empty(name, loc=(0, 0, 0), parent=None):
    e = bpy.data.objects.new(name, None)
    e.location = loc
    scene.collection.objects.link(e)
    if parent:
        e.parent = parent
    return e


def gear(name, r, teeth, depth, width, mat, parent=None, z=0.0, hole=0.004):
    """A spur gear: trapezoid teeth on a ring, extruded `width` up from z."""
    pts = []
    for i in range(teeth):
        a0 = 2 * math.pi * i / teeth
        da = 2 * math.pi / teeth
        for f, rr in [(0.0, r - depth), (0.18, r - depth), (0.32, r), (0.68, r), (0.82, r - depth)]:
            a = a0 + f * da
            pts.append((rr * math.cos(a), rr * math.sin(a)))
    n = len(pts)
    inner = [(hole * math.cos(2 * math.pi * i / n), hole * math.sin(2 * math.pi * i / n)) for i in range(n)]
    verts = [(x, y, z) for x, y in pts] + [(x, y, z + width) for x, y in pts] + \
            [(x, y, z) for x, y in inner] + [(x, y, z + width) for x, y in inner]
    faces = []
    for i in range(n):
        j = (i + 1) % n
        faces.append((i, j, n + j, n + i))                                  # outer wall
        faces.append((2 * n + j, 2 * n + i, 3 * n + i, 3 * n + j))          # bore
        faces.append((n + i, n + j, 3 * n + j, 3 * n + i))                  # top
        faces.append((j, i, 2 * n + i, 2 * n + j))                          # bottom
    ob = new_obj(name, verts, faces, mat, smooth=False)
    if parent:
        ob.parent = parent
    return ob


def look_at(ob, target):
    d = Vector(target) - ob.location
    ob.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()


def subdivide_top(ob, cuts=24):
    """The table's big faces cut into a grid: a texture laid on a triangle by an affine map is exact only where the
    triangle is small on the page, and two triangles across a whole table top would bend the grain under perspective."""
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.subdivide_edges(bm, edges=[e for e in bm.edges if e.calc_length() > 0.5], cuts=cuts, use_grid_fill=True)
    bm.to_mesh(ob.data)
    bm.free()


# ---------------------------------------------------------------- the table and the cloth

FRONT = -0.26     # the table's front edge (y)
table = prim("cube", "Table", WOOD, smooth=False, size=1, location=(0, FRONT + 0.48, -0.025))
table.scale = (1.8, 0.96, 0.05)
bpy.ops.object.transform_apply(scale=True)
subdivide_top(table)
modifier(table, "BEVEL", width=0.006, segments=3)

bpy.ops.object.select_all(action="DESELECT")
bpy.context.view_layer.objects.active = table
table.select_set(True)
bpy.ops.object.modifier_add(type="COLLISION")
table.collision.use = True
table.collision.thickness_outer = 0.0015
table.collision.cloth_friction = 40.0

CLOTH_X, CLOTH_W, CLOTH_BACK, CLOTH_LEN = -0.14, 0.62, 0.012, 0.40
SIM_FRAMES = 80


def cloth_start(u, v):
    """The runner laid down loosely: its back edge on the table (held there), the rest rising over 10 cm to 2.5 cm in low waves
    a little longer than the table under them, so it settles into soft folds; 13 cm of it past the front edge."""
    x = CLOTH_X + CLOTH_W * u
    y = CLOTH_BACK - CLOTH_LEN * v
    ramp = min(1.0, v * CLOTH_LEN / 0.10)
    z = 0.0025 + ramp * (0.025 + 0.006 * math.sin(2 * math.pi * x / 0.08 + 2.0 * math.sin(3 * v))
                         + 0.003 * math.sin(2 * math.pi * y / 0.13))
    return (x, y, z)


NU, NV = 124, 142
velvet = grid_surface("Velvet Cloth", cloth_start, NU, NV, VELVET, wrap_v=False)
pin = velvet.vertex_groups.new(name="pin")
pin.add([i * (NV + 1) for i in range(NU + 1)], 1.0, "REPLACE")   # the back edge row
cl = velvet.modifiers.new("Cloth", "CLOTH")
cs = cl.settings
cs.quality = 15
cs.mass = 0.15
cs.tension_stiffness = cs.compression_stiffness = 15
cs.shear_stiffness = 5
cs.bending_stiffness = 0.05
cs.air_damping = 1.0
cs.vertex_group_mass, cs.pin_stiffness = "pin", 1.0
cl.collision_settings.distance_min = 0.0015
cl.collision_settings.collision_quality = 4
cl.collision_settings.friction = 40.0
cl.collision_settings.use_self_collision = True
cl.collision_settings.self_distance_min = 0.0015
cl.point_cache.frame_start, cl.point_cache.frame_end = 1, SIM_FRAMES


def simulate(frames):
    for f in range(1, frames + 1):
        scene.frame_set(f)


simulate(SIM_FRAMES)
bpy.context.view_layer.objects.active = velvet
bpy.ops.object.modifier_apply(modifier="Cloth")
scene.frame_set(1)
if "pin" in velvet.vertex_groups:
    velvet.vertex_groups.remove(velvet.vertex_groups["pin"])
modifier(velvet, "SOLIDIFY", thickness=0.0015, offset=-1)      # 1.5 mm of velvet under the simulated surface
bpy.ops.object.modifier_apply(modifier="solidify")
velvet.data.shade_smooth()

bpy.context.view_layer.update()


def ground(x, y):
    """The height of the table or cloth under (x, y)."""
    dg = bpy.context.evaluated_depsgraph_get()
    hit, loc, *_ = scene.ray_cast(dg, Vector((x, y, 1.0)), Vector((0, 0, -1)))
    return loc.z if hit else 0.0


# ---------------------------------------------------------------- the orrery

ORRERY = (-0.05, 0.14)
orrery = empty("Orrery", (*ORRERY, 0))
base = lathe("Orrery Base", [(0.0, 0.0), (0.105, 0.0), (0.108, 0.004), (0.108, 0.012), (0.100, 0.018), (0.092, 0.020),
                              (0.090, 0.026), (0.060, 0.030), (0.040, 0.040), (0.030, 0.046), (0.0, 0.046)],
             WOOD_SMALL, parent=orrery)
trim = lathe("Base Ring", [(0.109, 0.010), (0.112, 0.012), (0.112, 0.016), (0.109, 0.018), (0.100, 0.018)], BRASS,
             parent=orrery)
column = lathe("Column", [(0.0, 0.044), (0.016, 0.044), (0.018, 0.047), (0.012, 0.050), (0.0035, 0.050),
                           (0.0035, 0.200), (0.0, 0.200)], BRASS, seg=48, parent=orrery)
# the zodiac ring on three legs, with a tick every 5°
zring = prim("torus", "Zodiac Ring", BRASS, parent=orrery, major_radius=0.205, minor_radius=0.004, major_segments=160,
             minor_segments=16, location=(*ORRERY, 0.085))
zring.scale = (1, 1, 0.6)
ticks = []
for i in range(72):
    a = math.radians(5 * i)
    L = 0.012 if i % 6 == 0 else 0.006
    ticks.append((a, L))
tv, tf = [], []
for a, L in ticks:
    c, s = math.cos(a), math.sin(a)
    r0, r1, h, w = 0.205 - L, 0.205, 0.0885, 0.0007
    base_i = len(tv)
    for rr in (r0, r1):
        for ww in (-w, w):
            for zz in (h, h + 0.0012):
                tv.append((rr * c - ww * s, rr * s + ww * c, zz))
    q = [base_i + i for i in range(8)]
    tf += [(q[0], q[2], q[3], q[1]), (q[4], q[5], q[7], q[6]), (q[0], q[1], q[5], q[4]),
           (q[2], q[6], q[7], q[3]), (q[1], q[3], q[7], q[5]), (q[0], q[4], q[6], q[2])]
new_obj("Ring Ticks", tv, tf, BRASS, smooth=False, parent=orrery)
for i in range(3):
    a = math.radians(90 + 120 * i)
    pts = [(0.113 + 0.092 * t, 0.014 + 0.071 * (1 - (1 - t) ** 2)) for t in np.linspace(0, 1, 14)]
    leg = grid_surface(f"Ring Leg {i + 1}", lambda u, v, pts=pts, a=a: (0, 0, 0), 13, 12, BRASS)
    me = leg.data
    co = []
    for k, (r, z) in enumerate(pts):
        t = k / 13
        tang = np.array([0.092, 0.071 * 2 * (1 - t)])
        tang /= np.linalg.norm(tang)
        nrm = np.array([-tang[1], tang[0]])
        for j in range(13):
            ph = 2 * math.pi * j / 12
            rr = r + 0.0025 * math.cos(ph) * nrm[0]
            zz = z + 0.0025 * math.cos(ph) * nrm[1]
            side = 0.0025 * math.sin(ph)
            co.append((rr * math.cos(a) - side * math.sin(a), rr * math.sin(a) + side * math.cos(a), zz))
    me.vertices.foreach_set("co", np.array(co).ravel())
    me.update()
    leg.parent = orrery

SUN_Z = 0.215
prim("uv_sphere", "Sun", SUN, parent=None, radius=0.03, segments=64, ring_count=32, location=(*ORRERY, SUN_Z))
bpy.data.objects["Sun"].parent = orrery
bpy.data.objects["Sun"].location = (0, 0, SUN_Z)

def linear_keys(ob):
    """Constant rates: the object's keys interpolate linearly (Blender eases them by default)."""
    action = ob.animation_data.action
    curves = action.fcurves if hasattr(action, "fcurves") else [c for layer in action.layers for strip in layer.strips
                                                                   for bag in strip.channelbags for c in bag.fcurves]
    for fc in curves:
        for k in fc.keyframe_points:
            k.interpolation = "LINEAR"


def gear2(name, z, m, width, zc, tooth_at, bore, mat, parent):
    """A spur gear of z teeth, module m (pitch radius m z / 2), `width` thick about height zc, a tooth centred at angle
    `tooth_at` (radians), its bore `bore` wide; built round its parent's origin, so it turns about its own shaft."""
    p = 2 * math.pi / z
    rp, ra, rf = m * z / 2, m * z / 2 + m, m * z / 2 - 1.25 * m
    pts = []
    for i in range(z):
        c = tooth_at + i * p
        for r, f in ((rf, -0.30), (ra, -0.16), (ra, 0.16), (rf, 0.30)):
            pts.append((r * math.cos(c + f * p), r * math.sin(c + f * p)))
    n = len(pts)
    hole = [(bore * math.cos(2 * math.pi * i / n), bore * math.sin(2 * math.pi * i / n)) for i in range(n)]
    z0, z1 = zc - width / 2, zc + width / 2
    verts = [(x, y, z0) for x, y in pts] + [(x, y, z1) for x, y in pts] + [(x, y, z0) for x, y in hole] + \
        [(x, y, z1) for x, y in hole]
    faces = []
    for i in range(n):
        j = (i + 1) % n
        faces += [(i, j, n + j, n + i), (2 * n + j, 2 * n + i, 3 * n + i, 3 * n + j), (n + i, n + j, 3 * n + j, 3 * n + i),
                  (j, i, 2 * n + i, 2 * n + j)]
    ob = new_obj(name, verts, faces, mat, smooth=False)
    ob.parent = parent
    return ob


def bake_into_mesh(ob):
    """The object's own place, turn and scale moved into its mesh: its origin becomes its parent's (an arm's part
    then turns about the orrery's axis with the arm)."""
    ob.data.transform(ob.matrix_basis)
    ob.matrix_basis = Matrix.Identity(4)


# The gear train. A crank turns a lay shaft beside the column (C = 45 mm away); on it, one gear per planet meshes with
# a gear on that planet's tube round the column, z_lay + z_sun = 120 teeth for every pair (module 0.75 mm), so every
# pair has the same centre distance. Arm k turns at -z_lay/z_sun times the crank, and the tooth counts are chosen so
# those rates follow Kepler's third law, ω ∝ a^(-3/2), to within 2 %.
MODULE, PAIR = 0.00075, 120
LAY = MODULE * PAIR / 2
# planets: orbit radius a (m), planet radius, arm height, material, (sun gear, lay gear) teeth, gear height, tube radius
PLANETS_SPEC = [("Mercury", 0.055, 0.0075, 0.118, "mercury", (40, 80), 0.088, 0.0102),
                ("Venus", 0.083, 0.0105, 0.128, "venus", (58, 62), 0.079, 0.0089),
                ("Earth", 0.112, 0.0115, 0.138, "earth", (71, 49), 0.070, 0.0076),
                ("Jupiter", 0.148, 0.020, 0.148, "jupiter", (83, 37), 0.061, 0.0063),
                ("Saturn", 0.185, 0.016, 0.158, "saturn", (91, 29), 0.052, 0.0050)]
CRANK_TURN = 150.0    # degrees of the crank over the 10 s animation (Mercury's arm turns twice that)
MOON_RATE = 4.0       # the Moon's arm turns 4 times about the Earth for each turn of the Earth's arm
START = {"Mercury": 20, "Venus": 150, "Earth": 250, "Jupiter": 60, "Saturn": 200}
for name, a, z, rate in [(n, a, zs, zl / zs) for n, a, _, _, _, (zs, zl), _, _ in PLANETS_SPEC]:
    kepler = (a / 0.055) ** -1.5 * 2.0
    print(f"GEARS {name}: {z} : {round(z * rate)} teeth, rate {rate:.4f} x crank, Kepler {kepler:.4f}, "
          f"error {100 * (rate / kepler - 1):+.2f} %")

drive = empty("Drive", (LAY, 0, 0), parent=orrery)
parts = [lathe("Lay Shaft", [(0.0, 0.037), (0.0025, 0.037), (0.0025, 0.094), (0.0, 0.094)], BRASS, seg=24, parent=drive),
         lathe("Crank", [(0.0, 0.046), (0.006, 0.046), (0.006, 0.049), (0.0, 0.049)], BRASS_BRUSHED, seg=24, parent=drive)]
crank_arm = prim("cube", "Crank Arm", BRASS_BRUSHED, smooth=False, size=1, location=(0.014, 0, 0.0475))
crank_arm.scale = (0.024, 0.004, 0.003)
crank_arm.parent = drive
knob = prim("cylinder", "Crank Knob", WOOD_SMALL, radius=0.0025, depth=0.012, vertices=20, location=(0.025, 0, 0.055))
knob.parent = drive
for ob in (crank_arm, knob):
    bake_into_mesh(ob)
lathe("Lay Bearing", [(0.0, 0.030), (0.0045, 0.030), (0.0045, 0.045), (0.0, 0.045)], BRASS, seg=24, loc=(LAY, 0, 0),
      parent=orrery)
for name, a, pr, hz, mat, (zs, zl), gz, tube_r in PLANETS_SPEC:
    pivot = empty(f"{name} Arm", (0, 0, 0), parent=orrery)
    # the planet's gear on its tube, a tooth facing the lay shaft once the arm stands at its start angle
    gear2(f"{name} Gear", zs, MODULE, 0.005, gz, -math.radians(START[name]), tube_r, BRASS_BRUSHED, pivot)
    # the lay gear: a gap facing the column (a tooth half a pitch on), so the two mesh
    gear2(f"{name} Lay Gear", zl, MODULE, 0.005, gz, math.pi + math.pi / zl, 0.0025, BRASS, drive)
    lathe(f"{name} Tube", [(tube_r - 0.001, gz - 0.0025), (tube_r, gz - 0.0025), (tube_r, hz - 0.003),
                           (tube_r + 0.002, hz - 0.003), (tube_r + 0.002, hz + 0.003), (tube_r - 0.001, hz + 0.003)],
          BRASS_BRUSHED, seg=40, parent=pivot)
    rod = prim("cylinder", f"{name} Rod", BRASS, parent=None, radius=0.0016, depth=a - tube_r - 0.002, vertices=16,
               location=(tube_r + 0.002 + (a - tube_r - 0.002) / 2, 0, hz), rotation=(0, math.pi / 2, 0))
    rod.parent = pivot
    post = prim("cylinder", f"{name} Post", BRASS, parent=None, radius=0.0014, depth=SUN_Z - hz - pr * 0.6,
                vertices=16, location=(a, 0, hz + (SUN_Z - hz - pr * 0.6) / 2))
    post.parent = pivot
    elbow = prim("uv_sphere", f"{name} Joint", BRASS, radius=0.0028, segments=16, ring_count=8, location=(a, 0, hz))
    elbow.parent = pivot
    for ob in (rod, post, elbow):
        bake_into_mesh(ob)
    planet = prim("uv_sphere", name, PLANETS[mat], radius=pr, segments=48, ring_count=24, location=(a, 0, SUN_Z))
    planet.parent = pivot
    if name == "Earth":
        moon_arm = empty("Moon Arm", (a, 0, SUN_Z), parent=pivot)
        mrod = prim("cylinder", "Moon Rod", BRASS, radius=0.0008, depth=0.024, vertices=12,
                    location=(0.012, 0, 0), rotation=(0, math.pi / 2, 0))
        mrod.parent = moon_arm
        bake_into_mesh(mrod)
        moon = prim("uv_sphere", "Moon", PLANETS["moon"], radius=0.004, segments=24, ring_count=12, location=(0.024, 0, 0))
        moon.parent = moon_arm
        earth_rate = zl / zs
        for f, ang in [(1, 0), (FRAMES, -MOON_RATE * earth_rate * CRANK_TURN)]:
            moon_arm.rotation_euler = (0, 0, math.radians(ang))
            moon_arm.keyframe_insert("rotation_euler", index=2, frame=f)
        linear_keys(moon_arm)
    if name == "Saturn":
        ring = prim("torus", "Saturn Ring", RING, major_radius=pr * 1.8, minor_radius=pr * 0.45, major_segments=64,
                    minor_segments=12, location=(a, 0, SUN_Z), rotation=(math.radians(24), 0, 0))
        ring.scale = (1, 1, 0.08)
        ring.parent = pivot
    # the arm turns the other way from the crank, at z_lay / z_sun of its turn
    for f, ang in [(1, START[name]), (FRAMES, START[name] - zl / zs * CRANK_TURN)]:
        pivot.rotation_euler = (0, 0, math.radians(ang))
        pivot.keyframe_insert("rotation_euler", index=2, frame=f)
    linear_keys(pivot)
for f, ang in [(1, 0), (FRAMES, CRANK_TURN)]:
    drive.rotation_euler = (0, 0, math.radians(ang))
    drive.keyframe_insert("rotation_euler", index=2, frame=f)
linear_keys(drive)

# ---------------------------------------------------------------- the nautilus shell: r = a e^(b θ)

B_SPIRAL = math.log(3.0) / (2 * math.pi)       # the whorl triples its size each turn
TURNS = 3.0


def nautilus(u, v):
    th = (u - 1) * TURNS * 2 * math.pi                    # θ from −6π (oldest) to 0 (aperture)
    g = math.exp(B_SPIRAL * th)
    R, rho = 0.052 * g, 0.034 * g * (1 + 0.12 * u)
    phi = 2 * math.pi * v
    er = (math.cos(th), math.sin(th))
    rad = R + rho * math.cos(phi)
    return (rad * er[0], rad * er[1], 0.72 * rho * math.sin(phi))


# 17,600 triangles: few enough for Splinx to draw every one as a vector face with its texture
shell = grid_surface("Nautilus", nautilus, 220, 40, SHELL)
weld(shell, 1e-7)
shell.rotation_euler = (math.radians(90), math.radians(-200), math.radians(-12))
shell.location = (0.17, -0.06, 0.2)
bpy.context.view_layer.update()


def shell_centre(ob):
    """The thin shell's centre of mass: the mean of its faces' centres weighted by their areas (world)."""
    me = ob.data
    tot, acc = 0.0, Vector()
    for f in me.polygons:
        tot += f.area
        acc += f.area * f.center
    return ob.matrix_world @ (acc / tot)


def up_hit(ob, x, y):
    """The lowest point of `ob` straight above (x, y), world z (None: missed)."""
    dg = bpy.context.evaluated_depsgraph_get()
    oe = ob.evaluated_get(dg)
    inv = oe.matrix_world.inverted()
    hit, loc, *_ = oe.ray_cast(inv @ Vector((x, y, -1.0)), (inv.to_3x3() @ Vector((0, 0, 1))).normalized())
    return (oe.matrix_world @ loc).z if hit else None


# a brass display stand: a wide foot on the cloth, a stem and two forks; each fork's two prongs end in balls that touch
# the shell's underside on either flank, the four contacts straddling its centre of mass
def rod(name, p, q, r, mat):
    p, q = Vector(p), Vector(q)
    bpy.ops.mesh.primitive_cylinder_add(vertices=20, radius=r, depth=(q - p).length, location=(p + q) / 2)
    ob = bpy.context.object
    ob.name = name
    ob.rotation_euler = (q - p).to_track_quat("Z", "Y").to_euler()
    ob.data.materials.append(mat)
    return ob


com = shell_centre(shell)
n = (shell.matrix_world.to_3x3() @ Vector((0, 0, 1))).normalized()         # the coil's axis
d = n.cross(Vector((0, 0, 1))).normalized()                                 # along the coil plane, level
m = Vector((n.x, n.y, 0)).normalized()                                      # across it, level
FORK, PRONG, BALL, STAND_H = 0.030, 0.012, 0.003, 0.050
tips = [Vector((com.x, com.y, 0)) + s_ * FORK * d + t_ * PRONG * m for s_ in (-1, 1) for t_ in (-1, 1)]
contact = [up_hit(shell, t.x, t.y) for t in tips]
shell.location.x += 10      # out of the way of the rays that find the cloth under the stand
bpy.context.view_layer.update()
foot = max(ground(com.x + r * math.cos(a), com.y + r * math.sin(a)) for r in (0, 0.022, 0.044)
           for a in np.linspace(0, 2 * math.pi, 16))
shell.location.x -= 10
lift = (foot + STAND_H) - min(contact)
shell.location.z += lift
contact = [z + lift for z in contact]
parts = [lathe("Stand Foot", [(0.0, 0.0), (0.045, 0.0), (0.046, 0.002), (0.042, 0.006), (0.012, 0.009),
                              (0.006, 0.014), (0.0, 0.014)], BRASS, seg=64, loc=(com.x, com.y, foot))]
joint = Vector((com.x, com.y, foot + STAND_H - 0.022))
parts.append(rod("Stand Stem", (com.x, com.y, foot + 0.012), joint, 0.0035, BRASS))
for s_ in (-1, 1):
    base = joint + Vector((0, 0, 0.004)) + s_ * FORK * d
    parts.append(rod("Stand Arm", joint, base, 0.0025, BRASS))
    a, b = base - PRONG * m, base + PRONG * m
    parts.append(rod("Stand Bar", a, b, 0.0022, BRASS))
    for t_, end in ((-1, a), (1, b)):
        k = (0 if s_ < 0 else 2) + (0 if t_ < 0 else 1)
        top = Vector((tips[k].x, tips[k].y, contact[k] - BALL))
        parts.append(rod("Stand Prong", end, top, 0.0018, BRASS))
        bpy.ops.mesh.primitive_uv_sphere_add(radius=BALL, segments=16, ring_count=8, location=top)
        bpy.context.object.data.materials.append(BRASS)
        parts.append(bpy.context.object)
bpy.ops.object.select_all(action="DESELECT")
for ob in parts:
    ob.select_set(True)
bpy.context.view_layer.objects.active = parts[0]
bpy.ops.object.join()
stand = parts[0]
stand.name = stand.data.name = "Shell Stand"
bpy.context.view_layer.update()
print("nautilus: centre of mass", tuple(round(v, 4) for v in shell_centre(shell)), "inside the contacts",
      [tuple(round(c, 4) for c in (t.x, t.y)) for t in tips])

# ---------------------------------------------------------------- the glass Klein bottle


def catmull(points, n):
    """n points along a Catmull–Rom spline through `points` (end tangents from the end chords)."""
    P = [np.array(p, float) for p in points]
    P = [2 * P[0] - P[1]] + P + [2 * P[-1] - P[-2]]
    out = []
    for k in range(1, len(P) - 2):
        for t in np.linspace(0, 1, n, endpoint=False):
            p0, p1, p2, p3 = P[k - 1], P[k], P[k + 1], P[k + 2]
            out.append(0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t
                              + (-p0 + 3 * p1 - 3 * p2 + p3) * t ** 3))
    out.append(P[-2])
    return out


def klein_rings():
    """The glassblower's Klein bottle as a loop of circles (centre, axis e1, axis e2, radius). The base is a surface
    of revolution: the inner tube runs down the axis, flares into the flat bottom and comes up as the body's wall to
    the bulb's shoulder. From there the neck rises, arcs over, comes down beside the bulb, passes through its wall and
    runs down the axis back into the base."""
    rings = []
    ex, ey = np.array((1.0, 0, 0)), np.array((0, 1.0, 0))
    base = [(0.012, 0.050), (0.012, 0.030), (0.016, 0.014), (0.026, 0.005), (0.038, 0.0015), (0.050, 0.004),
            (0.060, 0.016), (0.066, 0.040), (0.066, 0.066), (0.060, 0.092), (0.046, 0.114), (0.030, 0.130),
            (0.020, 0.145), (0.016, 0.160)]
    prof = catmull(base, 8)
    for r, z in prof:
        rings.append((np.array((0, 0, z)), ex, ey, r))
    neck = [(0, 0, 0.160), (0, 0, 0.185), (0.012, 0, 0.212), (0.045, 0, 0.226), (0.080, 0, 0.212), (0.100, 0, 0.180),
            (0.100, 0, 0.140), (0.088, 0, 0.110), (0.060, 0, 0.088), (0.030, 0, 0.072), (0.008, 0, 0.060),
            (0, 0, 0.050)]
    pts = catmull(neck, 12)
    radius = lambda q: 0.016 + (0.011 - 0.016) * min(1, q / 0.12) + (0.012 - 0.011) * max(0, (q - 0.85) / 0.15)
    e1 = ex.copy()
    for k in range(1, len(pts)):
        c = pts[k]
        tvec = pts[min(k + 1, len(pts) - 1)] - pts[k - 1]
        tvec /= np.linalg.norm(tvec)
        e1 = e1 - tvec * np.dot(e1, tvec)                   # parallel transport
        e1 /= np.linalg.norm(e1)
        e2 = np.cross(tvec, e1)
        rings.append((c, e1.copy(), e2, radius(k / (len(pts) - 1))))
    return rings


def klein_mesh(name, mat, nv=64):
    rings = klein_rings()
    verts, uvs, faces = [], [], []
    n = len(rings)
    for i, (c, e1, e2, r) in enumerate(rings):
        for j in range(nv + 1):
            a = 2 * math.pi * j / nv
            verts.append(tuple(c + r * (math.cos(a) * e1 + math.sin(a) * e2)))
            uvs.append((i / (n - 1), j / nv))
    for i in range(n - 1):
        for j in range(nv):
            a = i * (nv + 1) + j
            faces.append((a, a + nv + 1, a + nv + 2, a + 1))
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    lay = me.uv_layers.new(name="UVMap")
    idx = np.zeros(len(me.loops), dtype=int)
    me.loops.foreach_get("vertex_index", idx)
    lay.data.foreach_set("uv", np.array(uvs)[idx].ravel())
    me.update()
    ob = bpy.data.objects.new(name, me)
    scene.collection.objects.link(ob)
    ob.data.materials.append(mat)
    weld(ob, 2e-4)
    return ob


kb = klein_mesh("Klein Bottle", GLASS_GREEN)
modifier(kb, "SOLIDIFY", thickness=0.0016, offset=0)
kb.scale = (1.15, 1.15, 1.15)
kb.rotation_euler = (0, 0, math.radians(150))
kb.location = (0.40, 0.21, 0.0008)

# ---------------------------------------------------------------- the carafe, its water and stopper

CARAFE = (-0.40, 0.42)
outer = [(0.0, 0.0), (0.050, 0.0), (0.056, 0.004), (0.062, 0.03), (0.066, 0.07), (0.064, 0.11), (0.052, 0.15),
         (0.030, 0.185), (0.020, 0.21), (0.019, 0.245), (0.024, 0.255), (0.025, 0.26)]
inner = [(0.022, 0.258), (0.0165, 0.25), (0.0165, 0.21), (0.027, 0.185), (0.049, 0.15), (0.061, 0.11),
         (0.063, 0.07), (0.059, 0.03), (0.052, 0.010), (0.0, 0.010)]
lathe("Carafe", outer + inner, GLASS, seg=128, loc=(*CARAFE, 0))
water = [(0.0, 0.0105), (0.0518, 0.0105), (0.0588, 0.03), (0.0628, 0.07), (0.0608, 0.11), (0.0572, 0.1235),
         (0.0555, 0.1255), (0.050, 0.1240), (0.040, 0.1232), (0.0, 0.1230)]   # the top curls up the glass: a meniscus
lathe("Water", water, WATER, seg=128, loc=(*CARAFE, 0))
# the stopper's plug hangs in the neck (inner radius 16.5 mm) and its collar rests on the lip (top at 26 cm)
lathe("Stopper", [(0.0, 0.228), (0.0150, 0.228), (0.0158, 0.255), (0.0235, 0.2600), (0.0240, 0.2635), (0.012, 0.268),
                  (0.006, 0.272), (0.02, 0.29), (0.026, 0.31), (0.02, 0.33), (0.0, 0.338)], GLASS, seg=64, loc=(*CARAFE, 0))

# ---------------------------------------------------------------- books, stacked


def book(name, w, d, h, cover_mat, loc, rz, seed):
    """A hardback: boards overhanging a bowed page block, a rounded spine, brass bands."""
    root = empty(name, loc)
    root.rotation_euler = (0, 0, math.radians(rz))
    t, over = 0.0026, 0.003
    for part, oz in (("Cover", t / 2), ("Cover Back", h - t / 2)):
        bpy.ops.mesh.primitive_cube_add(size=1, location=(over / 2, 0, oz))
        ob = bpy.context.object
        ob.name = ob.data.name = f"{name} {part}"
        ob.scale = (w, d, t)
        bpy.ops.object.transform_apply(scale=True)
        ob.data.materials.append(cover_mat)
        # boards cut into faces about the size of the page block's, so a painter's order of faces stays right
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        bmesh.ops.subdivide_edges(bm, edges=[e for e in bm.edges if e.calc_length() > 0.02], cuts=8, use_grid_fill=True)
        bm.to_mesh(ob.data)
        bm.free()
        ob.parent = root
    # the page block: subdivided box, its fore-edge bowed out, the spine side bowed in
    pw, pd, ph = w - over - 0.003, d - 2 * over, h - 2 * t
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 0, 0))
    pages = bpy.context.object
    pages.name = pages.data.name = f"{name} Pages"
    pages.scale = (pw, pd, ph)
    bpy.ops.object.transform_apply(scale=True)
    bm = bmesh.new()
    bm.from_mesh(pages.data)
    bmesh.ops.subdivide_edges(bm, edges=bm.edges, cuts=10, use_grid_fill=True)
    for vtx in bm.verts:
        zn = vtx.co.z / (ph / 2)
        xn = vtx.co.x / (pw / 2)
        bow = 0.0022 * (1 - zn * zn)
        vtx.co.x += bow * (xn if xn > 0 else 0.6 * xn)
    bm.to_mesh(pages.data)
    bm.free()
    pages.location = (0.0005, 0, h / 2)
    pages.data.materials.append(PAGES)
    pages.data.shade_smooth()
    pages.parent = root
    # rounded spine: a flattened cylinder along the book's depth
    bpy.ops.mesh.primitive_cylinder_add(vertices=40, radius=1, depth=d, end_fill_type="NOTHING",
                                        location=(-w / 2 + over / 2 + 0.0015, 0, h / 2), rotation=(math.pi / 2, 0, 0))
    sp = bpy.context.object
    sp.name = sp.data.name = f"{name} Spine"
    sp.scale = (0.0045, h / 2, 1)
    sp.data.materials.append(cover_mat)
    bpy.ops.object.shade_smooth()
    sp.parent = root
    for k in range(3):   # brass bands round the spine
        bpy.ops.mesh.primitive_torus_add(major_radius=1, minor_radius=0.05, major_segments=40, minor_segments=8,
                                         location=(-w / 2 + over / 2 + 0.0015, (k - 1) * d * 0.3, h / 2),
                                         rotation=(math.pi / 2, 0, 0))
        ob = bpy.context.object
        ob.name = ob.data.name = f"{name} Band {k + 1}"
        ob.scale = (0.0048, h / 2 - 0.0012, 0.02)
        ob.data.materials.append(BRASS)
        bpy.ops.object.shade_smooth()
        ob.parent = root
    # one object per book: the covers, spine and pages joined, their UVs moved into the binding's atlas (vector
    # drawing orders objects as wholes; parts of one object are ordered face by face)
    atlas = BINDING_GREEN if cover_mat is LEATHER_GREEN else BINDING_BROWN
    parts = [bpy.data.objects[f"{name} {part}"] for part in ("Cover", "Cover Back", "Spine", "Pages")]
    for ob in parts:
        bpy.ops.object.select_all(action="DESELECT")
        bpy.context.view_layer.objects.active = ob
        ob.select_set(True)
        for mod in list(ob.modifiers):
            bpy.ops.object.modifier_apply(modifier=mod.name)
        if not ob.data.uv_layers:
            ob.data.uv_layers.new(name="UVMap")
        uv = ob.data.uv_layers[0].data
        co = np.zeros(len(uv) * 2)
        uv.foreach_get("uv", co)
        co = co.reshape(-1, 2)
        if ob.name.endswith("Pages"):
            co[:, 0] = 0.5 + 0.5 * np.clip(co[:, 0], 0, 1)
        else:
            co[:, 0] = 0.5 * np.clip(co[:, 0], 0.001, 0.999)
        uv.foreach_set("uv", co.ravel())
        ob.data.materials.clear()
        ob.data.materials.append(atlas)
    bpy.ops.object.select_all(action="DESELECT")
    for ob in parts:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    parts[0].name = parts[0].data.name = f"{name} Binding"
    # faces no camera can see go: every face turned down (onto the table, a book or the pages) and the page block's
    # top under its board; vector drawing orders faces by depth, and one lying on another could show through it
    bm = bmesh.new()
    bm.from_mesh(parts[0].data)
    uvl = bm.loops.layers.uv.active
    hidden = [f for f in bm.faces if f.normal.z < -0.9 or
              (f.normal.z > 0.9 and sum(lp[uvl].uv.x for lp in f.loops) / len(f.loops) > 0.5)]
    bmesh.ops.delete(bm, geom=hidden, context="FACES")
    bm.to_mesh(parts[0].data)
    bm.free()
    return root


# stacked: each rests on the one below, its centre over it; the top one skewed
book("Book Atlas", 0.25, 0.18, 0.042, LEATHER, (-0.315, -0.03, 0.0), 14, 1)
book("Book Elements", 0.22, 0.155, 0.034, LEATHER_GREEN, (-0.312, -0.026, 0.042), 6, 2)
book("Book Notes", 0.19, 0.13, 0.026, LEATHER, (-0.308, -0.03, 0.076), 21, 3)

# ---------------------------------------------------------------- stones

prim("uv_sphere", "Marble Sphere", MARBLE, radius=0.03, segments=64, ring_count=32, location=(0.0, -0.165, ground(0.0, -0.165) + 0.03))
prim("uv_sphere", "Black Sphere", STONE_DARK, radius=0.021, segments=64, ring_count=32, location=(0.09, -0.205, ground(0.09, -0.205) + 0.021))
prim("uv_sphere", "Steel Ball", STEEL, radius=0.012, segments=48, ring_count=24, location=(-0.04, -0.19, ground(-0.04, -0.19) + 0.012))


# ---------------------------------------------------------------- Poly Haven models


def place_model(path, prefix, loc, rz=0.0, rx=0.0, scale=1.0, sit=True):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    root = empty(prefix, (0, 0, 0))
    for o in new:
        if o.parent is None:
            o.parent = root
        if o.type == "MESH":
            o.name = prefix if len([m for m in new if m.type == "MESH"]) == 1 else \
                f"{prefix} {o.name.replace('_', ' ').replace(os.path.basename(os.path.dirname(path)).replace('_', ' '), '').strip().title() or 'Body'}"
    root.scale = (scale,) * 3
    root.rotation_euler = (rx, 0, rz)
    bpy.context.view_layer.update()
    if sit:
        loc = (loc[0], loc[1], loc[2] + ground(loc[0], loc[1]))
        zmin = min((o.matrix_world @ v.co).z for o in new if o.type == "MESH" for v in o.data.vertices)
        root.location = (loc[0], loc[1], loc[2] - zmin)
    else:
        root.location = loc
    for o in new:
        for slot in getattr(o, "material_slots", []):
            m = slot.material
            if m and m.use_nodes and "lens" not in m.name and "glass" not in m.name:
                for n in m.node_tree.nodes:
                    if n.type == "BSDF_PRINCIPLED":
                        n.inputs["Transmission Weight"].default_value = 0.0
                        n.inputs["Subsurface Weight"].default_value = 0.0
    bpy.context.view_layer.update()
    for o in new:
        if o.parent == root:
            mw = o.matrix_world.copy()
            o.parent = None
            o.matrix_world = mw
    bpy.data.objects.remove(root)
    for o in new:
        if o.type == "MESH" and o.name.endswith(".001"):
            o.name = o.name[:-4]


place_model(A("food_pomegranate_01", "food_pomegranate_01_1k.gltf"), "Pomegranate", (0.33, -0.09, 0.0), rz=0.6)
place_model(A("lemon", "lemon_1k.gltf"), "Lemon", (0.29, -0.185, 0.0), rz=1.2, rx=math.radians(90))
place_model(A("magnifying_glass_01", "magnifying_glass_01_1k.gltf"), "Magnifying Glass", (-0.43, 0.17, 0.0),
            rz=math.radians(-70), rx=math.radians(90))
place_model(A("pocket_watch", "pocket_watch_1k.gltf"), "Pocket Watch", (-0.12, -0.15, 0.0), rz=math.radians(30),
            rx=math.radians(-90))

watch_parts = [o for o in bpy.data.objects if o.type == "MESH" and o.name.startswith("Pocket Watch")]
bpy.ops.object.select_all(action="DESELECT")
for o in watch_parts:
    o.select_set(True)
frame = bpy.data.objects["Pocket Watch Frame"]
bpy.context.view_layer.objects.active = frame
bpy.ops.object.join()
frame.name = frame.data.name = "Pocket Watch"

# ---------------------------------------------------------------- gravity: the loose objects settle

LOOSE = ["Pomegranate", "Lemon", "Pocket Watch", "Marble Sphere", "Black Sphere", "Steel Ball"]
for name in LOOSE:     # their origins at their centres of mass (the models' origins sit at one end)
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = bpy.data.objects[name]
    bpy.data.objects[name].select_set(True)
    bpy.ops.object.origin_set(type="ORIGIN_CENTER_OF_MASS", center="MEDIAN")


def drop(name):
    """Lower an object straight down until it touches what is under it (the lowest gap between its underside and the
    table or cloth below goes to zero): a contact, no gap, no overlap."""
    ob = bpy.data.objects[name]
    bpy.context.view_layer.update()
    pts = [ob.matrix_world @ v.co for v in ob.data.vertices]
    lo = min(p.z for p in pts)
    low = [p for p in pts if p.z < lo + 0.01]
    ob.location.x += 10
    bpy.context.view_layer.update()
    gap = min(p.z - ground(p.x, p.y) for p in low[:: max(1, len(low) // 400)])
    ob.location.x -= 10
    ob.location.z -= gap


for name in LOOSE:
    drop(name)


def lay_on_book(name, book_name, handle_angle):
    """The magnifier flat on the top book: its lens over the book's centre (the centre of mass over the board), the
    handle pointing `handle_angle` (degrees) out over the edge, the glass touching the board."""
    o, book = bpy.data.objects[name], bpy.data.objects[book_name]
    me = o.data
    lens_i = next(i for i, m in enumerate(o.material_slots) if "lens" in m.material.name)
    lens = [o.matrix_world @ me.vertices[v].co for p in me.polygons if p.material_index == lens_i for v in p.vertices]
    lc = sum(lens, Vector()) / len(lens)
    far = max((o.matrix_world @ v.co for v in me.vertices), key=lambda v: (v - lc).length)
    turn = math.radians(handle_angle) - math.atan2(far.y - lc.y, far.x - lc.x)
    mw = Matrix.Translation(lc) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Translation(-lc) @ o.matrix_world
    bc = book.matrix_world @ (sum((Vector(c) for c in book.bound_box), Vector()) / 8)
    top = max((book.matrix_world @ v.co).z for v in book.data.vertices)
    low = min((mw @ v.co).z for v in me.vertices)
    o.matrix_world = Matrix.Translation(Vector((bc.x - lc.x, bc.y - lc.y, top - low + 0.0002))) @ mw


lay_on_book("Magnifying Glass", "Book Notes Binding", 205)


def press(name, sink=0.001):
    """The object's weight presses the velvet's pile: it sinks `sink` into the cloth's top and the cloth under it takes
    its shape (a dent with the object touching it all over its contact), never below the cloth's own underside."""
    ob = bpy.data.objects[name]
    cloth = bpy.data.objects["Velvet Cloth"]
    ob.location.z -= sink
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    oe = ob.evaluated_get(dg)
    inv = oe.matrix_world.inverted()
    me_o = oe.to_mesh()
    pts = [oe.matrix_world @ v.co for v in me_o.vertices]
    oe.to_mesh_clear()
    lo = [min(q[k] for q in pts) for k in range(3)]
    hi = [max(q[k] for q in pts) for k in range(3)]
    me = cloth.data
    co = np.zeros(len(me.vertices) * 3)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    mw = cloth.matrix_world
    moved = 0
    for i, c in enumerate(co):
        w = mw @ Vector(c)
        if not (lo[0] - 0.004 < w.x < hi[0] + 0.004 and lo[1] - 0.004 < w.y < hi[1] + 0.004) or w.z > lo[2] + 0.004:
            continue
        o = inv @ Vector((w.x, w.y, lo[2] - 0.05))
        d = (inv.to_3x3() @ Vector((0, 0, 1))).normalized()
        hit, loc, *_ = oe.ray_cast(o, d)
        if hit:
            z = (oe.matrix_world @ loc).z - 0.0001
            if z < w.z:
                co[i] = (mw.inverted() @ Vector((w.x, w.y, max(z, w.z - 0.0012))))
                moved += 1
    me.vertices.foreach_set("co", co.ravel())
    me.update()
    return moved


for name in ("Pomegranate", "Lemon", "Pocket Watch", "Marble Sphere", "Black Sphere", "Steel Ball", "Shell Stand"):
    print("pressed", name, press(name))
bpy.data.objects["Nautilus"].location.z -= 0.001      # it rides on its stand


def overlaps(names, skip=()):
    """Pairs of the named objects whose surfaces cross (BVH overlap of their evaluated meshes)."""
    from mathutils.bvhtree import BVHTree
    dg = bpy.context.evaluated_depsgraph_get()
    trees = {}
    for n in names:
        ob = bpy.data.objects[n].evaluated_get(dg)
        me = ob.to_mesh()
        trees[n] = BVHTree.FromPolygons([ob.matrix_world @ v.co for v in me.vertices], [p.vertices for p in me.polygons])
        ob.to_mesh_clear()
    out = []
    for i, a in enumerate(names):
        for b in names[i + 1:]:
            if (a, b) not in skip and trees[a].overlap(trees[b]):
                out.append((a, b))
    return out


CHECK = LOOSE + ["Magnifying Glass", "Nautilus", "Shell Stand", "Klein Bottle", "Carafe", "Stopper", "Table", "Velvet Cloth", "Orrery Base",
                 "Book Atlas Binding", "Book Elements Binding", "Book Notes Binding"]
print("OVERLAPS", overlaps(CHECK, skip={("Velvet Cloth", "Table")}))

# ---------------------------------------------------------------- light, world, camera

world = bpy.data.worlds.new("Reading room")
scene.world = world
world.use_nodes = True
wn = world.node_tree
env = wn.nodes.new("ShaderNodeTexEnvironment")
env.image = bpy.data.images.load(A("reading_room", "reading_room_2k.hdr"))
wmap = wn.nodes.new("ShaderNodeMapping")
wmap.inputs["Rotation"].default_value = (0, 0, math.radians(110))
wn.links.new(wn.nodes.new("ShaderNodeTexCoord").outputs["Generated"], wmap.inputs["Vector"])
wn.links.new(wmap.outputs["Vector"], env.inputs["Vector"])
wn.nodes["Background"].inputs["Strength"].default_value = 0.12
wn.links.new(env.outputs["Color"], wn.nodes["Background"].inputs["Color"])


def spot(name, loc, target, watts, color, size, radius):
    ld = bpy.data.lights.new(name, "SPOT")
    ld.energy, ld.color = watts, color
    ld.spot_size, ld.spot_blend = math.radians(size), 0.6
    ld.shadow_soft_size = radius
    ob = bpy.data.objects.new(name, ld)
    scene.collection.objects.link(ob)
    ob.location = loc
    look_at(ob, target)
    return ob


key = spot("Key Light", (-0.85, -0.12, 0.36), (0.10, 0.02, 0.04), 95, (1.0, 0.80, 0.58), 60, 0.07)
spot("Rim Light", (0.45, 0.95, 0.50), (0.05, 0.05, 0.12), 70, (0.72, 0.84, 1.0), 50, 0.06)
ad = bpy.data.lights.new("Fill", "AREA")
ad.energy, ad.size, ad.color = 7, 0.9, (0.78, 0.86, 1.0)
fill = bpy.data.objects.new("Fill", ad)
scene.collection.objects.link(fill)
fill.location = (0.6, -1.0, 0.5)
look_at(fill, (0, 0, 0.05))

cam_data = bpy.data.cameras.new("Camera")
cam_data.lens = 34
cam_data.dof.use_dof = True
cam_data.dof.aperture_fstop = 4.0
cam = bpy.data.objects.new("Camera", cam_data)
scene.collection.objects.link(cam)
scene.camera = cam
focus = empty("Focus", (*ORRERY, 0.17))
cam_data.dof.focus_object = focus
TARGET = Vector((-0.01, 0.04, 0.085))
for f, ang, dist, h in [(1, -6.0, 0.98, 0.36), (FRAMES, 4.0, 0.90, 0.32)]:
    a = math.radians(ang)
    cam.location = TARGET + Vector((dist * math.sin(a), -dist * math.cos(a), h))
    look_at(cam, TARGET)
    cam.keyframe_insert("location", frame=f)
    cam.keyframe_insert("rotation_euler", frame=f)
for fc in (cam.animation_data.action.fcurves if hasattr(cam.animation_data.action, "fcurves") else []):
    for k in fc.keyframe_points:
        k.interpolation = "BEZIER"

for name in ("Carafe", "Water", "Stopper", "Klein Bottle"):
    bpy.data.objects[name].cycles.is_caustics_caster = True
for name in ("Table", "Velvet Cloth"):
    bpy.data.objects[name].cycles.is_caustics_receiver = True
key.data.cycles.is_caustics_light = True

scene.render.engine = "CYCLES"
scene.render.resolution_x, scene.render.resolution_y = 1920, 1080
scene.view_settings.view_transform = "AgX"
scene.view_settings.look = "AgX - Medium High Contrast"
scene.frame_set(1)

bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, "still-life.blend"))

# ---------------------------------------------------------------- glTF export, textures at 1k
for img in bpy.data.images:
    if img.source == "FILE" and not img.filepath.endswith(".hdr"):
        # base colours at up to 1024 px; normal and roughness maps (Splinx averages or skips them) at 512
        side = 512 if any(k in img.name for k in ("nor", "arm", "rough", "ao")) else 1024
        w, h = img.size
        if max(w, h) > side:
            img.scale(side, max(1, round(side * h / w)))
bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, "still-life.glb"), export_format="GLB", export_yup=True,
                          export_apply=True, export_animations=True, export_cameras=True, export_lights=True,
                          export_materials="EXPORT", export_image_format="JPEG", export_jpeg_quality=85)
print("WROTE", OUT)
