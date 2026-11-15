from splinx import draw as sx

EFFECTS = [
    ("Drop Shadow", "stylize.dropShadow", {"x": 5, "y": 5, "blur": 6, "opacity": 60}),
    ("Outer Glow", "stylize.outerGlow", {"blur": 10, "color": "#F08C00", "opacity": 90}),
    ("Gaussian Blur", "blur.gaussian", {"radius": 6}),
    ("Roughen", "distort.roughen", {"size": 4, "detail": 12}),
]

with sx.doc("colour-and-look-effects", 520, 150):
    s = sx.session()
    for i, (label, effect, params) in enumerate(EFFECTS):
        x = 25 + 125 * i
        r = s.ex("shape.rectangle", x=x, y=25, width=90, height=70, radius=10, appearance={"fill": "#3B5BDB", "stroke": None})
        s.ex("effect.apply", ids=[r["id"]], effect=effect, params=params)   # a live effect: the path is unchanged
        sx.text(label, x + 45, 135, 10, "#55536e", anchor="center")
