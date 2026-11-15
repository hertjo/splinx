# Examples for splinx.deck.theme_use: figures drawn after sx.deck.use match the deck.

# %% use
import numpy as np
from splinx import draw as sx
import splinx.math as sm

x = np.linspace(-3, 3, 200)


def panel(x0, label):
    t = sm.math_theme()                                    # the math pack's colour roles, set by use()
    sx.rect(x0, 10, 220, 160, fill=t.bg, stroke=None)
    P = sx.Plot(x0 + 22, 36, 186, 118, (-3, 3), (-1.3, 1.3))
    P.frame(xt=[(-2, "-2"), (0, "0"), (2, "2")], yt=[(-1, "-1"), (0, "0"), (1, "1")])   # default colours
    P.line(x, np.sin(2 * x) * np.exp(-0.2 * x * x), col=t.sky, w=2)
    P.line(x, np.cos(2 * x) * np.exp(-0.2 * x * x), col=t.violet, w=2)
    sx.text(label, x0 + 110, 26, 10, anchor="center", color=t.ink)


with sx.doc("deck-theme-use", 470, 180):
    panel(10, "default look")
    with sx.deck.use("ember"):                             # restores the previous look when the block ends
        panel(240, 'inside sx.deck.use("ember")')

# %% current
from splinx import draw as sx

# the palette in use: None before any sx.deck.use, then the deck's
before = sx.deck.current()
sx.deck.use("teal")
p = sx.deck.current()
with sx.doc("deck-theme-current", 380, 140):
    sx.text(f"before use(): {before}", 20, 30, 10, color="#6B6878")
    sx.text(f'after use("teal"): {p.name}, {p.theme}', 20, 54, 10)
    for j, r in enumerate(["bg", "ink", "main", "accent", "title", "band", "muted"]):
        sx.rect(20 + j * 50, 70, 44, 36, radius=4, fill=getattr(p, r), stroke="#D9D6E0", width=0.5)
        sx.text(r, 42 + j * 50, 122, 8, anchor="center", color="#6B6878")
