from splinx import draw as sx

# The Magic Wand's colour test (engine/src/cmd/wand.rs): two solid colours match when their Euclidean distance in
# 0-255 RGB is at most the tolerance, 32 by default. A reference colour, changed in one channel at a time by 16, 32
# and 48: solid outlines pass, dashed ones fail. The same distance is far easier to see in green than in blue.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
REF = (120, 120, 160)
TOL = 32

with sx.doc("bg-wand-tolerance", 640, 230):
    for j, d in enumerate((0, 16, 32, 48)):
        sx.text("reference" if d == 0 else f"distance {d}", 150 + 120 * j, 22, 13, DIM, anchor="center")
    for i, (ch, name) in enumerate(((0, "red"), (1, "green"), (2, "blue"))):
        y = 40 + 62 * i
        sx.text(f"{name} + d", 20, y + 28, 13, INK, anchor="left")
        for j, d in enumerate((0, 16, 32, 48)):
            c = list(REF)
            c[ch] += d
            x = 115 + 120 * j
            ok = d <= TOL
            sx.rect(x, y, 70, 42, fill="#%02X%02X%02X" % tuple(c), stroke=BLUE if ok else ORANGE, width=1.6,
                    dash=None if ok else [4, 3])
