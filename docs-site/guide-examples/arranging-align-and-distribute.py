from splinx import draw as sx

COLS = ["#3B5BDB", "#E8590C", "#2B8A3E", "#AE3EC9"]
SIZES = [(60, 40), (36, 70), (50, 50), (70, 30)]

with sx.doc("arranging-align-and-distribute", 460, 220):
    s = sx.session()
    rows = []
    for row, y0 in enumerate([20, 120]):
        ids = []
        for i, ((w, h), c) in enumerate(zip(SIZES, COLS)):
            x = [20, 120, 200, 330][i] + 15 * ((i * 7) % 3)
            y = y0 + [0, 22, 8, 40][i]
            ids.append(s.ex("shape.rectangle", x=x, y=y, width=w, height=h, appearance={"fill": c, "stroke": None})["id"])
        rows.append(ids)
    # the second row: centred vertically and spaced 30 pt apart
    s.ex("select.set", ids=rows[1])
    s.ex("object.align", vertical="center", to="selection")
    s.ex("object.distributeSpacing", axis="horizontal", spacing=30)
    sx.text("as drawn", 450, 15, 9, "#55536e", anchor="right")
    sx.text("aligned to the vertical centre, 30 pt apart", 450, 212, 9, "#55536e", anchor="right")
