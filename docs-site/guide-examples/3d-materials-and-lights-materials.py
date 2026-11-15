from splinx import draw as sx

materials = ["plastic", "matte", "metal", "glass", "jelly", "water"]
colours = ["#3B5BDB", "#E8862A", "#C9CCDA", "#EAF2F8", "#E64980", "#4DABF7"]

with sx.doc("3d-materials-and-lights-materials", 600, 150):
    for k, (m, c) in enumerate(zip(materials, colours)):
        x = 50 + 100 * k
        # a ball: a half circle revolved about its left edge
        sx.inflate(sx.circle(x, 62, 36, fill=c, stroke=None), depth=36, material=m,
                   lights="studio", turn=(-10, 0, 0))
        sx.text(m, x, 136, 12, "#16143C", anchor="center")
