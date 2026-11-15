# Examples for splinx.deck.offline: a built web deck as one self-contained HTML file.

# %% cache_dir
import os
from splinx import draw as sx
from splinx.deck.offline import cache_dir

# where re-encoded videos are kept between builds; SPLINX_CACHE moves it
default = cache_dir()
os.environ["SPLINX_CACHE"] = "/tmp/my-cache"
moved = cache_dir()
with sx.doc("deck-offline-cache-dir", 460, 90):
    sx.text("cache_dir()", 20, 30, 10, weight="bold")
    sx.text(default.replace(os.path.expanduser("~"), "~"), 130, 30, 10, color="#3B3950")
    sx.text("SPLINX_CACHE=/tmp/my-cache", 20, 60, 10, weight="bold")
    sx.text(moved, 200, 60, 10, color="#3B3950")

# %% offline_html
import json
import os
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.deck.offline import offline_html

sx.deck.new("talk", title="Markov chains", presenter="A. Author", palette="navy", handout=False,
            slides=[{"title": "Stationary laws", "body": ["pi P = pi", "reached from any start when the chain mixes"]}])
web = sx.deck.build("talk", only="web", offline=False, quiet=True)["web"]

# the web deck in one file, here in a dark viewer: the slides stay vector, embedded and compressed
html = offline_html(web, "markov.html", palette=sx.deck.palette("slate"), quiet=True)
pages = json.load(open(os.path.join(web, "manifest.json")))["pages"]
with sx.doc("deck-offline-offline-html", 520, 180):
    sx.image(np.asarray(Image.open(os.path.join(web, "cover.png")).convert("RGB")), 20, 20, 250, 141, smooth=True)
    sx.rect(20, 20, 250, 141, stroke="#D9D6E0", width=0.6)
    sx.text("cover.png", 145, 174, 8, anchor="center", color="#6B6878")
    sx.text(os.path.basename(html), 295, 40, 12, weight="bold")
    rows = [("size", f"{os.path.getsize(html) / 1000:.0f} kB, one file"),
            ("slides", f"{len(pages)} vector pages embedded"),
            ("network", "none needed"),
            ("viewer", "click or arrow keys, P for full screen")]
    for i, (k, v) in enumerate(rows):
        sx.text(k, 295, 68 + i * 20, 9, color="#6B6878")
        sx.text(v, 355, 68 + i * 20, 9)
