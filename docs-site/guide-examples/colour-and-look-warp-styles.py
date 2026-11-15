from splinx import draw as sx

STYLES = ["arc", "arcLower", "arcUpper", "arch", "bulge", "shellLower", "shellUpper", "flag",
          "wave", "fish", "rise", "fisheye", "inflate", "squeeze", "twist"]

with sx.doc("colour-and-look-warp-styles", 640, 340):
    s = sx.session()
    for i, style in enumerate(STYLES):
        col, row = i % 5, i // 5
        x, y = 45 + 116 * col, 25 + 105 * row
        r = s.ex("shape.rectangle", x=x, y=y, width=90, height=56, appearance={"fill": "#3B5BDB", "stroke": None})
        for _ in range(2):
            s.ex("object.path.addAnchorPoints", ids=[r["id"]])      # more points: the warp bends smoothly
        s.ex("effect.apply", ids=[r["id"]], effect=f"warp.{style}", params={"bend": 40})
        sx.text(style, x + 45, y + 88, 9, "#55536e", anchor="center")
