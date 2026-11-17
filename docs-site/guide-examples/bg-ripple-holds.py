from splinx import draw as sx

# Ripple retiming with the library's own Sequence: a line pinned to "spread" is 1.5 s longer than its segment.
# Extending the segment holds its last frame for 1.5 s (the wait labelled "narration hold" that the app's export
# inserts with Sequence.set_holds), and
# every later segment, sound and pinned line moves by the same amount; the animation's frames are not redrawn.
INK, DIM, FAINT, BLUE, AMBER, RED = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F", "#C8323F"
c = lambda: sx.circle(10, 10, 4)


def build(hold=0.0):
    s = sx.Sequence()
    s.add(c)
    s.play(sx.MoveTo(c, by=(10, 0)), duration=1.6, label="intro")
    s.play(sx.MoveTo(c, by=(10, 0)), duration=2.0, label="spread")
    if hold:
        s.wait(hold, label="narration hold")
    s.play(sx.MoveTo(c, by=(10, 0)), duration=1.4, label="settle")
    s.wait(1.0, label="hold")
    return s


before = build().segments
after = build(1.5).segments
X0, U = 120, 82
X = lambda t: X0 + U * t
LINE = 3.5                                       # the pinned line's length (s)


def row(y, segs, title):
    sx.text(title, X0 - 14, y + 11, 12, INK, anchor="right", valign="middle")
    for s in segs:
        held = s["label"] == "narration hold"
        sx.rect(X(s["start"]), y, U * (s["end"] - s["start"]) - 2, 22, fill="#F2F3F8" if held else "#EEF0FB",
                stroke=DIM if held else BLUE, width=0.7, dash=[2, 2] if held else None)
        sx.text("held" if held else s["label"], X((s["start"] + s["end"]) / 2), y + 11, 11, DIM if held else INK,
                anchor="center", valign="middle")


with sx.doc("bg-ripple-holds", 760, 300):
    row(40, before, "recorded")
    spread = next(s for s in before if s["label"] == "spread")
    sx.rect(X(spread["start"]), 74, U * LINE, 18, fill="#FBEBDD", stroke=AMBER, width=0.8)
    sx.text("pinned line, 3.5 s", X(spread["start"]) + 8, 83, 11, INK, valign="middle")
    over = X(spread["end"])
    sx.rect(over, 74, X(spread["start"] + LINE) - over, 18, fill="#F8DADD", stroke=RED, width=0.8)
    sx.text("1.5 s over", (over + X(spread["start"] + LINE)) / 2, 100, 10.5, RED, anchor="center", valign="top")
    row(170, after, "extended")
    sp2 = next(s for s in after if s["label"] == "spread")
    sx.rect(X(sp2["start"]), 204, U * LINE, 18, fill="#FBEBDD", stroke=AMBER, width=0.8)
    sx.text("fits", X(sp2["start"]) + 8, 213, 11, INK, valign="middle")
    for a, b in zip(before, [s for s in after if s["label"] != "narration hold"]):
        if b["start"] - a["start"] > 1e-6:
            sx.text(f"+{b['start'] - a['start']:.1f} s", X((b["start"] + b["end"]) / 2), 160, 10.5, DIM, anchor="center")
    end_a, end_b = before[-1]["end"], after[-1]["end"]
    sx.line(X0, 270, X(end_b) + 10, 270, stroke=INK, width=0.8)
    for t in range(0, int(end_b) + 1):
        sx.line(X(t), 266, X(t), 274, stroke=INK, width=0.8)
        sx.tex(f"${t}$", X(t), 290, 11, DIM, anchor="center")
    sx.text(f"length {end_a:.1f} s → {end_b:.1f} s", X(end_b), 250, 11, DIM, anchor="right")
