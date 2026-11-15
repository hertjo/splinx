from splinx import draw as sx

# sx.Write on an equation of 8 glyphs, drawn with the library's own Write at four moments (left), and the windows
# it gives each glyph (right): glyph i starts i * lag * span after the first, each runs for span of the whole, its
# outline traced over the first 60 % of its window and its fill fading in over the last half.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
US = [0.25, 0.45, 0.65, 0.85]
N, LAG = 8, 0.2                      # Write's default lag: min(0.2, 4 / n)
SPAN = 1 / (1 + LAG * (N - 1))
GX, GW, GY, RH = 360, 290, 36, 22    # the windows' chart


def eq_at(y):
    def eq():
        sx.tex("$a^2 + b^2 = c^2$", 80, y, 30, INK)
    return eq


with sx.doc("bg-write-stagger", 680, 262):
    for r, u in enumerate(US):
        y = 62 + 52 * r
        sx.Write(eq_at(y)).draw(u)
        sx.tex(f"$u = {u:g}$", 20, y - 6, 13, DIM)
    X = lambda u: GX + GW * u
    names = ["a", "2", "+", "b", "2", "=", "c", "2"]
    for i in range(N):
        y = GY + RH * i
        a = i * LAG * SPAN
        sx.rect(X(a), y, GW * SPAN * 0.6, 7, fill="#EEF1FB", stroke=BLUE, width=1)
        sx.rect(X(a + SPAN * 0.5), y + 9, GW * SPAN * 0.5, 7, fill="#FDF0E7", stroke=ORANGE, width=1)
        sx.text(names[i], GX - 12, y + 8, 13, INK, anchor="right", valign="middle")
    yb = GY + RH * N + 4
    sx.line(X(0), yb, X(1), yb, stroke=INK, width=0.9)
    for u in US:
        sx.line(X(u), GY - 6, X(u), yb, stroke=DIM, width=0.8, dash=[2, 2])
        sx.text(f"{u:g}", X(u), GY - 14, 13, DIM, anchor="center")
    for u in (0, 1):
        sx.line(X(u), yb, X(u), yb + 4, stroke=INK, width=0.9)
        sx.text(str(u), X(u), yb + 18, 13, DIM, anchor="center")
    sx.tex("$u$", X(1) + 8, yb + 4, 13, INK)
    sx.rect(X(0.22), yb + 26, 14, 7, fill="#EEF1FB", stroke=BLUE, width=1)
    sx.text("outline traced", X(0.22) + 20, yb + 30, 13, INK, valign="middle")
    sx.rect(X(0.66), yb + 26, 14, 7, fill="#FDF0E7", stroke=ORANGE, width=1)
    sx.text("fill fades in", X(0.66) + 20, yb + 30, 13, INK, valign="middle")
