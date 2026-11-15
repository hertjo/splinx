from splinx import draw as sx

csv = """,Control,Treated
0 h,1.0,1.0
24 h,1.8,1.3
48 h,3.1,1.9
72 h,4.6,2.4"""

with sx.doc("science-figures-plots", 440, 200):
    s = sx.session()
    # an editable graph object: its data and type can change later (Object > Graph)
    g = s.queue("graph.create", type="column", x=30, y=20, width=150, height=150, csv=csv)
    s.queue("graph.setType", id=g.id, legend=True, ticks=5)
    # the same data as a line graph
    s.queue("graph.create", type="line", x=280, y=20, width=150, height=150, csv=csv)
