from splinx import draw as sx

QUOTE = ("“A plotted line is a claim.” Every axis, tick and label should help a reader test it: "
         "T-shaped error bars, 95 % intervals, and the raw points too.")

with sx.doc("text-optical-margin", 520, 190):
    s = sx.session()
    for x, on, title in ((20, False, "off"), (280, True, "Optical Margin Alignment")):
        # the frame's edges, drawn so the hang shows
        sx.line((x, 34), (x, 176), stroke="#6B6F86", width=0.6, dash=[2, 2])
        sx.line((x + 220, 34), (x + 220, 176), stroke="#6B6F86", width=0.6, dash=[2, 2])
        sx.text(title, x, 22, 10, "#6B6F86")
        t = s.ex("text.create", x=x, y=40, size=13, area={"width": 220, "height": 136}, text=QUOTE)["id"]
        s.ex("text.setFormat", id=t, opticalMargin=on)
