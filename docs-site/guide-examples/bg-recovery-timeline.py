from splinx import draw as sx

# Ten minutes of work with Data Recovery every 2 minutes. Edits are the ticks; at each interval a copy is written
# only if the document changed since its last copy (filled dot), else skipped (ring). A crash loses the edits after
# the last copy written (shaded).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
X0, X1, T1, D = 40.0, 600.0, 10.0, 2.0
X = lambda t: X0 + t / T1 * (X1 - X0)
edits = [0.3, 0.5, 0.9, 1.4, 1.6, 2.6, 3.1, 3.3, 6.4, 6.7, 7.1, 8.4, 8.8, 9.0]
crash = 9.3
y = 80.0

with sx.doc("bg-recovery-timeline", 640, 170):
    last, copies = -1.0, []
    t = D
    while t < crash:
        changed = any(last < e <= t for e in edits) if last >= 0 else any(e <= t for e in edits)
        copies.append((t, changed))
        if changed:
            last = t
        t += D
    sx.rect(X(last), y - 26, X(crash) - X(last), 36, fill="#FDF0E7", stroke=None)
    sx.line(X0, y, X(crash), y, stroke=DIM, width=1.0)
    for e in edits:
        sx.line(X(e), y - 12, X(e), y, stroke=INK, width=1.2)
    for t, changed in copies:
        if changed:
            sx.circle(X(t), y, 5, fill=BLUE, stroke=None)
        else:
            sx.circle(X(t), y, 5, fill="#FFFFFF", stroke=BLUE, width=1.4)
        sx.text(f"{t:g} min", X(t), y + 24, 13, DIM, anchor="center")
    cx = X(crash)
    sx.line(cx - 7, y - 7, cx + 7, y + 7, stroke=ORANGE, width=2)
    sx.line(cx - 7, y + 7, cx + 7, y - 7, stroke=ORANGE, width=2)
    sx.text("crash", cx, y + 24, 13, ORANGE, anchor="center")
    sx.text("lost", (X(last) + cx) / 2, y - 34, 13, ORANGE, anchor="center")
    sx.text("edits", X(0.9), y - 22, 13, INK, anchor="center")
    sx.text("copy written", X(2), y + 52, 13, BLUE, anchor="center")
    sx.text("nothing changed: skipped", X(6), y + 52, 13, BLUE, anchor="center")
