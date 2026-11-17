from splinx import draw as sx

REFS = r"""
@article{watson2023, author = {Watson, Joseph L. and Juergens, David and Baker, David},
  title = {De novo design of protein structure and function with {RFdiffusion}}, journal = {Nature},
  year = 2023, volume = 620, pages = {1089--1100}}
@article{jumper2021, author = {Jumper, John and Evans, Richard and Hassabis, Demis},
  title = {Highly accurate protein structure prediction with {AlphaFold}}, journal = {Nature},
  year = 2021, volume = 596, pages = {583--589}}
@inproceedings{vaswani2017, author = {Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  title = {Attention is all you need}, booktitle = {Advances in Neural Information Processing Systems}, year = 2017}
"""

ITEMS = ["Diffusion generates backbones", "\tConditioned on motifs", "Prediction checks the designs",
         "Attention throughout"]

with sx.doc("text-citations-and-bibliography-slide", 480, 270):
    s = sx.session()
    s.ex("bib.import", text=REFS)
    s.ex("bib.setStyle", style="apa")                  # author–date: (Watson et al., 2023)
    body = s.ex("text.create", x=30, y=78, text="\n".join(ITEMS), size=12, color="#16143C",
                area={"width": 420, "height": 130})["id"]
    s.ex("text.list.set", ids=[body], kind="bullet")   # Type › Lists › Bulleted List; the tab nests an item
    s.ex("text.setFormat", ids=[body], spaceAfter=5)
    text = "\n".join(ITEMS)
    for item, key in [("Attention throughout", "vaswani2017"), ("Prediction checks the designs", "jumper2021"),
                      ("Diffusion generates backbones", "watson2023")]:
        s.ex("text.insertCitation", id=body, keys=[key], at=text.index(item) + len(item))
    title = s.ex("text.create", x=30, y=50, text="Generative protein design", size=20, font="Source Serif 4",
                 color="#16143C")["id"]
    # Type › Insert Footnote…: the mark on the title, the note at the foot of the artboard
    s.ex("text.insertFootnote", id=title, note="After the 2023 special issue; figures redrawn.")
