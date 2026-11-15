from splinx import draw as sx

# three anchors: a corner at each end, a smooth point in the middle (its handles on one line)
anchors = [
    {"x": 40, "y": 170, "out": [90, 40]},
    {"x": 220, "y": 110, "in": [160, 170], "out": [280, 50]},
    {"x": 400, "y": 150, "in": [360, 40]},
]

with sx.doc("drawing-pen-and-curves", 440, 210):
    s = sx.session()
    s.ex("path.create", anchors=anchors, appearance={"fill": None, "stroke": "#1f2a5c", "width": 2.5})
    for a in anchors:                      # the handles, drawn for the picture
        for h in ("in", "out"):
            if h in a:
                sx.line(a["x"], a["y"], *a[h], stroke="#E8590C", width=0.8)
                sx.dot(*a[h], r=3, col="#E8590C")
        sx.rect(a["x"] - 3.5, a["y"] - 3.5, 7, 7, fill="white", stroke="#1f2a5c", width=1.2)
    sx.text("corner", 40, 195, 10, "#55536e", anchor="center")
    sx.text("smooth", 230, 130, 10, "#55536e", anchor="left")
    sx.text("handle", 290, 44, 10, "#E8590C", anchor="left")
