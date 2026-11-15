from splinx import draw as sx

# A reply read aloud while it streams in, simulated with the speaker's rules (ported from the voice crate): the
# text is cut at the last sentence end or paragraph break at least 40 characters in, never inside a code block;
# each cut piece loses its code, tables and maths and is split into sentences of at least 40 characters; one
# thread makes each sentence's sound while the one before plays, and an eighth of a second of silence follows
# each. Streaming speed, synthesis time and speaking rate are illustrative.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
MIN = 40
REPLY = ("I made the title larger and moved it up a little. The legend now sits below the plot, out of the way.\n\n"
         "```python\nsx.text('Results', 40, 30, 24)\nsx.legend(items, 40, 260)\n```\n\n"
         "Tell me if the colours should change as well.")

def boundary(buf):
    fence, best, line_start = False, None, True
    for i, ch in enumerate(buf):
        if line_start and buf[i:].lstrip(" ").startswith("```"):
            fence = not fence
        line_start = ch == "\n"
        if not fence and i >= MIN:
            end = ch in ".!?" and i + 1 < len(buf) and buf[i + 1] in " \n"
            para = ch == "\n" and buf[i + 1:i + 2] == "\n"
            if end or para:
                best = i + 1
    return best

def speakable(md):
    out, fence = [], False
    for line in md.split("\n"):
        if line.strip().startswith("```"):
            fence = not fence
            continue
        if not fence:
            out.append(line)
    return " ".join(" ".join(out).split())

def split(text):
    out, cur = [], ""
    for i, ch in enumerate(text):
        cur += ch
        end = ch in ".!?:" and (i + 1 == len(text) or text[i + 1].isspace())
        if end and len(cur.strip()) >= MIN:
            out.append(cur.strip())
            cur = ""
    if cur.strip():
        out.append(cur.strip())
    return out

CHUNK, EVERY = 6, 0.1      # characters per streamed piece, seconds between pieces
sentences, buf, t = [], "", 0.0
pos = 0
while pos < len(REPLY):
    buf += REPLY[pos:pos + CHUNK]
    pos += CHUNK
    t += EVERY
    cut = boundary(buf)
    if cut:
        sentences += [(t, s) for s in split(speakable(buf[:cut]))]
        buf = buf[cut:]
stream_end = t
sentences += [(t, s) for s in split(speakable(buf))]
code_from = REPLY.index("```") / CHUNK * EVERY
code_to = (REPLY.rindex("```") + 3) / CHUNK * EVERY

made, played, synth_free, play_free = [], [], 0.0, 0.0
for ready, s in sentences:
    a = max(ready, synth_free)
    b = a + 0.35 + 0.004 * len(s)
    synth_free = b
    p0 = max(b, play_free)
    p1 = p0 + len(s) / 15.0
    play_free = p1 + 0.125
    made.append((a, b))
    played.append((p0, p1))

X0, U = 150, 46
with sx.doc("bg-voice-sentences", 700, 210):
    rows = [(40, "reply streams in"), (92, "sound made"), (144, "playing")]
    for y, lab in rows:
        sx.text(lab, X0 - 14, y, 13, INK, anchor="right", valign="middle")
    sx.rect(X0, 32, U * stream_end, 16, fill="#EEF1FB", stroke=BLUE, width=1.0)
    sx.rect(X0 + U * code_from, 32, U * (code_to - code_from), 16, fill="#E4E6EE", stroke=DIM, width=1.0)
    sx.text("code", X0 + U * (code_from + code_to) / 2, 64, 13, DIM, anchor="center", valign="middle")
    for k, ((ready, s), (a, b), (p0, p1)) in enumerate(zip(sentences, made, played)):
        sx.line(X0 + U * ready, 26, X0 + U * ready, 54, stroke=ORANGE, width=1.4)
        sx.rect(X0 + U * a, 84, U * (b - a), 16, radius=2, fill="#FDF0E7", stroke=ORANGE, width=1.0)
        sx.rect(X0 + U * p0, 136, U * (p1 - p0), 16, radius=2, fill="#FDF0E7", stroke=ORANGE, width=1.0)
        sx.text(str(k + 1), X0 + U * (p0 + p1) / 2, 144, 13, INK, anchor="center", valign="middle")
    sx.line(X0, 182, X0 + U * 11, 182, stroke=INK, width=0.9)
    for s in range(0, 12):
        sx.line(X0 + U * s, 182, X0 + U * s, 186, stroke=INK, width=0.9)
        if s % 2 == 0:
            sx.text(str(s), X0 + U * s, 200, 13, DIM, anchor="center")
    sx.text("s", X0 + U * 11 + 8, 186, 13, DIM, valign="middle")
