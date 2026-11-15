from splinx import draw as sx

with sx.doc("text-styles", 360, 140):
    s = sx.session()
    titles, notes = [], []
    for i, x in enumerate((20, 190)):
        titles.append(s.queue("text.create", x=x, y=34, text=f"({'ab'[i]}) Condition {i + 1}", size=9).id)
        notes.append(s.queue("text.create", x=x, y=50, text="n = 3 replicates, 72 h", size=9).id)
    # style one title by hand, then keep its look as a character style
    s.queue("text.setStyle", id=titles[0], size=13, fill="#1F3A93")
    s.queue("select.set", ids=[titles[0]])
    s.queue("charStyle.new", name="Panel title")
    s.queue("charStyle.apply", name="Panel title", ids=titles)
    # restyle the first title and redefine the style from it: every title follows
    s.queue("text.setStyle", id=titles[0], fill="#C2410C")
    s.queue("charStyle.redefine", name="Panel title", id=titles[0])
    # a paragraph style: centred, for the footnote
    foot = s.queue("text.create", x=20, y=96, size=8, area={"width": 320, "height": 30},
                   text="Values are means of three replicates; error bars show one standard deviation.").id
    s.queue("text.setStyle", id=foot, justify="center", fill="#555B6E")
    s.queue("select.set", ids=[foot])
    s.queue("paraStyle.new", name="Footnote")
    s.queue("select.none")
