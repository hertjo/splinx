# Examples for splinx.deck.card: a compact swatch card of a deck palette.

# %% card
from splinx import draw as sx
from splinx.deck.card import card

# a dark palette derived from one colour, as a 900 x 260 card (PNG, or SVG by the extension)
p = sx.deck.palette(main="#E39AF0", theme="dark")
card(p, "plum-card.png")
