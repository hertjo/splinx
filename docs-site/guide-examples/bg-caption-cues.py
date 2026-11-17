from splinx import draw as sx
from splinx.anim import speech
from splinx.anim.export import _cues

# One narration line, read by the neural voice, cut into caption cues by the export's own _cues: cut at phrase
# breaks into cues of at most two 42-character lines. Timed with the voice's word timing, a cue runs from its first
# word's start to its last word's end; without word timing, the cues share the line's time by their characters.
INK, DIM, BLUE, ORANGE, FAINT = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#C9CCDA"
TEXT = ("The area of a circle grows with the square of its radius, so doubling the radius makes the circle four "
        "times as large, while its circumference only doubles. Area wins every time.")
words = speech.words(speech.speak(TEXT))
T1 = words[-1]["end"]
timed = _cues(TEXT, 0.0, T1, words)
shared = _cues(TEXT, 0.0, T1)
X0 = 130
U = 560 / T1                                     # pt per second
X = lambda t: X0 + U * t
COLS = [BLUE, ORANGE, INK, BLUE]

with sx.doc("bg-caption-cues", 720, 150 + 62 * len(timed)):
    for w in words:
        sx.rect(X(w["start"]), 18, max(X(w["end"]) - X(w["start"]), 0.8), 16, fill="#FDF0E7", stroke=ORANGE, width=0.6)
    sx.text("words spoken", X0 - 10, 26, 12, ORANGE, anchor="right", valign="middle")
    for row, (cues, label) in enumerate(((timed, "word timing"), (shared, "by characters"))):
        y = 44 + 24 * row
        for i, c in enumerate(cues):
            sx.rect(X(c["start"]), y, X(c["end"]) - X(c["start"]), 16, fill="#EEF1FB" if i % 2 == 0 else "#FFFFFF",
                    stroke=COLS[i], width=1.2)
            sx.text(str(i + 1), (X(c["start"]) + X(c["end"])) / 2, y + 8, 12, COLS[i], anchor="center", valign="middle")
        sx.text(label, X0 - 10, y + 8, 12, INK, anchor="right", valign="middle")
    sx.line(X0, 98, X(T1), 98, stroke=INK, width=0.9)
    for s in range(0, int(T1) + 1, 2):
        sx.line(X(s), 98, X(s), 102, stroke=INK, width=0.9)
        sx.text(f"{s} s", X(s), 116, 12, DIM, anchor="center")
    for i, c in enumerate(timed):
        y = 140 + 62 * i
        lines = c["text"].split("\n")
        sx.rect(X0, y, 330, 22 * len(lines) + 10, radius=4, fill="#16143C", stroke=None, opacity=90)
        for k, ln in enumerate(lines):
            sx.text(ln, X0 + 165, y + 18 + 22 * k, 12.5, "#FFFFFF", anchor="center", valign="middle")
        sx.text(str(i + 1), X0 - 14, y + 16, 13, COLS[i], anchor="center", valign="middle")
        n = len(c["text"].replace("\n", ""))
        d = c["end"] - c["start"]
        sx.text(f"{n} characters, {c['start']:.2f}–{c['end']:.2f} s", X0 + 345, y + 10, 12, DIM, valign="middle")
        sx.text(f"{n / d:.1f} characters a second", X0 + 345, y + 28, 12, DIM, valign="middle")
