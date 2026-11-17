from splinx import draw as sx
from splinx import plaintext
from splinx.anim import speech
from splinx.anim.export import _caption_shown, _cues, _dim

# The display modes at three moments of one line, computed with the export's own _caption_shown from the cues
# _cues makes with the neural voice's word timing. Pop-on shows the cue whole; with word highlight the word being
# spoken is lit and the words to come are dimmed; roll-up keeps the last two lines begun, words appearing as
# spoken; paint-on shows a cue's words as they are spoken. A word not yet shown keeps its room.
INK, DIM, FRAME = "#16143C", "#6B6F86", "#20234A"
TEXT = "Each point drifts towards the origin and gets a random kick, until only a Gaussian is left."
words = speech.words(speech.speak(TEXT))
cues = _cues(TEXT, 0.0, words[-1]["end"], words)
BASE = {"color": "#F4F5FB", "highlightColor": "#8C9BFF", "dimColor": _dim("#F4F5FB")}
MODES = [("Pop-on", {"mode": "popOn"}), ("Pop-on, word highlight", {"mode": "popOn", "highlight": "word"}),
         ("Roll-up", {"mode": "rollUp"}), ("Paint-on", {"mode": "paintOn"})]


def spoken(t):
    w = max((w for w in words if w["start"] <= t), key=lambda w: w["start"])
    return w["text"].strip(".,")


TIMES = [1.1, 2.5, 4.4]
FW, FH, SIZE = 236, 62, 11.0
X0, Y0 = 170, 52
with sx.doc("bg-caption-modes", X0 + 3 * (FW + 14), Y0 + 4 * (FH + 14) + 4):
    for j, t in enumerate(TIMES):
        x = X0 + j * (FW + 14)
        sx.text(f"t = {t:.1f} s, saying “{spoken(t)}”", x + FW / 2, 26, 12, INK, anchor="center")
    for i, (name, st) in enumerate(MODES):
        y = Y0 + i * (FH + 14)
        sx.text(name, X0 - 14, y + FH / 2, 12, INK, anchor="right", valign="middle")
        style = {**BASE, **st}
        for j, t in enumerate(TIMES):
            x = X0 + j * (FW + 14)
            sx.rect(x, y, FW, FH, radius=5, fill=FRAME, stroke=None)
            lines, slide = _caption_shown(cues, t, style)
            lead = 1.3 * SIZE
            top = y + FH / 2 - lead * (len(lines) - 1) / 2 + 0.35 * SIZE + slide * lead
            for k, row in enumerate(lines):
                cx = x + 10
                for w, col in row:
                    if col is not None:
                        plaintext.text(w, cx, top + k * lead, SIZE, col)
                    cx += plaintext.textw(w, SIZE) + 0.3 * SIZE
