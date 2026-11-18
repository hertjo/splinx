from splinx import draw as sx
from splinx import variables as var

# One card design, three data sets. The title and the value are text variables, the "new" badge a visibility
# variable. Each data set is applied in turn and a copy of the card kept, to show the three versions side by side;
# a batch export (var.batch) would write them as three files instead.
SETS = [
    {"dataset": "control", "title": "Control", "value": "1.00 ± 0.04", "#new": False},
    {"dataset": "drug-a", "title": "Drug A", "value": "0.62 ± 0.05", "#new": False},
    {"dataset": "drug-b", "title": "Drug B", "value": "0.31 ± 0.03", "#new": True},
]

with sx.doc("files-and-export-variables", 620, 150):
    s = sx.session()
    frame = sx.rect(10, 10, 180, 130, radius=10, fill="#F4F5FA", stroke="#C9CCDA", width=1)
    title = s.ex("text.create", x=26, y=46, text="Title", size=18, font="Source Sans 3", style="Semibold")["id"]
    value = s.ex("text.create", x=26, y=100, text="0.00", size=24, color="#3B5BDB")["id"]
    label = s.ex("text.create", x=26, y=122, text="relative growth", size=10, color="#6B6F86")["id"]
    badge = sx.rect(132, 26, 44, 20, radius=10, fill="#E8590C", stroke=None)
    new = s.ex("text.create", x=142, y=40, text="new", size=10, color="#FFFFFF")["id"]
    s.ex("select.set", ids=[badge.id, new])
    pill = s.ex("object.group")["id"]                        # the badge: one object to show or hide
    var.bind(title, "title")
    var.bind(value, "value")
    var.bind(pill, "new")                                    # a group: a visibility variable
    var.data_sets(SETS)                                      # "#new": the column is a visibility variable
    card = [frame.id, title, value, label, pill]
    for k in (1, 2):
        var.apply(k)
        s.ex("select.set", ids=card)
        s.ex("edit.duplicate", dx=205 * k, dy=0)
    var.apply(0)
