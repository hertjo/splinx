from splinx import draw as sx

# Preferences › Guides & Grid: the grid as lines and as dots (crates/ui-egui/src/canvas.rs, `grid`). 72 pt between
# major lines, 4 subdivisions; the major lines in the grid colour, the subdivisions fainter.
INK, DIM, GRID = "#16143C", "#6B6F86", "#9AA0B4"
STEP, SUB, N = 72, 4, 3

with sx.doc("guide-grid-styles", 520, 270):
    for k, (x0, name) in enumerate(((20, "Lines"), (290, "Dots"))):
        y0 = 40
        sx.text(name, x0 + STEP * N / 2, 22, 13, INK, anchor="center")
        size = STEP * N
        sx.rect(x0, y0, size, size, fill="#FFFFFF", stroke=None)
        s = STEP / SUB
        for i in range(N * SUB + 1):
            major = i % SUB == 0
            col, w = (GRID, 1.0) if major else ("#D5D8E3", 0.6)
            if k == 0:
                sx.line(x0 + i * s, y0, x0 + i * s, y0 + size, stroke=col, width=w)
                sx.line(x0, y0 + i * s, x0 + size, y0 + i * s, stroke=col, width=w)
        if k == 1:
            for i in range(N * SUB + 1):
                for j in range(N * SUB + 1):
                    major = i % SUB == 0 and j % SUB == 0
                    sx.dot(x0 + i * s, y0 + j * s, 1.6 if major else 0.8, GRID if major else "#B9BDCB")
        sx.rect(x0 + 30, y0 + 50, 120, 70, radius=10, fill="#3B5BDB", stroke=None)
