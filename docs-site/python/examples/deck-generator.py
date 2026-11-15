# Examples for splinx.deck.generator: a ready-to-build lecture deck.

# %% new
import subprocess
import numpy as np
from PIL import Image
from splinx import draw as sx

r = sx.deck.new("talk", title="Flow Matching", subtitle="From noise to data along straight paths",
                presenter="A. Author", affiliation="Institute of Mathematics", date="May 2026", palette="lilac",
                slides=[{"title": "The idea", "body": ["Learn a velocity field", "Integrate it from noise to data"]}],
                handout=False, web=False)
pdf = sx.deck.build("talk", only="pdf", quiet=True)["pdf"]


def page(pdf, n, dpi=100):                        # page n of a PDF as pixels
    subprocess.run(["pdftoppm", "-r", str(dpi), "-png", "-singlefile", "-f", str(n), "-l", str(n), pdf, "page"],
                   check=True)
    return np.asarray(Image.open("page.png").convert("RGB"))


with sx.doc("deck-generator-new", 560, 200):
    sx.image(page(pdf, 1), 20, 20, 300, 169, smooth=True)
    sx.rect(20, 20, 300, 169, stroke="#D9D6E0", width=0.6)
    sx.text("talk/", 345, 30, 11, weight="bold")
    for i, f in enumerate(r["files"]):
        sx.text(f, 355, 48 + i * 14, 9, color="#3B3950")
    sx.text(f"palette: {r['palette'].name}, {r['palette'].theme}", 345, 48 + len(r["files"]) * 14 + 8, 8,
            color="#6B6878")
