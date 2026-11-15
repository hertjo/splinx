from splinx import draw as sx
from splinx.anim.export import _cues

# One narration line cut into caption cues by the export's own _cues: words filled into lines of at most 42
# characters, lines paired into cues, each cue shown for its share of the characters of the line's time.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
TEXT = ("The area of a circle grows with the square of its radius, so doubling the radius makes the circle four "
        "times as large, while its circumference only doubles. Area wins every time.")
T0 = 0.0
T1 = T0 + len(TEXT.split()) * 60 / 180          # the draft voice at 180 words a minute
cues = _cues(TEXT, T0, T1)
X0 = 70
U = 590 / (T1 - T0)                              # pt per second
X = lambda t: X0 + U * (t - T0)
COLS = [BLUE, ORANGE, INK]

with sx.doc("bg-caption-cues", 680, 330):
    sx.rect(X(T0), 18, X(T1) - X(T0), 16, fill="#FDF0E7", stroke=ORANGE, width=1.1)
    sx.text("speech", X(T0) - 10, 26, 13, ORANGE, anchor="right", valign="middle")
    for i, c in enumerate(cues):
        sx.rect(X(c["start"]), 44, X(c["end"]) - X(c["start"]), 16, fill="#EEF1FB" if i % 2 == 0 else "#FFFFFF",
                stroke=COLS[i], width=1.2)
        sx.text(str(i + 1), (X(c["start"]) + X(c["end"])) / 2, 52, 13, COLS[i], anchor="center", valign="middle")
    sx.text("cues", X(T0) - 10, 52, 13, INK, anchor="right", valign="middle")
    sx.line(X(T0), 74, X(T1), 74, stroke=INK, width=0.9)
    for s in range(0, int(T1) + 1, 2):
        if True:
            sx.line(X(s), 74, X(s), 78, stroke=INK, width=0.9)
            sx.text(f"{s} s", X(s), 92, 13, DIM, anchor="center")
    for i, c in enumerate(cues):
        y = 120 + 62 * i
        lines = c["text"].split("\n")
        sx.rect(X0, y, 330, 22 * len(lines) + 10, radius=4, fill="#16143C", stroke=None, opacity=90)
        for k, ln in enumerate(lines):
            sx.text(ln, X0 + 165, y + 18 + 22 * k, 13, "#FFFFFF", anchor="center", valign="middle")
        sx.text(str(i + 1), X0 - 14, y + 16, 13, COLS[i], anchor="center", valign="middle")
        n = len(c["text"])
        sx.text(f"{n} characters, {c['end'] - c['start']:.2f} s", X0 + 350, y + 16, 13, DIM, valign="middle")
