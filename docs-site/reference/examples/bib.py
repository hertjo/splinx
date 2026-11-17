"""Examples for the bib.* commands: a document's works, the citation style and the live reference list."""

REFS = r"""@article{watson2023, author = {Watson, Joseph L. and Juergens, David and Baker, David},
  title = {De novo design of protein structure and function with {RFdiffusion}}, journal = {Nature},
  year = 2023, volume = 620, pages = {1089--1100}, doi = {10.1038/s41586-023-06415-8}}
@article{jumper2021, author = {Jumper, John and Evans, Richard and Hassabis, Demis},
  title = {Highly accurate protein structure prediction with {AlphaFold}}, journal = {Nature},
  year = 2021, volume = 596, pages = {583--589}, doi = {10.1038/s41586-021-03819-2}}
@misc{ho2020, author = {Ho, Jonathan and Jain, Ajay and Abbeel, Pieter},
  title = {Denoising Diffusion Probabilistic Models}, year = 2020, eprint = {2006.11239}, archivePrefix = {arXiv}}
"""

CAPTION = "Backbones sampled by a diffusion model, then refined by structure prediction."
SERIF = {"font": "Source Serif 4", "color": "#16143C"}

FIXTURES = {
    "bib-works": [
        (None, "file.new", {"width": 360, "height": 220}),
        (None, "bib.import", {"text": REFS}),
    ],
    "bib-cited": [
        (None, "file.new", {"width": 360, "height": 220}),
        (None, "bib.import", {"text": REFS}),
        ("caption", "text.create", {"x": 20, "y": 30, "text": CAPTION, "size": 10, **SERIF,
                                    "area": {"width": 320, "height": 30}}),
        (None, "text.insertCitation", {"id": "$caption", "keys": ["jumper2021"], "at": len(CAPTION) - 1}),
        (None, "text.insertCitation", {"id": "$caption", "keys": ["watson2023", "ho2020"],
                                       "at": CAPTION.index(",")}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {
    "bib-works": "a document whose bibliography holds three works (watson2023, jumper2021, ho2020)",
    "bib-cited": "a document with those three works and a caption citing all of them",
}

EXAMPLES = {
    "bib.import": {"title": "Import BibTeX", "picture": False, "calls": [
        ("bib.import", {"text": REFS})]},
    "bib.add": {"title": "Add a work by hand", "fixture": "bib-works", "picture": False, "calls": [
        ("bib.add", {"entry": {"id": "song2021", "type": "paper-conference",
                               "title": "Score-based generative modeling through stochastic differential equations",
                               "author": [{"family": "Song", "given": "Yang"}, {"family": "Ermon", "given": "Stefano"}],
                               "issued": {"date-parts": [[2021]]}, "container-title": "ICLR"}})]},
    "bib.addDoi": {"title": "Add a work by its DOI", "fixture": "bib-works", "picture": False, "calls": [
        ("bib.addDoi", {"doi": "10.1038/nature14539", "entry": {
            "type": "article-journal", "title": "Deep learning", "container-title": "Nature",
            "author": [{"family": "LeCun", "given": "Yann"}, {"family": "Bengio", "given": "Yoshua"},
                       {"family": "Hinton", "given": "Geoffrey"}],
            "issued": {"date-parts": [[2015]]}, "volume": "521", "page": "436-444"}})]},
    "bib.update": {"title": "Correct a title and rename the key", "fixture": "bib-cited", "calls": [
        ("bib.update", {"key": "ho2020", "set": {"title": "Denoising diffusion probabilistic models",
                                                 "container-title": "NeurIPS"}, "newKey": "ho2020ddpm"}),
        ("bib.insertList", {"x": 20, "y": 80, "width": 320, "size": 8, **SERIF})]},
    "bib.remove": {"title": "Delete a cited work: its citation shows the key", "fixture": "bib-cited", "calls": [
        ("bib.remove", {"keys": ["jumper2021"]})]},
    "bib.list": {"title": "Search the works", "fixture": "bib-cited", "picture": False, "calls": [
        ("bib.list", {"query": "nature 2021"})]},
    "bib.get": {"title": "One work as CSL-JSON", "fixture": "bib-works", "picture": False, "calls": [
        ("bib.get", {"key": "jumper2021"})]},
    "bib.setStyle": {"title": "Switch to author–date", "fixture": "bib-cited", "calls": [
        ("bib.setStyle", {"style": "apa"}),
        ("bib.insertList", {"x": 20, "y": 80, "width": 320, "size": 8, **SERIF})]},
    "bib.styles": {"title": "The citation styles", "fixture": "bib-works", "picture": False, "calls": [
        ("bib.styles", {})]},
    "bib.format": {"title": "Format citations without placing them", "fixture": "bib-works", "picture": False,
                   "calls": [("bib.format", {"citations": [["jumper2021"], ["watson2023", "ho2020", "jumper2021"]],
                                             "style": "ieee"})]},
    "bib.export": {"title": "The works as CSL-JSON", "fixture": "bib-works", "picture": False, "calls": [
        ("bib.export", {})]},
    "bib.insertList": {"title": "The reference list under a caption", "fixture": "bib-cited", "calls": [
        ("bib.insertList", {"x": 20, "y": 80, "width": 320, "size": 8, **SERIF})]},
}
