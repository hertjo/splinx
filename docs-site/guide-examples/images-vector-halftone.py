from splinx import draw as sx

STOPS = [{"offset": 0, "color": "#13113A"}, {"offset": 1, "color": "#FFFFFF"}]
VARIANTS = [
    ("circle, 18 lpi, 45°", {"shape": "circle", "frequency": 18, "angle": 45}),
    ("line, 14 lpi, 0°", {"shape": "line", "frequency": 14, "angle": 0}),
    ("CMYK screens", {"mode": "cmyk", "frequency": 14}),
]

with sx.doc("images-vector-halftone", 520, 210):
    s = sx.session()
    for i, (label, params) in enumerate(VARIANTS):
        x = 25 + 170 * i
        disc = s.ex("shape.ellipse", x=x, y=20, width=140, height=140, appearance={"stroke": None})
        grad = STOPS if i < 2 else [{"offset": 0, "color": "#E8590C"}, {"offset": 1, "color": "#3B5BDB"}]
        s.ex("paint.setFill", ids=[disc["id"]], gradient={"kind": "radial", "stops": grad})
        s.ex("select.set", ids=[disc["id"]])
        s.ex("object.vectorHalftone", **params)      # the disc becomes dots sized by its tone
        sx.text(label, x + 70, 192, 10, "#55536e", anchor="center")
