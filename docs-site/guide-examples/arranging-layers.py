from splinx import draw as sx

with sx.doc("arranging-layers", 420, 200):
    s = sx.session()
    # stripes on the first layer, clipped by a circle drawn on top of them
    ids = [s.ex("shape.rectangle", x=40 + 16 * i, y=20, width=9, height=160,
                appearance={"fill": "#3B5BDB" if i % 2 else "#E8590C", "stroke": None})["id"] for i in range(10)]
    disc = s.ex("shape.ellipse", x=40, y=20, width=160, height=160)
    s.ex("select.set", ids=ids + [disc["id"]])
    s.ex("object.clippingMask.make")              # the topmost object (the disc) clips the others
    # labels on a layer of their own, above the art
    s.ex("layer.new", name="Labels")             # new art now goes on this layer
    sx.text("stripes clipped to the disc", 225, 104, 11, "#1f2a5c")
