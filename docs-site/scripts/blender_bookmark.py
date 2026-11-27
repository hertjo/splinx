# The still life's bookmark and drop: a ribbon skinned to four bones that swings over the top book's edge, and a
# drop of water with two shape keys (squash, stretch) weighted in turn, placed in the still life's space and exported
# alone as glTF Binary (guide-examples/assets/bookmark.glb):
#   blender -b --python blender_bookmark.py -- still-life.glb bookmark.glb
import math
import sys

import bpy
from mathutils import Vector

src, out = sys.argv[sys.argv.index("--") + 1:][:2]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
scene = bpy.context.scene
scene.render.fps = 24
book = bpy.data.objects["Book Notes Binding"]
corners = [book.matrix_world @ Vector(c) for c in book.bound_box]
lo = Vector([min(c[k] for c in corners) for k in range(3)])
hi = Vector([max(c[k] for c in corners) for k in range(3)])
print("BOOK", lo, hi)
for o in list(bpy.data.objects):
    bpy.data.objects.remove(o, do_unlink=True)

def material(name, rgb, rough, metal=0.0, alpha=1.0, transmission=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*rgb, alpha)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    b.inputs["Transmission Weight"].default_value = transmission
    return m

# the ribbon: 1.2 cm wide, 14 cm long, leaving the top book's spine side (−x) and hanging down past its edge
length, width, rows = 0.14, 0.012, 28
top = Vector((lo.x + 0.01, (lo.y + hi.y) / 2, hi.z + 0.0005))
verts, faces = [], []
for j in range(rows + 1):
    s = j / rows
    for i in (0, 1):
        verts.append((-s * length, (i - 0.5) * width, 0.0))
for j in range(rows):
    a = 2 * j
    faces.append((a, a + 1, a + 3, a + 2))
mesh = bpy.data.meshes.new("Bookmark")
mesh.from_pydata(verts, [], faces)
mesh.materials.append(material("Ribbon", (0.45, 0.03, 0.04), 0.55))
ribbon = bpy.data.objects.new("Bookmark", mesh)
scene.collection.objects.link(ribbon)
ribbon.location = top
# its bones: four down the ribbon
arm_data = bpy.data.armatures.new("Bookmark Rig")
rig = bpy.data.objects.new("Bookmark Rig", arm_data)
scene.collection.objects.link(rig)
rig.location = top
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode="EDIT")
bones = []
for k in range(4):
    b = arm_data.edit_bones.new(f"Bone {k + 1}")
    b.head = (-length * k / 4, 0, 0)
    b.tail = (-length * (k + 1) / 4, 0, 0)
    if bones:
        b.parent = bones[-1]
        b.use_connect = True
    bones.append(b)
bpy.ops.object.mode_set(mode="OBJECT")
# weights: each vertex between the two nearest bone middles
for k in range(4):
    ribbon.vertex_groups.new(name=f"Bone {k + 1}")
for vi, v in enumerate(mesh.vertices):
    t = -v.co.x / length * 4 - 0.5
    k0 = max(0, min(3, math.floor(t)))
    f = min(max(t - k0, 0.0), 1.0) if k0 < 3 else 0.0
    ribbon.vertex_groups[k0].add([vi], 1.0 - f, "REPLACE")
    if f > 0 and k0 + 1 <= 3:
        ribbon.vertex_groups[k0 + 1].add([vi], f, "REPLACE")
ribbon.parent = rig
ribbon.location = (0, 0, 0)
mod = ribbon.modifiers.new("Rig", "ARMATURE")
mod.object = rig
# the sway: the first bone bends down over the book's edge, the others swing, 4 s
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode="POSE")
frames = range(1, 97, 4)
for f in frames:
    t = (f - 1) / 24
    for k, pb in enumerate(rig.pose.bones):
        pb.rotation_mode = "XYZ"
        bend = (0.35 if k == 0 else 0.25) + 0.22 * math.sin(2 * math.pi * t / 4 - 0.6 * k)
        swing = 0.18 * math.sin(2 * math.pi * t / 2 - 0.8 * k) if k > 0 else 0.0
        # x across the ribbon (the bend over the edge), z out of it (the swing); y runs along the bone
        pb.rotation_euler = (-bend, 0.0, swing)
        pb.keyframe_insert("rotation_euler", frame=f)
bpy.ops.object.mode_set(mode="OBJECT")

# the drop: a sphere 1.6 cm across on the top book's front corner, with shape keys
bpy.ops.mesh.primitive_uv_sphere_add(segments=32, ring_count=16, radius=0.008, location=(hi.x - 0.03, lo.y + 0.025, hi.z + 0.008))
drop = bpy.context.active_object
drop.name = "Drop"
drop.data.materials.append(material("Drop water", (0.55, 0.75, 0.9), 0.05, transmission=1.0))
bpy.ops.object.shade_smooth()
drop.shape_key_add(name="Basis")
squash = drop.shape_key_add(name="Squash")
stretch = drop.shape_key_add(name="Stretch")
for v, a, b in zip(drop.data.vertices, squash.data, stretch.data):
    p = v.co
    a.co = Vector((p.x * 1.35, p.y * 1.35, (p.z + 0.008) * 0.55 - 0.008))
    b.co = Vector((p.x * 0.8, p.y * 0.8, (p.z + 0.008) * 1.5 - 0.008))
for f, (ws, wt) in [(1, (0, 0)), (13, (1, 0)), (25, (0, 1)), (37, (0, 0)), (49, (1, 0)), (61, (0, 1)), (73, (0, 0)), (96, (0, 0))]:
    squash.value, stretch.value = ws, wt
    squash.keyframe_insert("value", frame=f)
    stretch.keyframe_insert("value", frame=f)
scene.frame_start, scene.frame_end = 1, 96
bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", export_yup=True, export_apply=False, export_animations=True,
                          export_skins=True, export_morph=True, export_cameras=False, export_lights=False,
                          export_animation_mode="ACTIONS")
print("WROTE", out)
