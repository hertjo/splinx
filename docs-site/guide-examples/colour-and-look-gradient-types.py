from splinx import draw as sx

WHEEL = ["#ff0000", "#00ff00", "#0000ff", "#ff0000"]
STOPS = ["#1f2a5c", "#3B5BDB", "#F08C00"]

with sx.doc("colour-and-look-gradient-types", 640, 200):
    # a colour wheel: a conic gradient mixed around the hue wheel, red to green to blue and back
    sx.circle(85, 85, 65, fill=sx.gradient(WHEEL, kind="conic", center=(85, 85), radius=65, method="hue-counterclockwise"),
              stroke=None)
    # a diamond gradient: nested squares from the centre
    sx.rect(175, 20, 130, 130, fill=sx.gradient(STOPS[::-1], kind="diamond"), stroke=None)
    # a radial gradient reflected four times: rings that run out and back
    sx.circle(400, 85, 65, fill=sx.gradient(STOPS, kind="radial", spread="reflect", repeats=4), stroke=None)
    # two stops, the hue turning clockwise between them: red through magenta and blue to cyan
    sx.rect(490, 20, 130, 130, radius=8, fill=sx.gradient(["#ff3b30", "#30d5ff"], angle=-90, method="hue-clockwise"),
            stroke=None)
    for x, label in [(85, "conic, hue mixing"), (240, "diamond"), (400, "radial, reflect ×4"), (555, "hue clockwise")]:
        sx.text(label, x, 182, 10, "#55536e", anchor="center")
