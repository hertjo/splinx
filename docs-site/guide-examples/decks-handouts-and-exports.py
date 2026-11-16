import os
import subprocess
from PIL import Image
from splinx import draw as sx

deck = os.path.abspath("seminar")
sx.deck.new(deck, title="Random walks", presenter="A. Researcher", palette="teal", sample=False,
            slides=[{"title": "A step at a time", "body": ["one step: $\\pm 1$", "after $n$ steps: spread $\\sqrt{n}$"]},
                    {"title": "Where it ends", "body": r"$P(X_n = k) = \binom{n}{(n+k)/2}\,2^{-n}$"}])
out = sx.deck.build(deck, only=["pdf", "handout"])
print({k: os.path.basename(v) for k, v in out.items() if isinstance(v, str)})

# a contact sheet of the handout's pages, to check it at a glance
subprocess.run(["pdftoppm", "-r", "60", "-png", out["handout"], "page"], check=True)
pages = [Image.open(f) for f in sorted(f for f in os.listdir() if f.startswith("page"))]
w, h = pages[0].size
sheet = Image.new("RGB", (len(pages) * (w + 12) + 12, h + 24), "#E6E8EE")
for i, im in enumerate(pages):
    sheet.paste(im, (12 + i * (w + 12), 12))
sheet.save("handout-sheet.pdf", resolution=72)
