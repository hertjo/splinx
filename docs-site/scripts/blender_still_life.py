# The Import from Blender guide's example scene (docs-site/guide-examples/assets/still-life.glb).
# Builds a small Blender scene and exports it as glTF 2.0: blender -b --python blender_still_life.py -- still-life.glb
import sys, math, bpy

out = sys.argv[sys.argv.index("--") + 1]
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.fps = 30
scene.frame_start, scene.frame_end = 1, 90

def material(name, color, metallic=0.0, roughness=0.5, emission=None, transmission=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1.0)
    b.inputs["Metallic"].default_value = metallic
    b.inputs["Roughness"].default_value = roughness
    if transmission:
        b.inputs["Transmission Weight"].default_value = transmission
        b.inputs["IOR"].default_value = 1.45
    if emission:
        b.inputs["Emission Color"].default_value = (*emission, 1.0)
        b.inputs["Emission Strength"].default_value = 3.0
    return m

def assign(obj, mat):
    obj.data.materials.append(mat)

bpy.ops.mesh.primitive_plane_add(size=8, location=(0, 0, 0))
floor = bpy.context.object; floor.name = "Floor"
assign(floor, material("Paper", (0.85, 0.82, 0.76), roughness=0.9))

bpy.ops.mesh.primitive_cube_add(size=1, location=(-1.6, 0.4, 0.5))
cube = bpy.context.object; cube.name = "Cube"
assign(cube, material("Coral", (0.9, 0.3, 0.2), roughness=0.35))

bpy.ops.mesh.primitive_uv_sphere_add(radius=0.6, location=(0.2, -0.3, 0.6), segments=48, ring_count=24)
ball = bpy.context.object; ball.name = "Ball"
bpy.ops.object.shade_smooth()
assign(ball, material("Steel", (0.75, 0.76, 0.78), metallic=1.0, roughness=0.2))

bpy.ops.mesh.primitive_cylinder_add(radius=0.45, depth=1.2, location=(1.8, 0.6, 0.6), vertices=48)
glass = bpy.context.object; glass.name = "Glass"
bpy.ops.object.shade_smooth()
assign(glass, material("Glass", (0.85, 0.95, 1.0), roughness=0.05, transmission=1.0))

bpy.ops.mesh.primitive_torus_add(location=(0.0, 1.8, 0.25), major_radius=0.5, minor_radius=0.15)
ring = bpy.context.object; ring.name = "Lamp Ring"
bpy.ops.object.shade_smooth()
assign(ring, material("Glow", (1.0, 0.8, 0.4), emission=(1.0, 0.75, 0.35)))

bpy.ops.object.light_add(type='SUN', location=(3, -3, 6))
sun = bpy.context.object; sun.name = "Sun"
sun.data.energy = 3.0
sun.rotation_euler = (math.radians(45), 0, math.radians(35))

bpy.ops.object.camera_add(location=(6.5, -6.5, 4.6))
cam = bpy.context.object; cam.name = "Camera"
cam.data.lens = 40
direction = (0 - cam.location.x, 0 - cam.location.y, 0.4 - cam.location.z)
import mathutils
cam.rotation_euler = mathutils.Vector(direction).to_track_quat('-Z', 'Y').to_euler()
scene.camera = cam

# animation: the cube slides and turns, the ball bounces
for f, x, rz in [(1, -1.6, 0), (45, -0.9, 90), (90, -1.6, 180)]:
    cube.location.x = x; cube.rotation_euler.z = math.radians(rz)
    cube.keyframe_insert("location", index=0, frame=f); cube.keyframe_insert("rotation_euler", index=2, frame=f)
for f, z in [(1, 0.6), (15, 1.6), (30, 0.6), (45, 1.4), (60, 0.6), (75, 1.2), (90, 0.6)]:
    ball.location.z = z
    ball.keyframe_insert("location", index=2, frame=f)

bpy.ops.export_scene.gltf(filepath=out, export_format='GLB', export_yup=True, export_apply=True,
                          export_animations=True, export_cameras=True, export_lights=True, export_materials='EXPORT')
print("WROTE", out)
