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

# %% sound
import os
import tempfile

import numpy as np
from splinx import draw as sx
from splinx.anim import frames, keys, markers

s = sx.session()
s.ex("file.new", width=100, height=100)
keys.settings(duration=5.5)
s.ex("narration.add", text="The agent calls a tool, then the agent answers.")
line = s.ex("narration.list")["lines"][0]["id"]
markers.from_narration(lengths={line: 3.6})
print(markers.sound("whoosh", at="tool", offset=-0.2))     # starts 0.2 s before "tool" is said
tmp = tempfile.mkdtemp()
takes = []
for secs in (3.6, 5.0):                                     # the line re-voiced, slower: the words move, the whoosh too
    markers.from_narration(lengths={line: secs})
    frames.soundtrack(os.path.join(tmp, "s.wav"))
    raw = open(os.path.join(tmp, "s.wav"), "rb").read()
    x = np.frombuffer(raw[raw.index(b"data") + 8:], "<f4")[::2]
    takes.append((secs, markers.listing(words=True), np.argmax(np.abs(x) > 0) / 48_000))

INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
with sx.doc("markers-sound", 600, 180):
    X = lambda t: 70 + 95 * t
    for r, (secs, words, start) in enumerate(takes):
        y = 50 + 70 * r
        sx.text(f"said in {secs:g} s", 60, y, 9, DIM, anchor="right")
        sx.line(X(0), y, X(5.5), y, stroke="#D9D7E2", width=0.8)
        for w in words:
            col = BLUE if w["name"] == "tool" else INK
            sx.line(X(w["t"]), y - 6, X(w["t"]), y, stroke=col, width=1.2)
        sx.text("tool", X(next(w["t"] for w in words if w["name"] == "tool")), y - 10, 9, BLUE, anchor="center")
        sx.rect(X(start), y + 6, 95 * 0.9, 10, fill=ORANGE, stroke=None, opacity=70)
        sx.text(f"whoosh at {start:.2f} s", X(start) + 95 * 0.9 + 6, y + 14, 9, ORANGE)
    for s_ in range(6):
        sx.text(f"{s_} s", X(s_), 170, 9, DIM, anchor="center")

# %% move_word
from splinx import draw as sx
from splinx.anim import markers

s = sx.session()
s.ex("file.new", width=100, height=100)
s.ex("narration.add", text="The agent calls a tool.")
line = s.ex("narration.list")["lines"][0]["id"]
markers.from_narration({line: 2.3})
r = markers.move_word("tool", by=0.25)                    # the recording says it a quarter second later
print(round(r["t"], 2), round(r["shift"], 2), r["moved"])   # where it is now, how far it moved, how many words

# %% at
from splinx import draw as sx
from splinx.anim import keys, markers

s = sx.session()
s.ex("file.new", width=100, height=100)
keys.settings(duration=3)
label = s.ex("text.create", x=10, y=50, text="tool", size=12)["id"]
markers.set("tool", 1.0)
print(keys.span(label, start=markers.at("tool", offset=-0.2)))   # the label comes in 0.2 s before the marker
rows = []
for t in (1.0, 2.0):                                     # the marker moved: the label's in point moves with it
    markers.set("tool", t)
    rows.append((t, keys.span(label)["spans"][0]["in"]))
print(rows)

INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
with sx.doc("markers-at", 440, 150):
    X = lambda t: 80 + 110 * t
    for r, ((t, start), col) in enumerate(zip(rows, (BLUE, ORANGE))):
        y = 40 + 50 * r
        sx.text(f"marker at {t:g} s", X(t), y - 14, 9, col, anchor="center")
        sx.rect(X(start), y - 5, X(3) - X(start), 10, fill=col, stroke=None, opacity=35)
        sx.line(X(t), y - 10, X(t), y + 10, stroke=col, width=1.2)
        sx.text(f"label in at {start:.1f} s", X(start) - 6, y + 4, 9, col, anchor="right")
    sx.line(X(0), 122, X(3), 122, stroke=INK, width=0.8)
    for s_ in range(4):
        sx.text(f"{s_} s", X(s_), 140, 9, DIM, anchor="center")
