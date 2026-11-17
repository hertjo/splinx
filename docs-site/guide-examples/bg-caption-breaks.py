from splinx import draw as sx
from splinx.anim.export import CAPTION_LINE, _break_cost, _cues, _len, _two_lines

# One sentence cut into caption cues two ways. Left: the old rule, words filled greedily into lines of at most 42
# characters, lines paired into cues. Right: the export's own _cues, a dynamic programme over the gaps between words.
# Each line's end is tagged with the break cost of the gap it ends at; each cue's cost is 2 + the break cost of its
# last gap + the shape cost of its two lines (balance and the line break), summed for the whole sentence.
INK, DIM, BLUE, ORANGE, PLATE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#16143C"
TEXT = ("To undo the noise we need the score of every blurred version of the data, which a network learns by "
        "guessing the noise that was added.")
WS = TEXT.split()


def greedy(words):
    lines, cur = [], []
    for w in words:
        if cur and _len(cur + [w]) > CAPTION_LINE:
            lines.append(cur)
            cur = []
        cur.append(w)
    lines.append(cur)
    return [lines[i:i + 2] for i in range(0, len(lines), 2)]


def shape(lines):
    """The shape cost _two_lines gives this split of a cue into lines."""
    if len(lines) == 1:
        n = _len(lines[0])
        return 0.0 if (n <= CAPTION_LINE * 3 // 4 or len(lines[0]) < 4) else 0.3
    a, b = _len(lines[0]), _len(lines[1])
    flat = lines[0] + lines[1]
    return (abs(a - b) / CAPTION_LINE + (0.2 if a > b + 6 else 0.0)) * 3.0 + _break_cost(flat, len(lines[0]) - 1) * 0.35


def as_lines(text):
    return [ln.split() for ln in text.split("\n")]


old = greedy(WS)
new = [as_lines(c["text"]) for c in _cues(TEXT, 0.0, 10.0)]
assert [w for c in new for ln in c for w in ln] == WS


def tag(i):
    """The break cost of the gap after word i (the sentence's end costs nothing)."""
    if i == len(WS) - 1:
        return 0.0, "end"
    c = _break_cost(WS, i)
    why = {0.0: "full stop", 0.5: "comma", 1.5: "before a phrase", 4.0: "inside a phrase", 6.0: "dangling word"}[c]
    return c, why


def column(x0, cues, title):
    sx.text(title, x0, 22, 14, INK)
    y, k, total = 44, 0, 0.0
    for c in cues:
        h = 22 * len(c) + 14
        sx.rect(x0, y, 292, h, radius=4, fill=PLATE, stroke=None, opacity=92)
        for li, ln in enumerate(c):
            sx.text(" ".join(ln), x0 + 10, y + 18 + 22 * li, 12, "#FFFFFF", valign="middle")
            k += len(ln)
            cost, why = tag(k - 1)
            last = li == len(c) - 1
            col = ORANGE if cost >= 4 else (BLUE if last else DIM)
            sx.text(f"{cost:g}  {why}", x0 + 302, y + 18 + 22 * li, 11.5, col, valign="middle")
        brk = tag(k - 1)[0]
        cue_cost = 2.0 + brk + shape(c)
        total += cue_cost
        sx.text(f"cue: 2 + {brk:g} + shape {shape(c):.2f} = {cue_cost:.2f}", x0, y + h + 15, 11.5, DIM)
        y += h + 34
    sx.text(f"total cost {total:.2f}", x0, y + 4, 13, INK)
    return total


with sx.doc("bg-caption-breaks", 900, 250):
    column(14, old, "Greedy: fill 42-character lines, pair them")
    column(470, new, "Phrase breaks: the cheapest cut")
