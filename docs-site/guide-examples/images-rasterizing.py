from splinx import draw as sx

# The same small diagram rasterized at three resolutions, then shown at the same size.
with sx.doc("images-rasterizing", 520, 200):
    s = sx.session()
    for i, ppi in enumerate([24, 72, 300]):
        x = 30 + 165 * i
        ring = sx.circle(x + 70, 80, 55, fill="#DDE6FF", stroke="#3B5BDB", width=2)
        dot = sx.circle(x + 70, 72, 15, fill="#E8590C", stroke=None)
        label = s.ex("text.create", x=x + 59, y=116, size=11, color="#16143C", text="cell")
        s.ex("select.set", ids=[ring.id, dot.id, label["id"]])
        s.ex("object.rasterize", ppi=ppi, background="white", addAround=4)   # Object › Rasterize…
        sx.text(f"{ppi} ppi", x + 70, 170, 11, "#55536e", anchor="center")
    s.ex("select.none")
