# Examples for splinx.client. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Session
from splinx import draw as sx
from splinx.client import Session

with Session() as s:                                    # a headless engine of its own, no window
    sx.use(s)
    with sx.doc("client-session", 320, 140):
        for i in range(5):
            s.queue("shape.ellipse", x=20 + 58 * i, y=30, width=50, height=50,      # raw engine commands, batched
                    appearance={"fill": "#3B5BDB", "stroke": None, "opacity": 100 - 18 * i})
        s.flush()                                       # one batch request for all five
        docs = s.ex("document.list")                    # a request answered now
        sx.text(f"{s.kind} engine, {len(docs)} open document, {s.requests} round trips so far", 160, 115, 9,
                anchor="center", color="#6C6A8E")

# %% Pending
from splinx import draw as sx

with sx.doc("client-pending", 320, 130):
    h = sx.rect(20, 25, 80, 60, fill="#DDEFFA", stroke="#3B5BDB")    # a Pending: queued, not sent yet
    queued = repr(h)
    sx.opacity(h, 50)                                   # changed for free while it waits
    oid = h.id                                          # asking for its id sends the queue
    sx.text(f"before: {queued}", 115, 45, 9)
    sx.text(f"after h.id: {h!r}", 115, 65, 9)
    sx.text(f"object id {oid}", 115, 85, 9, color="#6C6A8E")

# %% SplinxError
from splinx import draw as sx
from splinx.client import SplinxError

with sx.doc("client-splinx-error", 340, 110):
    try:
        sx.session().ex("shape.nosuchshape", x=0)       # a command the engine doesn't have
        msg = "no error"
    except SplinxError as e:
        msg = str(e)
    sx.rect(10, 20, 320, 70, radius=6, fill="#FDECEA", stroke="#C0392B", width=0.8)
    sx.text("SplinxError", 22, 42, 11, color="#C0392B", weight="semibold")
    sx.text(msg.split(" {")[0] + " failed:", 22, 62, 9)
    sx.text(msg.rsplit(": ", 1)[-1], 22, 78, 9, color="#6C6A8E", maxw=296)

# %% find_cli
import os
from splinx import draw as sx
from splinx.client import find_cli

cli = find_cli()                                        # $SPLINX_CLI, the PATH, or the repository's build
with sx.doc("client-find-cli", 360, 90):
    sx.text("the engine binary drawing this figure", 20, 35, 10, color="#6C6A8E")
    sx.text(os.path.basename(cli), 20, 60, 14, weight="semibold")

# %% source_of
from splinx import draw as sx
from splinx import client

with sx.doc("client-source-of", 340, 130):
    here = client.source()                              # the line that would be recorded now
    with client.source_of({"file": "figure.py", "line": 12}):
        sx.circle(60, 60, 30, fill="#3B5BDB", stroke=None)   # recorded as drawn by figure.py:12
    sx.text("objects made inside source_of(...) record", 110, 50, 9)
    sx.text("the given line as where they came from", 110, 66, 9)
    sx.text(f"(without it: {here['file']}:{here['line']})" if here else "(recorded only when drawing in the app)", 110, 90, 8,
            color="#6C6A8E", maxw=220)
