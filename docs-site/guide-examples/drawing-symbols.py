from splinx import draw as sx

with sx.doc("drawing-symbols", 500, 170):
    s = sx.session()
    # the art for two symbols: a cell, and a cell dividing
    a = s.ex("shape.ellipse", x=20, y=20, width=36, height=36, appearance={"fill": "#A5D8FF", "stroke": "#1f2a5c", "width": 1.2})
    b = s.ex("shape.ellipse", x=31, y=31, width=14, height=14, appearance={"fill": "#3B5BDB", "stroke": None})
    cell = s.ex("symbol.new", ids=[a["id"], b["id"]], name="Cell")
    c = s.ex("shape.ellipse", x=20, y=100, width=46, height=30, appearance={"fill": "#FFD8A8", "stroke": "#1f2a5c", "width": 1.2})
    d = s.ex("shape.ellipse", x=26, y=108, width=13, height=13, appearance={"fill": "#E8590C", "stroke": None})
    e = s.ex("shape.ellipse", x=47, y=108, width=13, height=13, appearance={"fill": "#E8590C", "stroke": None})
    s.ex("symbol.new", ids=[c["id"], d["id"], e["id"]], name="Dividing")
    # instances: each one refers to the symbol's art, placed by its centre
    ids = [s.ex("symbol.place", name="Cell", x=130 + 46 * i, y=75)["id"] for i in range(8)]
    # swap two of them for the other symbol
    s.ex("symbol.replace", name="Dividing", ids=[ids[2], ids[5]])
    # symbol.new left an instance where the art was, so those count too
    used = {x["name"]: x["instances"] for x in s.ex("symbol.list")["symbols"]}
    sx.text("from the art", 43, 158, 10, "#55536e", anchor="center")
    sx.text(f"instances: Cell × {used['Cell']}, Dividing × {used['Dividing']}", 291, 158, 10, "#55536e", anchor="center")
