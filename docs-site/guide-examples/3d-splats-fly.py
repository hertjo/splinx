from splinx import draw as sx

# A cluster fly (Pollenia) captured as 25,627 Gaussian splats by Dany Bittel
# (www.danybittel.ch), CC BY 4.0, placed as a live splat scene and seen from three cameras.
views = [(0, 10), (90, 10), (45, 60)]

with sx.doc("3d-splats-fly", 720, 260):
    for k, (azimuth, elevation) in enumerate(views):
        camera = {"azimuth": azimuth, "elevation": elevation, "distance": 0.38}
        sx.splat_scene("cluster-fly.ply", 15 + 235 * k, 10, 220, 210, camera=camera, crop="none")
        label = f"azimuth {azimuth}°, elevation {elevation}°"
        sx.text(label, 125 + 235 * k, 245, 11, "#16143C", anchor="center")
