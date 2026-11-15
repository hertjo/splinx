# Examples for splinx.deck.brand: a deck palette from an organisation's brand colours.

# %% brand_palette
from splinx import draw as sx

# two brand colours, primary first; the missing accents are filled near the brand's own hues
p = sx.deck.brand_palette(["#A31F34", "#8A8B8C"], name="Northfield Institute", mode="light")
print(p.markdown())
p.card("northfield-palette.png")
