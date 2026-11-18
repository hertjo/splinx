# Examples for splinx.check. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% report
from splinx import draw as sx
from splinx import check

with sx.doc("check-report", 340, 170):
    sx.text("too close", 20, 40, 14)
    sx.text("to read", 70, 44, 14)
    sx.text("tiny", 250, 40, 3)
    sx.text("off the edge", 290, 70, 12)
    msgs = check.report(min_pt=4.5)              # geometry tests on what was drawn, no rendering
    # lint-ok: the clashes above are drawn on purpose, to show the report listing them
    sx.text("check.report() finds:", 20, 86, 8, color="#6C6A8E")
    for i, m in enumerate(msgs):
        sx.text(m.split(" (")[0], 20, 100 + 15 * i, 8, color="#C0392B", maxw=310)

# %% Item
from splinx import draw as sx
from splinx.check import Item, add, begin, report

begin(200, 100)                                  # check boxes without drawing anything
add(Item("text", (20, 20, 90, 34), label="first", size=10))
add(Item("text", (70, 28, 140, 42), label="second", size=10))
msgs = report()
with sx.doc("check-item", 320, 130):
    sx.rect(10, 10, 200, 100, fill=None, stroke="#9AA0B5", dash=[3, 3])
    sx.rect(30, 30, 70, 14, fill="#3B5BDB", stroke=None, opacity=40)
    sx.rect(80, 38, 70, 14, fill="#E8862A", stroke=None, opacity=40)
    sx.text(msgs[0].split(" (")[0], 10, 124, 8, color="#C0392B", maxw=300)

# %% begin
from splinx import draw as sx
from splinx import check

check.begin(100, 60)                             # a new 100 × 60 record (sx.doc calls it for you)
check.add(check.Item("text", (70, 20, 130, 32), label="wide label", size=9))
msgs = check.report()
with sx.doc("check-begin", 320, 110):
    sx.rect(20, 20, 100, 60, fill="#F5F5FA", stroke="#9AA0B5")
    sx.rect(90, 40, 60, 12, fill="#E8862A", stroke=None, opacity=50)
    sx.text(msgs[0].split(" (")[0], 20, 100, 9, color="#C0392B")

# %% items
from splinx import draw as sx
from splinx import check

with sx.doc("check-items", 320, 150):
    sx.circle(60, 60, 30, fill="#DDEFFA", stroke="#3B5BDB")
    sx.line(110, 30, 200, 90, color="#16143C")
    sx.tex(r"$x^2$", 225, 65, 16)
    recorded = check.items()                     # what was recorded: kind and box
    kinds = ", ".join(it.kind for it in recorded)
    for it in recorded:
        x0, y0, x1, y1 = it.box
        sx.rect(x0, y0, x1 - x0, y1 - y0, fill=None, stroke="#E8862A", width=0.6, dash=[2, 2])
    sx.text(f"recorded: {kinds}", 20, 130, 9, color="#6C6A8E")

# %% advise
from splinx import draw as sx
from splinx import check

with sx.doc("check-advise", 320, 100):
    sx.tex(r"$x + y$", 40, 40, 16)
    check.advise("morph: the two equations share no parts; a cross-fade may read better")
    msgs = check.report()                        # advice comes first in the report
    sx.text(msgs[0], 20, 75, 8, color="#C0392B", maxw=290)

# %% engine_issues
from splinx import draw as sx
from splinx import check

with sx.doc("check-engine-issues", 320, 130):
    s = sx.session()
    s.ex("text.create", x=20, y=50, text="on the line", size=14)
    s.ex("path.create", anchors=[{"x": 10, "y": 45}, {"x": 300, "y": 45}],
         appearance={"fill": None, "stroke": "#3B5BDB", "width": 1})
    issues = check.engine_issues()               # the engine's check of the active document, as data
    # lint-ok: the line runs through the label on purpose, to show the check reporting it
    for i, issue in enumerate(issues):
        sx.text(f"{issue['kind']}: ids {issue['ids']}", 20, 90 + 15 * i, 9, color="#C0392B")

# %% format_issue
from splinx import draw as sx
from splinx import check

msg = check.format_issue({"kind": "crossed", "message": "text 'x' is crossed by a line", "lines": [12, 15]})
with sx.doc("check-format-issue", 320, 60):
    sx.text(msg, 20, 34, 9, color="#C0392B", maxw=290)  # the words sx.check() prints
