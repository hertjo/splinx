# Examples for splinx.deck.webstyle: the look of an HTML presentation from a deck.

# %% deck_style
from splinx import draw as sx
from splinx.deck.webstyle import deck_style

# the settings the HTML player reads, here drawn as the title slide and a content slide it would show
st = deck_style({"palette": "forest", "title": "Diffusion on graphs", "subtitle": "Heat, random walks and Laplacians",
                 "presenter": "A. Author", "affiliation": "Institute of Mathematics", "date": "May 2026"})
c = st["palette"]
with sx.doc("deck-webstyle-deck-style", 560, 190):
    for k, x in enumerate([20, 290]):
        sx.rect(x, 20, 250, 141, fill=c["bg"], stroke=c["hair"], width=1)
    sx.text(st["title"], 34, 80, 15, color=c["title"], weight="bold")
    sx.text(st["subtitle"], 34, 98, 9, color=c["muted"])
    sx.text(st["presenter"], 34, 124, 9, color=c["ink"], weight="bold")
    sx.text(st["meta"], 34, 138, 7, color=c["muted"])
    sx.rect(290, 20, 250, 26, fill=c["band"], stroke=None)
    sx.text("The graph Laplacian", 300, 37, 10, color=c["header"], italic=True)
    sx.text("L = D − A has the constants in its kernel", 300, 70, 8, color=c["ink"])
    sx.circle(304, 86, 2, fill=c["main"], stroke=None)
    sx.text("heat flows from hot to cold", 312, 89, 8, color=c["main"])
    sx.text(st["footer"], 300, 155, 6, color=c["muted"])
    if st["numbers"]:
        sx.text("2 / 12", 532, 155, 6, anchor="right", color=c["muted"])
    sx.text("title slide", 145, 178, 8, anchor="center", color="#6B6878")
    sx.text("header bar, footer and slide numbers", 415, 178, 8, anchor="center", color="#6B6878")
