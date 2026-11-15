import math
from splinx import draw as sx

# What a script run changed, found as the Script panel finds it: objects get new ids on every run, so they are
# matched by fingerprints. Identical objects first (full: geometry and appearance), then the rest paired by the
# same geometry in place, the same shape (structure and size), the same style among objects that overlap or are
# close, and what is left is added or removed. A Python port of the passes on six objects.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
GREEN, GREY = INK, DIM

def ellipse(cx, cy, rx, ry, n=48):
    return [(cx + rx * math.cos(2 * math.pi * k / n), cy + ry * math.sin(2 * math.pi * k / n)) for k in range(n)]

def rect(x, y, w, h):
    return [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]

def tri(cx, cy, r):
    return [(cx + r * math.cos(-math.pi / 2 + 2 * math.pi * k / 3), cy + r * math.sin(-math.pi / 2 + 2 * math.pi * k / 3)) for k in range(3)]

def obj(kind, pts, fill):
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    b = (min(xs), min(ys), max(xs), max(ys))
    size = (round(b[2] - b[0], 1), round(b[3] - b[1], 1))
    geo = (kind, tuple((round(x, 2), round(y, 2)) for x, y in pts))
    return {"pts": pts, "fill": fill, "b": b, "full": (geo, fill), "geometry": geo, "shape": (kind, size, fill),
            "style": fill, "kind": kind}

before = [obj("ell", ellipse(60, 55, 24, 24), "#3B5BDB"), obj("rect", rect(115, 35, 50, 36), "#E8590C"),
          obj("tri", tri(55, 150, 24), "#16143C"), obj("ell", ellipse(170, 150, 40, 18), "#E8590C"),
          obj("rect", rect(215, 35, 40, 40), "#868E96")]
after = [obj("ell", ellipse(60, 55, 24, 24), "#3B5BDB"), obj("rect", rect(115, 35, 50, 36), "#3B5BDB"),
         obj("tri", tri(100, 165, 24), "#16143C"), obj("ell", ellipse(170, 150, 30, 26), "#E8590C"),
         obj("ell", ellipse(240, 160, 12, 12), "#16143C")]

def near(a, b):
    ov = min(a[2], b[2]) - max(a[0], b[0]) > 0 and min(a[3], b[3]) - max(a[1], b[1]) > 0
    ca, cb = ((a[0] + a[2]) / 2, (a[1] + a[3]) / 2), ((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
    diag = max(math.hypot(a[2] - a[0], a[3] - a[1]), math.hypot(b[2] - b[0], b[3] - b[1]))
    return ov or math.dist(ca, cb) <= max(0.5 * diag, 1.0)

why = {}
old_left, new_left = list(range(len(before))), []
for j, a in enumerate(after):
    hit = next((i for i in old_left if before[i]["full"] == a["full"]), None)
    if hit is None:
        new_left.append(j)
    else:
        old_left.remove(hit)
        why[j] = ("unchanged", hit)
for key, close, label in (("geometry", False, "same geometry: recoloured"), ("shape", False, "same shape: moved"),
                          ("style", True, "same style, nearby: reshaped")):
    for j in list(new_left):
        for i in list(old_left):
            if before[i][key] == after[j][key] and (not close or near(before[i]["b"], after[j]["b"])):
                why[j] = (label, i)
                old_left.remove(i)
                new_left.remove(j)
                break

with sx.doc("bg-run-diff", 700, 290):
    for dx, title in ((20, "previous run"), (330, "this run, as the canvas marks it")):
        sx.text(title, dx + 10, 18, 13, DIM, valign="middle")
    for o in before:
        sx.poly([(x + 20, y + 20) for x, y in o["pts"]], closed=True, fill=o["fill"], stroke=None)
    for j, o in enumerate(after):
        sx.poly([(x + 330, y + 20) for x, y in o["pts"]], closed=True, fill=o["fill"], stroke=None)
        if j in why and why[j][0] != "unchanged":
            old = before[why[j][1]]
            sx.poly([(x + 330, y + 20) for x, y in old["pts"]], closed=True, fill=None, stroke=ORANGE, width=1.2, dash=[3, 2])
    for i in old_left:
        sx.poly([(x + 330, y + 20) for x, y in before[i]["pts"]], closed=True, fill=None, stroke=GREY, width=1.2, dash=[2, 2])
    for j in new_left:
        b = after[j]["b"]
        sx.rect(b[0] + 326, b[1] + 16, b[2] - b[0] + 8, b[3] - b[1] + 8, radius=3, fill=None, stroke=GREEN, width=1.4)
    notes = []
    for j, (label, _) in why.items():
        notes.append((label, after[j]["b"]))
    notes += [("removed", before[i]["b"]) for i in old_left] + [("added", after[j]["b"]) for j in new_left]
    legend = [("unchanged", INK), ("same geometry: recoloured", ORANGE), ("same shape: moved", ORANGE),
              ("same style, nearby: reshaped", ORANGE), ("removed", GREY), ("added", GREEN)]
    have = {n for n, _ in notes}
    for k, (label, col) in enumerate([l for l in legend if l[0] in have]):
        b = next(bb for n, bb in notes if n == label)
        x, y = 20 + 330 * 0 + 10 + (k % 3) * 220, 240 + (k // 3) * 22
        sx.text(f"{k + 1}  {label}", x, y, 13, col, valign="middle")
        cx, cy = (b[0] + b[2]) / 2 + 330, b[1] + 20 - 10 if label != "added" else b[1] + 6
        sx.text(str(k + 1), cx, cy, 13, col, anchor="center", valign="middle")
