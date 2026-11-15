import math
import os
from splinx import draw as sx

deck = os.path.abspath("lecture")
sx.deck.new(deck, title="Diffusion on a lattice", presenter="A. Researcher", sample=False,
            slides=[{"title": "Spreading in time",
                     "body": r"\centering\includegraphics[height=0.72\textheight]{figs/decks-deck-view.pdf}"}])
sx.deck.use(os.path.join(deck, "palette.json"))     # figures in the deck's colours

xs = [i / 20 for i in range(-80, 81)]
with sx.doc("decks-deck-view", 260, 170, out=os.path.join(deck, "figs")):
    P = sx.Plot(20, 20, 220, 130, (-4, 4), (0, 0.85))
    P.frame(xt=[(-2, "-2"), (0, "0"), (2, "2")], yt=[], grid=False)
    for t, col in [(0.1, "#1EAAF3"), (0.4, "#6B67EE"), (1.2, "#C9C6FF")]:
        P.line(xs, [math.exp(-x * x / (4 * t)) / math.sqrt(4 * math.pi * t) for x in xs], col=col, w=1.4)

sx.deck.build(deck, only="pdf")     # build/<slug>.pdf: open it with File › Open Deck…
