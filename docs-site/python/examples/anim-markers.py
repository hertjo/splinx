# Examples for splinx.anim.markers. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% set
from splinx import draw as sx
from splinx.anim import keys, markers

INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
with sx.doc("markers-set", 420, 170):
    ball = sx.circle(22, 30, 6, fill=INK, stroke=None)       # the ball, falling 100 pt (y down the page)
    keys.expression(ball, "y", "linear(since('drop'), 0, 0.6, 0, 100)")
    X, Y = (lambda t: 50 + 110 * t), (lambda v: 30 + 1.1 * v)
    sx.line(X(0), Y(100) + 8, X(3), Y(100) + 8, stroke=INK, width=0.8)
    for s_ in range(4):
        sx.text(f"{s_} s", X(s_), Y(100) + 24, 9, DIM, anchor="center")
    for at, col in ((1.0, BLUE), (2.0, ORANGE)):
        markers.set("drop", at)                              # move the marker: the fall moves with it
        pts = [(X(k / 40), Y(keys.value_at(ball, "y", k / 40))) for k in range(121)]
        sx.line(X(at), Y(0) - 12, X(at), Y(100) + 8, stroke=col, width=0.8, dash=[3, 2])
        sx.text(f"drop at {at:g} s", X(at) + 4, Y(0) - 14, 9, col)
        sx.poly(pts, stroke=col, width=1.6)

# %% remove
from splinx import draw as sx
from splinx.anim import markers

sx.session().ex("file.new", width=100, height=100)
markers.set("intro", 0.5)
markers.set("drop", 1.5)
print(markers.remove("intro"), markers.listing())       # 1 [{'t': 1.5, 'name': 'drop'}]

# %% listing
from splinx import draw as sx
from splinx.anim import markers

sx.session().ex("file.new", width=100, height=100)
markers.set("drop", 1.5)
markers.set("hold", 0.4, duration=1.0)
print(markers.listing())                                 # in time order

# %% from_narration
from splinx import draw as sx
from splinx.anim import markers

s = sx.session()
s.ex("file.new", width=100, height=100)
s.ex("narration.add", text="The agent calls a tool, then the agent answers.")
line = s.ex("narration.list")["lines"][0]["id"]
print(markers.from_narration(lengths={line: 3.6}))       # as if the line were said in 3.6 s
words = markers.listing(words=True)
INK, DIM, BLUE = "#16143C", "#6B6F86", "#3B5BDB"
with sx.doc("markers-from-narration", 560, 110):
    X = lambda t: 30 + 140 * t
    sx.line(X(0), 70, X(3.6), 70, stroke=INK, width=0.8)
    for s_ in range(4):
        sx.text(f"{s_} s", X(s_), 88, 9, DIM, anchor="center")
    for k, w in enumerate(words):
        col = BLUE if w["name"].lower() == "agent" else INK
        sx.line(X(w["t"]), 62, X(w["t"]), 70, stroke=col, width=1.2)
        sx.text(w["name"], X(w["t"]), 52 - 14 * (k % 2), 9, col)      # alternate rows: the labels never touch
    sx.text("marker('agent', 2)", X([w["t"] for w in words if w["name"] == "agent"][1]), 104, 9, BLUE)
