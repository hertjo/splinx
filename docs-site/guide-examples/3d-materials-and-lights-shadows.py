from splinx import draw as sx

with sx.doc("3d-materials-and-lights-shadows", 560, 240):
    # behind: on the wall 30 points behind the star
    star = sx.star(140, 100, 62, 5, fill="#E8590C")
    sx.extrude(star, depth=24, turn=(-14, 22, 0), shadow=True, shadow_distance=30, light_softness=0)
    # below: on the floor 6 points under a revolved vase, lit from the upper right
    vase = [(0, 0), (22, 0), (30, 40), (44, 90), (34, 130), (0, 130)]
    sx.revolve(vase, x=390, y=30, fill="#3B5BDB", turn=(-16, 0, 0), shadow=True, shadow_position="below",
               shadow_distance=6, light_softness=0, light_angle=60, light_height=50)
