# lint-ok: the call and value boxes outline the code on the recorded line on purpose
import json
import os
import subprocess
import tempfile

from splinx import draw as sx
from splinx.plaintext import textw
from splinx.client import find_cli

# How the Narration panel writes an edit back into the script, computed with splinx-cli voiceover (the app's own
# finder, splinx_doc::pysource). An example script voices the first lines of the zeta video with sx.voiceover; a run
# records that the second voiceover was made on line 45. On that line the tokenizer finds the call from `voiceover(`
# to its matching bracket and each argument's span (strings, comments and brackets skipped, so the comma inside the
# sentence splits nothing). Setting rate=170 adds one keyword before the closing bracket; every other character
# stays as written. Lines 41-49 sit at their own line numbers in a scratch file.
INK, DIM, FAINT, BLUE, ORANGE, BAND = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C", "#EEF1FB"
FIRST, LINE = 41, 45
EXCERPT = [
    'sx.slide("euler product")',
    'sx.play(sx.Write(product), duration=1.4, label="product")',
    'with sx.voiceover(text="Euler wrote the sine function as a product over its zeros."):',
    '    sx.play(curve.to(1), duration=1.2, label="sine")',
    'with sx.voiceover(text="Each factor adds a pair of zeros, and the products close in on the curve.") as d:',
    '    # the partial products start on the word "close" (its time comes from the voice\'s word timing)',
    '    sx.at_word("close")',
    '    for k in range(1, 6):',
    '        sx.play(partial[k].to(1), duration=max(d - d.word("close"), 3.0) / 5, label=f"product {k}")',
]
cli = os.environ.get("SPLINX_CLI") or find_cli()
with tempfile.TemporaryDirectory() as tmp:
    src = os.path.join(tmp, "zeta-narrated.py")
    with open(src, "w", encoding="utf-8") as f:
        f.write("\n" * (FIRST - 1) + "\n".join(EXCERPT) + "\n")
    out = subprocess.run([cli, "voiceover", src, str(LINE), "--set", "rate=170"], capture_output=True, text=True,
                         check=True)
    vo = json.loads(out.stdout)
line0 = vo["lineStart"]
col = lambda off: off - line0  # noqa: E731  byte offset -> column on the recorded line (the line is ASCII)
call = (col(vo["span"][0]), col(vo["span"][1]))
arg = vo["args"][0]
val = (col(arg["start"]), col(arg["end"]))
close = col(vo["close"])
srcl = EXCERPT[LINE - FIRST]
edited = srcl[:call[0]] + vo["edited"] + srcl[call[1]:]
assert srcl[call[0]:call[1]] == vo["call"] and len(vo["args"]) == 1 and arg["keyword"] == "text"
ins = edited.index(", rate=170")
assert edited[:ins] + edited[ins + 10:] == srcl
comma = srcl.index(", and")

FS, LH, X0 = 10.0, 17.0, 46.0
CW = textw("0" * 100, FS, font="JetBrains Mono") / 100  # one monospace cell
cx = lambda c: X0 + c * CW  # noqa: E731


def code(s, x, y, color=INK):
    sx.text(s, x, y, FS, color, font="JetBrains Mono", valign="middle")


def row(y, n, s=None):
    sx.rect(8, y - LH / 2 - 1, 884, LH + 2, radius=3, fill=BAND, stroke=None)
    sx.text(str(n), X0 - 10, y, FS, DIM, anchor="right", font="JetBrains Mono", valign="middle")
    if s is not None:
        code(s, X0, y)


with sx.doc("bg-voiceover-writeback", 900, 462):
    sx.text(f"The script that ran: the run recorded that this voiceover was made on line {LINE}", 14, 16, 12.5, INK,
            valign="middle")
    y0 = 40
    for i, s in enumerate(EXCERPT):
        y = y0 + i * LH
        if i == LINE - FIRST:
            row(y, LINE, s)
        else:
            sx.text(str(FIRST + i), X0 - 10, y, FS, DIM, anchor="right", font="JetBrains Mono", valign="middle")
            code(s, X0, y, DIM)

    # the recorded line as the tokenizer reads it: the call's span (blue), the text argument's value (orange)
    yt = y0 + len(EXCERPT) * LH + 22
    sx.text(f"Line {LINE} as the finder reads it (splinx-cli voiceover)", 14, yt, 12.5, INK, valign="middle")
    yl = yt + 28
    row(yl, LINE, srcl)
    sx.rect(cx(call[0]) - 1, yl - 9, (call[1] - call[0]) * CW + 2, 18, radius=2, fill=None, stroke=BLUE, width=1.3)
    sx.rect(cx(val[0]), yl - 6.5, (val[1] - val[0]) * CW, 13, radius=2, fill=None, stroke=ORANGE, width=1.1)
    yb = yl + 26
    sx.line(cx(call[0]), yl + 9, cx(call[0]), yb + 18, color=BLUE, width=0.8)
    sx.text(f"call, columns {call[0]}–{call[1]}", cx(call[0]) + 5, yb + 18,
            11, BLUE, valign="middle")
    sx.line(cx(val[0]) + 2, yl + 6.5, cx(val[0]) + 2, yb - 2, color=ORANGE, width=0.8)
    sx.text(f"keyword text, value columns {val[0]}–{val[1]}", cx(val[0]) + 7, yb - 2, 11, ORANGE, valign="middle")
    xc = cx(comma) + CW / 2
    sx.line(xc, yl + 7, xc, yb + 18, color=DIM, width=0.8)
    sx.text("comma inside the string: not an argument break", xc + 5, yb + 18, 11, DIM, valign="middle")
    xk = cx(close) + CW / 2
    sx.line(xk, yl + 9, xk, yb - 2, color=INK, width=0.8)
    sx.text(f"closing bracket, column {close}", xk - 5, yb - 2, 11, INK, anchor="right", valign="middle")

    # the edit: one keyword added before the closing bracket, the rest byte for byte as written
    ye = yb + 56
    sx.text("Rate set to 170 in the panel: written into that call only", 14, ye, 12.5, INK, valign="middle")
    ye += 28
    row(ye, LINE)
    code(edited[:ins], X0, ye)
    code(edited[ins:ins + 10], cx(ins), ye, ORANGE)
    code(edited[ins + 10:], cx(ins + 10), ye)
    sx.line(cx(ins), ye + 9, cx(ins + 10), ye + 9, color=ORANGE, width=1.4)
    sx.text("added before the closing bracket", cx(ins + 10), ye + 22, 11, ORANGE, anchor="right", valign="middle")
    sx.text(f"The other {len(srcl)} characters of the line, and every other line, stay as written.", 14, ye + 46, 11,
            DIM, valign="middle")
    sx.text(f"The edit is made only if the call on line {LINE} still reads as it did in the run; otherwise: run it again.",
            14, ye + 64, 11, DIM, valign="middle")
