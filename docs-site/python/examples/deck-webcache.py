# Examples for splinx.deck.webcache: content fingerprints of PDF pages, so a deck build redraws only what changed.

# %% Fingerprints
import numpy as np
from PIL import Image, ImageDraw
from splinx import draw as sx
from splinx.deck.webcache import Fingerprints


def slide(colour, label):
    im = Image.new("RGB", (160, 90), "white")
    d = ImageDraw.Draw(im)
    d.rectangle([0, 0, 160, 18], fill="#CFE4E1")
    d.ellipse([60, 30, 100, 70], fill=colour)
    d.text((6, 4), label, fill="#1E1B26")
    return im


# four pages; the third repeats the first
pages = [slide("#0E7A6D", "A"), slide("#C0582E", "B"), slide("#0E7A6D", "A"), slide("#1D4F91", "C")]
pages[0].save("slides.pdf", save_all=True, append_images=pages[1:])
fp = Fingerprints("slides.pdf")
keys = [fp.page(n) for n in range(1, 5)]
with sx.doc("deck-webcache-fingerprints", 520, 150):
    for i, (im, k) in enumerate(zip(pages, keys)):
        x = 20 + i * 125
        sx.image(np.asarray(im), x, 20, 112, 63, smooth=True)
        sx.rect(x, 20, 112, 63, stroke="#D9D6E0", width=0.6)
        same = keys.index(k) != i
        sx.text(f"page {i + 1}", x + 56, 100, 9, anchor="center")
        sx.text(k[:12] + "…", x + 56, 116, 8, anchor="center", color="#2F9E44" if same or keys.count(k) > 1 else "#6B6878")
        if same:
            sx.text(f"same as page {keys.index(k) + 1}: reused", x + 56, 134, 8, anchor="center", color="#2F9E44")

# %% key
from splinx import draw as sx
from splinx.deck.webcache import VIDEO_VERSION, key

# a cache key from any parts: a page's fingerprint, the output settings and a format version
rows = [("page fingerprint", "640 px", VIDEO_VERSION),
        ("page fingerprint", "640 px", VIDEO_VERSION),
        ("page fingerprint", "1280 px", VIDEO_VERSION),
        ("changed page", "640 px", VIDEO_VERSION)]
with sx.doc("deck-webcache-key", 520, 140):
    for i, parts in enumerate(rows):
        y = 26 + i * 28
        k = key(*parts)
        sx.text(" | ".join(parts), 20, y, 9)
        sx.text(k[:16] + "…", 370, y, 9, color="#3B5BDB" if i < 2 else "#6B6878")
    sx.text("same parts, same key", 370, 132, 8, color="#3B5BDB")

# %% store
import os
from PIL import Image
from splinx import draw as sx
from splinx.deck.webcache import key, store

# put a rendered file in the cache under its key (written atomically)
Image.new("RGB", (64, 36), "#0E7A6D").save("slide.png")
k = key("slide 3", "640 px")
store("cache", k, ".png", "slide.png")
with sx.doc("deck-webcache-store", 460, 110):
    sx.rect(20, 30, 90, 50, radius=6, fill="#0E7A6D", stroke=None)
    sx.text("slide.png", 65, 96, 9, anchor="center", color="#6B6878")
    sx.arrow((120, 55), (200, 55), col="#16143C", w=1.2)
    sx.text("store", 160, 48, 9, anchor="center")
    sx.rect(210, 20, 230, 70, radius=8, fill="#F5F5FA", stroke="#D9D6E0", width=0.8)
    sx.text("cache/", 222, 40, 10, weight="bold")
    for i, f in enumerate(sorted(os.listdir("cache"))):
        sx.text(f[:20] + "….png", 222, 62 + i * 14, 9, color="#3B3950")

# %% fetch
from PIL import Image
from splinx import draw as sx
from splinx.deck.webcache import fetch, key, store

# a hit copies the cached file to its destination; a miss returns False and the caller renders it
Image.new("RGB", (64, 36), "#C0582E").save("slide.png")
store("cache", key("slide 1", "640 px"), ".png", "slide.png")
hit = fetch("cache", key("slide 1", "640 px"), ".png", "copy-1.png")
miss = fetch("cache", key("slide 2", "640 px"), ".png", "copy-2.png")
with sx.doc("deck-webcache-fetch", 420, 120):
    for i, (name, ok) in enumerate([("slide 1", hit), ("slide 2", miss)]):
        y = 30 + i * 46
        sx.text(f'fetch(key("{name}", …))', 20, y + 18, 10)
        sx.text("hit: copied" if ok else "miss: render it", 220, y + 18, 10, weight="bold",
                color="#2F9E44" if ok else "#C92A2A")
        if ok:
            sx.rect(340, y, 60, 30, radius=4, fill="#C0582E", stroke=None)
