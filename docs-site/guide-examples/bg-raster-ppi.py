import base64
import io
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.client import Session

# One 24 x 24 pt artboard (a ring and a diagonal stroke) exported as PNG by the engine at 72, 150 and 300 ppi,
# each shown at the same size with its pixels as squares. The widths are the files' own: round(24 r / 72).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
PPI = [72, 150, 300]

s = Session()
s.sources = False
r = s.ex("file.new", width=24, height=24)
try:
    k = 0.5523 * 8
    s.ex("path.create", d=f"M20,12 C20,{12 + k} {12 + k},20 12,20 C{12 - k},20 4,{12 + k} 4,12 C4,{12 - k} {12 - k},4 12,4 "
                          f"C{12 + k},4 20,{12 - k} 20,12 Z", closed=True,
         appearance={"fill": None, "stroke": BLUE, "width": 1.5})
    s.ex("path.create", d="M3,21 L21,3", appearance={"stroke": ORANGE, "width": 1.0})
    shots = []
    for ppi in PPI:
        data = base64.b64decode(s.ex("document.export", format="png", ppi=ppi, background="white")["dataBase64"])
        shots.append(np.array(Image.open(io.BytesIO(data)).convert("RGB")))
finally:
    s.ex("file.close", index=r["index"])
    s.close()

with sx.doc("bg-raster-ppi", 640, 250):
    S = 170
    for i, (ppi, img) in enumerate(zip(PPI, shots)):
        x = 30 + i * 205
        sx.image(img, x, 10, S, S, name=f"ppi{ppi}")
        sx.rect(x, 10, S, S, fill=None, stroke=DIM, width=0.6)
        sx.text(f"{ppi} ppi", x + S / 2, 206, 14, INK, anchor="center")
        sx.text(f"{img.shape[1]} × {img.shape[0]} pixels", x + S / 2, 228, 14, DIM, anchor="center")
