from splinx import draw as sx

# one figure, one artboard per panel: panels (a) and (b) export as separate pages or files
with sx.doc("arranging-artboards", 300, 200):
    s = sx.session()
    s.ex("artboard.setProps", index=0, name="Panel a")
    s.ex("artboard.new", x=330, y=0, width=300, height=200, name="Panel b")
    s.ex("guide.add", vertical=False, pos=100)                       # a ruler guide through both panels
    s.ex("shape.ellipse", x=100, y=50, width=100, height=100, appearance={"fill": "#3B5BDB", "stroke": None})
    s.ex("shape.rectangle", x=430, y=50, width=100, height=100, appearance={"fill": "#E8590C", "stroke": None})
    sx.text("(a)", 16, 30, 14, "#1f2a5c")
    print(s.ex("document.inspect")["artboards"])
