# Examples for splinx.deck: the deck palettes, the Beamer theme and its swatch sheet.

# %% theme_file
import os
from splinx import draw as sx
import splinx.cs as cs

path = sx.deck.theme_file()                       # the theme inside the installed package
head = [l[1:].strip() for l in open(path, encoding="utf-8").read().splitlines()[2:6]]   # its usage comment
with sx.doc("deck-theme-file", 520, 150):
    sx.text(os.path.basename(path), 20, 28, 14, weight="bold")
    sx.text(f"{os.path.getsize(path) / 1000:.0f} kB, {sum(1 for _ in open(path))} lines", 20, 46, 10,
            color="#6B6878")
    cs.code("\n".join(head), 20, 66, 7.5, language="plain", numbers=False)

# %% install_theme
from splinx import draw as sx

# copy the theme next to a hand-written deck: it builds without Splinx
sx.deck.install_theme("hello")
colours = sx.deck.palette("teal").tex()          # \splinxset{theme=light,bg=FFFFFF,…}
open("hello/main.tex", "w").write(r"""\documentclass[aspectratio=169]{beamer}
\usetheme[style=band]{splinx}
""" + colours + r"""
\begin{document}
\begin{frame}{The theme on its own}
  \begin{theorem}[Pythagoras]
    In a right triangle, $a^2 + b^2 = c^2$.
  \end{theorem}
  \begin{definition}
    A triangle is \emph{right} when one of its angles is $90^\circ$.
  \end{definition}
\end{frame}
\end{document}
""")
print(sx.deck.build("hello", only="pdf", quiet=True))   # hello/build/hello.pdf, shown below

# %% preview
from splinx import draw as sx

# the printable swatch sheet of a palette: roles, figure series and contrast checks
sx.deck.preview("forest", "forest-palette.png", title="Deck palette: forest")
