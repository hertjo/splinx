from splinx import draw as sx

rows = [
    ([], "as typed"),
    (["frac"], "fractions"),
    (["smcp"], "small caps"),
]
with sx.doc("text-opentype-and-glyphs", 360, 110):
    s = sx.session()
    for i, (features, name) in enumerate(rows):
        y = 30 + 28 * i
        text = "1/2 of the sample" if features != ["smcp"] else "DNA and pH in Methods"
        t = s.queue("text.create", x=20, y=y, text=text, size=16, font="Source Sans 3")
        s.queue("text.setStyle", id=t.id, features=features)
        s.queue("text.create", x=230, y=y, text=name, size=9, color="#6B7080")
