import math
from splinx import draw as sx
from splinx.plaintext import textw

# Area type in a circular frame, laid out the way Splinx does it: each line's band runs from the ascender to the
# descender of its baseline, the frame is cut at five heights across the band, and the line gets the span that is
# inside the frame at all five. A band whose span is narrower than one ascent is skipped by one leading.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
S = 10.0                                   # type size
ASC, DESC, LEAD = 0.96875 * S, 0.2412 * S, 1.2 * S   # Inter's ascent and descent, auto leading 120 %
CX, CY, R = 140.0, 150.0, 120.0

def chord(y):
    d = R * R - (y - CY) ** 2
    return None if d <= 0 else (CX - math.sqrt(d), CX + math.sqrt(d))

def cuts(top, bottom):
    return [chord(min(max(top + (bottom - top) * k / 4, CY - R + 1e-4), CY + R - 1e-4)) for k in range(5)]

def span(rows):
    return None if any(r is None for r in rows) else (max(r[0] for r in rows), min(r[1] for r in rows))

words = ("Area type flows into any closed shape. Each line takes the widest span that stays inside the frame over "
         "the whole height of its letters, so the text follows the outline without touching it. A line that would "
         "be too narrow is left out and the next one is tried one leading lower. The same rule wraps text around "
         "objects that sit in the frame, the wrap shape grown by its offset. Curved frames are cut at five heights "
         "across each band, enough for circles and blobs, and the span kept is the part inside at all five, so "
         "no letter reaches over the edge where the outline bends in or out between the baseline and the top of "
         "the capitals. Rectangles skip the cutting: every cut of a rectangle is the same.").split()

def circle_pts(cx, cy, r, n=160):
    return [(cx + r * math.cos(2 * math.pi * i / n), cy + r * math.sin(2 * math.pi * i / n)) for i in range(n)]

lines = []
b = CY - R + ASC
while b + DESC <= CY + R + 0.01:
    rows = cuts(b - ASC, b + DESC)
    sp = span(rows)
    if sp and sp[1] - sp[0] > ASC:
        lines.append((b, sp, rows))
    b += LEAD

with sx.doc("bg-type-frame-lines", 640, 300):
    sx.poly(circle_pts(CX, CY, R), closed=True, fill=None, stroke=DIM, width=1.0)
    wi = 0
    for b, (x0, x1), _ in lines:
        sx.rect(x0, b - ASC, x1 - x0, ASC + DESC, fill="#EEF1FB", stroke=None)  # lint-ok: the text sits on its band
        row = []
        while wi < len(words) and (not row or textw(" ".join(row + [words[wi]]), S) <= x1 - x0):
            row.append(words[wi])
            wi += 1
        if row:
            sx.text(" ".join(row), x0, b, S, INK)  # lint-ok: each line is drawn on its own band
    # Right: the left end of the third band, enlarged, with its five cuts.
    b, (x0, x1), rows = lines[2]
    k = 9.0
    yc = b - ASC / 2 + DESC / 2
    ox, oy = 400.0, 150.0
    def T(x, y):
        return (ox + (x - x0) * k, oy + (y - yc) * k)
    arc = [p for p in circle_pts(CX, CY, R, 4000) if p[0] < CX and abs(p[1] - yc) < 11]
    sx.poly([T(*p) for p in sorted(arc, key=lambda p: p[1])], fill=None, stroke=DIM, width=1.2)
    p0, p1 = T(x0, b - ASC), T(x0 + 14, b + DESC)
    sx.rect(p0[0], p0[1], p1[0] - p0[0] + 60, p1[1] - p0[1], fill="#EEF1FB", stroke=None)
    sx.line(p0[0], p0[1] - 10, p0[0], p1[1] + 10, stroke=BLUE, width=1.4)
    for i, r in enumerate(rows):
        y = b - ASC + (ASC + DESC) * i / 4
        q = T(r[0], y)
        sx.line(q[0], q[1], p1[0] + 60, q[1], stroke=ORANGE, width=0.9, dash=[3, 2])
        sx.circle(q[0], q[1], 2.6, fill=ORANGE, stroke=None)
    sx.text("the frame's edge", p0[0] + 50, 40, 13, DIM)
    sx.text("five cuts across one band", p1[0] + 60, p0[1] - 14, 13, ORANGE, anchor="right")
    sx.text("the line starts at the innermost cut", p1[0] + 60, p1[1] + 30, 13, BLUE, anchor="right")
    sx.text("one band, enlarged nine times", ox, 284, 13, DIM, anchor="center")
