from splinx import draw as sx

BASE = "#3B5BDB"
RULES = ["complementary", "analogous", "triad", "splitComplementary", "shades"]

with sx.doc("colour-and-look-swatches-and-themes", 470, 230):
    s = sx.session()
    for row, rule in enumerate(RULES):
        colors = s.ex("color.harmony", color=BASE, rule=rule)["colors"]
        y = 15 + 42 * row
        for i, c in enumerate(colors):
            s.ex("shape.rectangle", x=150 + 50 * i, y=y, width=44, height=30, radius=3,
                 appearance={"fill": c, "stroke": None})
        sx.text(rule, 20, y + 19, 10, "#1f2a5c")
    # keep one theme as a group of global swatches in the document
    s.ex("swatch.newGroup", name="Figure palette", colors=s.ex("color.harmony", color=BASE, rule="triad")["colors"])
    print([w["name"] for w in s.ex("swatch.list", group="Figure palette")["swatches"]])
