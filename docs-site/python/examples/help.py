# Examples for splinx.help. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% help
import contextlib
import io
from splinx import draw as sx

with contextlib.redirect_stdout(io.StringIO()):         # sx.help prints the text and returns it
    sheet = sx.help()
    one = sx.help("circle")
heads = [l for l in sheet.splitlines() if l and l == l.upper() and not l.startswith(" ")][:10]
with sx.doc("help-help", 360, 220):
    sx.text("sx.help(): the API on one screen, in sections", 20, 25, 10, weight="semibold")
    for i, h in enumerate(heads):
        sx.text(h.split("  ")[0], 30, 45 + 14 * i, 8, color="#3B5BDB")
    sx.text('sx.help("circle"):', 180, 45, 9, weight="semibold")
    sx.text(one.splitlines()[0], 180, 62, 8, maxw=170)

# %% resolve
import inspect
from splinx import draw as sx
from splinx.help import resolve

topics = ["sx.Plot.heat", "sm.domain_color", "nice_ticks"]
with sx.doc("help-resolve", 360, 40 + 34 * len(topics)):
    for i, t in enumerate(topics):
        obj = resolve(t)                                # found wherever it lives
        sx.text(t, 20, 30 + 34 * i, 11, weight="semibold")
        sx.text(f"{obj.__module__}.{obj.__qualname__}", 30, 46 + 34 * i, 8, color="#6C6A8E", maxw=320)

# %% HelpMiss
from splinx import draw as sx
from splinx.help import HelpMiss, resolve

try:
    resolve("sx.Plot.heatmap")                          # a misspelt topic
except HelpMiss as e:
    miss = e
with sx.doc("help-help-miss", 360, 110):
    sx.rect(10, 15, 340, 80, radius=6, fill="#FDF3E7", stroke="#E8862A", width=0.8)
    sx.text(str(miss), 22, 38, 9, maxw=316)
    sx.text(f"stopped at {miss.at}, missing {miss.missing!r}", 22, 60, 8, color="#6C6A8E")
    sx.text(f"{len(miss.names)} names there", 22, 78, 8, color="#6C6A8E")

# %% packs_with
from splinx import draw as sx
from splinx.help import packs_with

names = ["Graph", "molecule", "sinkhorn", "NumberLine"]
with sx.doc("help-packs-with", 320, 30 + 24 * len(names)):
    for i, n in enumerate(names):
        sx.text(n, 20, 30 + 24 * i, 11, weight="semibold")
        sx.text(", ".join(packs_with(n)) or "(only on sx)", 130, 30 + 24 * i, 10, color="#3B5BDB")
