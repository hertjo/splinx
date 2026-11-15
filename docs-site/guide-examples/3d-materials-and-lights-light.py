from splinx import draw as sx

with sx.doc("3d-materials-and-lights-light", 600, 170):
    # the same solid lit from four directions: light_angle turns the light round, light_height raises it
    for k, (angle, height) in enumerate([(130, 45), (45, 45), (130, 10), (270, 70)]):
        x = 30 + 145 * k
        sx.extrude(sx.rect(x, 30, 100, 100, radius=12, fill="#3B5BDB", stroke=None), depth=30, bevel="round",
                   turn=(-18, 24, 0), light_angle=angle, light_height=height, lights="standard")
        sx.text(f"angle {angle}°, height {height}°", x + 50, 160, 11, "#16143C", anchor="center")
