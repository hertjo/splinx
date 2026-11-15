# Examples for splinx.deck.cli: the deck subcommands of python -m splinx.

# %% add_parser
import argparse
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.deck.cli import add_parser

# add "deck" (palette, new, build) to a program's own command line, then run one of its commands
ap = argparse.ArgumentParser(prog="tool")
add_parser(ap.add_subparsers(dest="cmd", required=True))
argv = ["deck", "palette", "--brand", "Riverside College", "--colors", "#0E7A6D,#F2B134", "--card", "card.png"]
a = ap.parse_args(argv)
a.fn(a)                                           # prints the Markdown table, writes card.png
with sx.doc("deck-cli-add-parser", 520, 190):
    sx.text("$ tool " + " ".join(f'"{x}"' if " " in x or "," in x else x for x in argv), 10, 16, 8,
            color="#3B3950")
    sx.image(np.asarray(Image.open("card.png").convert("RGB")), 10, 28, 500, 144, smooth=True)
