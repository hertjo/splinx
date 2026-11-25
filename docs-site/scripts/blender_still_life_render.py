# Cycles renders of the still life (scripts/blender_still_life.py writes still-life.blend) through its camera.
#   blender -b still-life.blend --python render.py -- OUT_PATH WIDTH SAMPLES [FRAME_START FRAME_END]
# One frame: OUT_PATH is a .png. A range: OUT_PATH is a folder prefix (frames as PNG).
import sys

import bpy

args = sys.argv[sys.argv.index("--") + 1:]
out, width, samples = args[0], int(args[1]), int(args[2])
scene = bpy.context.scene
prefs = bpy.context.preferences.addons["cycles"].preferences
prefs.compute_device_type = "METAL"
prefs.get_devices()
for d in prefs.devices:
    d.use = True
scene.cycles.device = "GPU"
scene.cycles.samples = samples
scene.cycles.use_denoising = True
scene.cycles.max_bounces = 16
scene.cycles.transmission_bounces = 16
scene.cycles.glossy_bounces = 8
scene.cycles.caustics_reflective = False
scene.render.resolution_x = width
scene.render.resolution_y = width * 9 // 16
scene.render.resolution_percentage = 100
scene.render.image_settings.file_format = "PNG"
if len(args) > 4:
    scene.frame_start, scene.frame_end = int(args[3]), int(args[4])
    scene.render.filepath = out
    bpy.ops.render.render(animation=True)
else:
    scene.frame_set(int(args[3]) if len(args) > 3 else 1)
    scene.render.filepath = out
    bpy.ops.render.render(write_still=True)
