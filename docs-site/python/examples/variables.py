# Examples for splinx.variables. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% bind
from splinx import draw as sx
from splinx import variables as var

with sx.doc("variables-bind", 300, 90):
    title = sx.session().ex("text.create", x=20, y=50, text="Sample A", size=24)["id"]
    var.bind(title, "title")                               # a text variable, bound to the title
    print(var.listing()["variables"])

# %% data_sets  [no picture]
from splinx import draw as sx
from splinx import variables as var

with sx.doc("variables-data-sets", 300, 90):
    title = sx.session().ex("text.create", x=20, y=50, text="Sample", size=24)["id"]
    var.bind(title, "title")
    print(var.data_sets([{"dataset": "a", "title": "Sample A"}, {"dataset": "b", "title": "Sample B"}]))

# %% apply
from splinx import draw as sx
from splinx import variables as var

with sx.doc("variables-apply", 300, 90):
    title = sx.session().ex("text.create", x=20, y=50, text="Sample", size=24)["id"]
    var.bind(title, "title")
    var.data_sets("dataset,title\na,Sample A\nb,Sample B\n")
    var.apply("b")                                         # the figure now says "Sample B"

# %% batch
import tempfile

from splinx import draw as sx
from splinx import variables as var

with sx.doc("variables-batch", 300, 90):
    title = sx.session().ex("text.create", x=20, y=50, text="Sample", size=24)["id"]
    var.bind(title, "title")
    var.data_sets([{"dataset": f"sample-{k}", "title": f"Sample {k}"} for k in "ABC"])
    files = var.batch(tempfile.mkdtemp(), format="svg")    # sample-A.svg, sample-B.svg, sample-C.svg
    print([f.rsplit("/", 1)[-1] for f in files])

# %% listing  [no picture]
from splinx import draw as sx
from splinx import variables as var

with sx.doc("variables-listing", 300, 90):
    badge = sx.circle(250, 45, 20, fill="#E8590C")
    var.bind(badge, "highlight")                           # a visibility variable: a shape shows or not
    var.data_sets([{"dataset": "on", "highlight": True}, {"dataset": "off", "highlight": False}])
    print(var.listing())
