from splinx import draw as sx
from splinx import plaintext
from splinx.anim import speech
from splinx.anim.lexicon import respell

# A maths-heavy line read through one document entry (Alpöge, as in the zeta video) and the maths reading table, with
# the package's own respell: one spoken form per written word. The neural voice reads the spoken text; its word
# timing (from speak's .words.json) is reported per written word, so each column's time belongs to what was written.
INK, DIM, BLUE, ORANGE, FAINT = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#C9CCDA"
LEX = [{"written": "Alpöge", "spoken": "Alpuh-gay"}]
TEXT = r"Alpöge proved that the zeros of $\zeta(s)$ lie on \sigma=\tfrac12, so the error stays below \frac{\sqrt{x}\log{x}}{8\pi}."
_, words = respell(TEXT, LEX)
times = speech.words(speech.speak(TEXT, lexicon=LEX))
assert [t["text"] for t in times] == [w["written"] for w in words]

SIZE, PAD, W = 11.5, 12, 880
cols, x, row = [], 0.0, 0
for w, t in zip(words, times):
    width = max(plaintext.textw(w["written"], SIZE), plaintext.textw(w["spoken"], SIZE), plaintext.textw("0.00 s", SIZE)) + PAD
    if x + width > W - 110:
        x, row = 0.0, row + 1
    cols.append((x, row, width, w, t))
    x += width
X0, ROWH = 100, 96
with sx.doc("bg-respell-words", W, 20 + ROWH * (row + 1)):
    for r in range(row + 1):
        y = 22 + ROWH * r
        sx.text("written", X0 - 12, y + 10, 12, INK, anchor="right", valign="middle")
        sx.text("spoken", X0 - 12, y + 40, 12, DIM, anchor="right", valign="middle")
        sx.text("starts at", X0 - 12, y + 66, 12, DIM, anchor="right", valign="middle")
    for x, r, width, w, t in cols:
        y = 22 + ROWH * r
        changed = w["spoken"] != w["written"]
        col = ORANGE if changed else INK
        sx.rect(X0 + x + 1, y, width - 4, 20, radius=3, fill="#FDF0E7" if changed else "#F2F3F8", stroke=None)
        plaintext.text(w["written"], X0 + x + width / 2 - 1.5, y + 14, SIZE, col, anchor="center")
        sx.line(X0 + x + width / 2 - 1.5, y + 22, X0 + x + width / 2 - 1.5, y + 29, stroke=FAINT, width=0.9)
        plaintext.text(w["spoken"], X0 + x + width / 2 - 1.5, y + 44, SIZE, BLUE if changed else DIM, anchor="center")
        plaintext.text(f"{t['start']:.2f} s", X0 + x + width / 2 - 1.5, y + 70, 10.5, DIM, anchor="center")
