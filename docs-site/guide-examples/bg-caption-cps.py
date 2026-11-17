from splinx import draw as sx
from splinx.anim import speech
from splinx.anim.export import _cues

# Reading speed: one line read by the neural voice at three rates, flowed into cues by the export's own _cues with
# the voice's word timing. Each cue is a bar from its start to its end, as high as its reading speed (characters a
# second, line breaks not counted); the dashed line is the default limit of 17. Over it the bar is amber, as on the
# app's Captions track. Slowing the line makes the same cues longer and brings them under the limit.
INK, DIM, FAINT, BLUE, AMBER = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8A10C"
TEXT = ("To undo the noise we need the score of every blurred version of the data, which a network learns by "
        "guessing the noise that was added.")
LIMIT = 17.0
ROWS = []
for rate, label in ((None, "the voice's own pace"), (165, "165 words a minute"), (150, "150 words a minute")):
    path = speech.speak(TEXT, rate=rate)
    w = speech.words(path)
    cues = _cues(TEXT, 0.0, w[-1]["end"], w)
    ROWS.append((label, cues))

X0, U = 150, 64.0          # pt per second
X = lambda t: X0 + U * t
H, TOP = 2.6, 86            # pt per cps; baseline of the first row
GAPY = 92

with sx.doc("bg-caption-cps", 820, 70 + GAPY * len(ROWS) + 30):
    sx.text("reading speed of each cue (characters a second)", X0, 24, 12, DIM)
    for r, (label, cues) in enumerate(ROWS):
        base = TOP + GAPY * r
        sx.text(label, X0 - 12, base - 16, 12, INK, anchor="right", valign="middle")
        for c in cues:
            n = len(c["text"].replace("\n", ""))
            cps = n / (c["end"] - c["start"])
            fast = cps > LIMIT
            col = AMBER if fast else BLUE
            sx.rect(X(c["start"]) + 1, base - cps * H, X(c["end"]) - X(c["start"]) - 2, cps * H,
                    fill="#FCEFD2" if fast else "#E8ECFB", stroke=col, width=1.1)
            sx.text(f"{n} ch, {c['end'] - c['start']:.2f} s, {cps:.1f} cps", (X(c["start"]) + X(c["end"])) / 2,
                    base - cps * H + 15, 11, INK, anchor="center", valign="middle")
        sx.line(X0 - 4, base - LIMIT * H, X(9.4), base - LIMIT * H, stroke=INK, width=0.9, dash=[4, 3])
        sx.line(X0, base, X(9.4), base, stroke=FAINT, width=0.8)
    sx.text("17 cps", X(9.4) + 6, TOP - LIMIT * H, 11, INK, valign="middle")
    yb = TOP + GAPY * (len(ROWS) - 1) + 8
    sx.line(X0, yb, X(9.4), yb, stroke=INK, width=0.9)
    for s in range(0, 10):
        sx.line(X(s), yb, X(s), yb + 4, stroke=INK, width=0.9)
        sx.text(f"{s} s", X(s), yb + 17, 11, DIM, anchor="center")
