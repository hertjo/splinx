from splinx import draw as sx

steps = ["Raw reads", "Quality filter", "Alignment", "Variant calls", "Coverage map"]

with sx.doc("science-figures-diagrams", 460, 150):
    s = sx.session()
    boxes = {}
    for name in steps:
        box = sx.rect(20, 20, 84, 34, radius=6, fill="#EEF2FD", stroke="#3B5BDB", width=0.8)
        label = s.queue("text.create", x=28, y=41, text=name, size=10)
        s.queue("select.set", ids=[box.id, label.id])
        boxes[name] = s.queue("object.group").id       # box and label move as one
    sx.connect(boxes["Raw reads"], boxes["Quality filter"])
    sx.connect(boxes["Quality filter"], boxes["Alignment"])
    sx.connect(boxes["Alignment"], boxes["Variant calls"], route="elbow")
    sx.connect(boxes["Alignment"], boxes["Coverage map"], route="elbow", dash=[3, 2])
    sx.layout(kind="layered", direction="right", gap=24, layer_gap=32)   # the connectors follow
    s.queue("select.none")
