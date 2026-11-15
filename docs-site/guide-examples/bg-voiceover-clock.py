from splinx import draw as sx

# Two narration blocks starting at t0. Top: the animation ends first, so the picture holds until the line has been
# spoken and the clock moves to t0 + d. Bottom: the animation runs longer, and the clock moves to t_a.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
X0, U = 80, 92  # page x of t0, pt per second

def row(y, anim, speech):
    t1 = max(anim, speech)
    sx.rect(X0, y - 26, U * anim, 16, fill="#EEF1FB", stroke=BLUE, width=1.2)
    sx.rect(X0, y - 6, U * speech, 16, fill="#FDF0E7", stroke=ORANGE, width=1.2)
    if anim < speech:
        sx.rect(X0 + U * anim, y - 26, U * (speech - anim), 16, fill=None, stroke=DIM, width=0.9, dash=[2, 2])
        sx.text("hold", X0 + U * (anim + speech) / 2, y - 18, 13, DIM, anchor="center", valign="middle")
    sx.line(X0 - 20, y + 22, X0 + U * 5.6, y + 22, stroke=INK, width=0.9)
    for t, lab in ((0, "$t_0$"), (anim, "$t_a$"), (speech, "$t_0 + d$")):
        sx.line(X0 + U * t, y + 18, X0 + U * t, y + 26, stroke=INK, width=0.9)
        sx.tex(lab, X0 + U * t, y + 42, 13, INK, anchor="center")
    sx.dot(X0 + U * t1, y + 22, 3.4, col=INK)
    sx.tex("$t_1$", X0 + U * t1 + 8, y + 14, 13, INK)
    sx.text("animation", X0 - 12, y - 18, 13, BLUE, anchor="right", valign="middle")
    sx.text("speech", X0 - 12, y + 2, 13, ORANGE, anchor="right", valign="middle")

with sx.doc("bg-voiceover-clock", 660, 220):
    row(48, 1.6, 3.4)
    row(158, 4.6, 2.6)
