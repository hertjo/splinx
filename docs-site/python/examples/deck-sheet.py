# Examples for splinx.deck.sheet: the printable swatch sheet of a deck palette.

# %% preview
from splinx import draw as sx
from splinx.deck.sheet import preview

# roles, figure colours and the WCAG contrast checks of a palette derived from one colour
p = sx.deck.palette(main="#1D4F91")
preview(p, "navy-sheet.png", title="Derived from #1D4F91", scale=0.75)
