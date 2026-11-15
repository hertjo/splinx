import os
import tempfile

import numpy as np
from PIL import Image
from splinx import Session

# a linked image somewhere outside the document's folder, as an instrument would write it
y, x = np.mgrid[0:120, 0:180]
glow = np.exp(-((x - 90) ** 2 + (y - 60) ** 2) / 900)
img = os.path.join(tempfile.mkdtemp(), "scan-03.png")
Image.fromarray((np.stack([0.25 * glow, 0.55 * glow, glow], -1) * 255).astype(np.uint8)).save(img)

s = Session()
s.ex("file.new", width=420, height=170, name="figure-3")
s.ex("file.place", path=os.path.abspath(img), link=True, rect=[20, 20, 180, 120])
s.ex("text.create", x=20, y=158, text="Figure 3: the scan, linked", size=11, color="#16143C")
s.ex("document.save", path=os.path.abspath("figure-3.splinx"))

# the saved document with its linked files, fonts and a report, in one folder
pkg = s.ex("file.package", folder=os.path.abspath("."), name="figure-3 Folder")

# list what the package holds next to the figure
s.ex("text.create", x=225, y=30, text=pkg["folder"].split(os.sep)[-1] + "/", size=11, color="#16143C")
for k, f in enumerate(sorted(pkg["files"])):
    s.ex("text.create", x=235, y=52 + 18 * k, text=f, size=10, color="#555B6E")
s.ex("document.export", path=os.path.abspath("files-and-export-package.pdf"), format="pdf")
