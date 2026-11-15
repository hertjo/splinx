from splinx import draw as sx

with sx.doc("text-type", 360, 170):
    s = sx.session()
    # point type: one line, it grows as you type
    s.queue("text.create", x=20, y=34, text="Figure 2", size=18, font="Source Sans 3", style="Semibold")
    # area type: wraps inside a 200 by 60 pt frame
    s.queue("text.create", x=20, y=46, size=9, area={"width": 200, "height": 60},
            text="Growth of E. coli at 37 °C over 72 h. Each curve is the mean of three "
                 "replicates; shading shows one standard deviation.")
    # type on a path: the text follows an arc
    arc = sx.arc(285, 150, 55, 160, 20)
    s.queue("text.createInPath", path=arc.id, mode="onPath", text="optical density", size=10)
    # tracking and leading on a whole object
    t = s.queue("text.create", x=20, y=140, text="CONTROL", size=9)
    s.queue("text.setStyle", id=t.id, tracking=200, fill="#3B5BDB")
