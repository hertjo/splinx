from splinx import draw as sx

REFS = r"""
@article{watson2023, author = {Watson, Joseph L. and Juergens, David and Bennett, Nathaniel R. and Baker, David},
  title = {De novo design of protein structure and function with {RFdiffusion}}, journal = {Nature},
  year = 2023, volume = 620, pages = {1089--1100}, doi = {10.1038/s41586-023-06415-8}}
@article{jumper2021, author = {Jumper, John and Evans, Richard and Pritzel, Alexander and Hassabis, Demis},
  title = {Highly accurate protein structure prediction with {AlphaFold}}, journal = {Nature},
  year = 2021, volume = 596, pages = {583--589}, doi = {10.1038/s41586-021-03819-2}}
@misc{ho2020, author = {Ho, Jonathan and Jain, Ajay and Abbeel, Pieter},
  title = {Denoising Diffusion Probabilistic Models}, year = 2020, eprint = {2006.11239}, archivePrefix = {arXiv}}
"""

CAPTION = "Figure 1. Backbones sampled by a denoising diffusion model, then refined by structure prediction."

with sx.doc("text-citations-and-bibliography", 470, 250):
    s = sx.session()
    s.ex("bib.import", text=REFS)                     # Window › Bibliography › Import… (or Paste…)
    s.ex("bib.setStyle", style="numeric")              # [1], [1–3], a numbered list
    sx.rect(20, 18, 430, 92, fill="#EEF1F8", stroke=None)
    cap = s.ex("text.create", x=20, y=128, text=CAPTION, size=9.5, font="Source Serif 4", color="#16143C",
               area={"width": 430, "height": 30})["id"]
    # Type › Insert Citation… at the caret: after "prediction", then after "model" (numbered as they read)
    s.ex("text.insertCitation", id=cap, keys=["jumper2021"], at=CAPTION.rindex("."))
    s.ex("text.insertCitation", id=cap, keys=["watson2023", "ho2020"], at=CAPTION.index(","))
    # Type › Insert Bibliography: the cited works, numbered as cited, kept up to date
    s.ex("bib.insertList", x=20, y=168, width=430, size=8, font="Source Serif 4", color="#16143C")
