import math
from splinx import draw as sx

# How an inside or outside stroke is written to PDF and SVG, which only know centred strokes: a centred stroke of
# twice the width, clipped to the shape (inside) or with the shape's interior masked away (outside). The result is
# exactly the aligned stroke of the canvas.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
R, W = 52.0, 12.0

def ring(cx, cy, r):
    return [(cx + r * math.cos(2 * math.pi * i / 160), cy + r * math.sin(2 * math.pi * i / 160)) for i in range(160)]

with sx.doc("bg-export-stroke-align", 640, 220):
    cols = [110, 320, 530]
    cy = 90
    # 1: the centred stroke of twice the width, half of it inside and half outside.
    x = cols[0]
    sx.poly(ring(x, cy, R), closed=True, fill="#EEF1FB", stroke=None)
    sx.poly(ring(x, cy, R), closed=True, fill=None, stroke=ORANGE, width=2 * W, opacity=45)
    sx.poly(ring(x, cy, R), closed=True, fill=None, stroke=INK, width=0.8, dash=[3, 2])
    sx.text("centred, twice as wide", x, 186, 13, DIM, anchor="center")
    # 2: clipped to the shape: the inner half stays.
    x = cols[1]
    sx.poly(ring(x, cy, R), closed=True, fill="#EEF1FB", stroke=None)
    sx.poly(ring(x, cy, R + W / 2), closed=True, fill=None, stroke=ORANGE, width=W, opacity=12)
    sx.poly(ring(x, cy, R - W / 2), closed=True, fill=None, stroke=ORANGE, width=W)
    sx.poly(ring(x, cy, R), closed=True, fill=None, stroke=INK, width=0.8, dash=[3, 2])
    sx.text("clipped to the shape: inside", x, 186, 13, DIM, anchor="center")
    # 3: interior masked: the outer half stays.
    x = cols[2]
    sx.poly(ring(x, cy, R), closed=True, fill="#EEF1FB", stroke=None)
    sx.poly(ring(x, cy, R - W / 2), closed=True, fill=None, stroke=ORANGE, width=W, opacity=12)
    sx.poly(ring(x, cy, R + W / 2), closed=True, fill=None, stroke=ORANGE, width=W)
    sx.poly(ring(x, cy, R), closed=True, fill=None, stroke=INK, width=0.8, dash=[3, 2])
    sx.text("interior masked: outside", x, 186, 13, DIM, anchor="center")
