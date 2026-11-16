from splinx import draw as sx

COLS = ["#3B5BDB", "#E8590C", "#2B8A3E", "#F08C00", "#AE3EC9"]
ADJUST = [
    ("as drawn", None, {}),
    ("Hue/Saturation: hue +60", "adjust.hueSaturation", {"hue": 60}),
    ("Levels: gamma 1.8", "adjust.levels", {"gamma": 1.8}),
    ("Temperature +60", "adjust.temperatureTint", {"temperature": 60}),
    ("Shift to Color", "adjust.shiftToColor", {"color": "#0B7285", "amount": 70}),
]

with sx.doc("colour-and-look-colour-adjustments", 560, 300):
    s = sx.session()
    for row, (label, effect, params) in enumerate(ADJUST):
        y = 15 + 56 * row
        ids = [s.ex("shape.rectangle", x=200 + 70 * k, y=y, width=60, height=40, radius=6,
                    appearance={"fill": c, "stroke": None})["id"] for k, c in enumerate(COLS)]
        if effect:
            s.ex("effect.apply", ids=ids, effect=effect, params=params)   # live: the colours stay editable
        sx.text(label, 185, y + 24, 10, "#55536e", anchor="right")
