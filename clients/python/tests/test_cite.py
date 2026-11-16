"""Citations in figures: sx.bibliography, sx.cite markers in sx.text and sx.tex, sx.references, and the deck's
numbering shared through its .bbl."""
import json

import pytest

from splinx import Session
from splinx import bib as _cite
from splinx import draw as sx
from splinx.morph import capture

BIB = r"""
@article{smith2021, author = {Smith, Jane and M{\"u}ller, J{\"o}rg and Lee, Kim}, title = {Diffusion models for protein design},
  journal = {Nature}, year = 2021, volume = 600, pages = {123--130}}
@inproceedings{doe2019, author = {Doe, John}, title = {Attention is not all you need}, booktitle = {Proceedings of NeurIPS},
  year = 2019, pages = {1--10}}
@book{knuth1984, author = {Knuth, Donald E.}, title = {The {\TeX}book}, publisher = {Addison-Wesley}, year = 1984}
"""


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None
    _cite.reset()


def test_bibliography_reads_a_file_and_cite_makes_markers(tmp_path):
    p = tmp_path / "refs.bib"
    p.write_text(BIB)
    keys = sx.bibliography(str(p))
    assert sorted(keys) == ["doe2019", "knuth1984", "smith2021"]
    assert sx.cite("smith2021") == "{cite:smith2021}"
    assert sx.cite("a", "b") == sx.cite("a, b") == sx.cite(["a", "b"]) == "{cite:a,b}"
    with pytest.raises(ValueError):
        sx.cite()


def test_citations_number_by_first_appearance():
    sx.bibliography(BIB)
    assert _cite.resolve(f"Seen {sx.cite('knuth1984')}.") == [("Seen ", False), ("[1]", False), (".", False)]
    assert _cite.resolve(sx.cite("smith2021", "knuth1984"))[0] == ("[1,2]", False)
    # The same citation drawn again (an animation's next frame) keeps its number.
    assert _cite.resolve(sx.cite("knuth1984"))[0] == ("[1]", False)
    assert sx.citations() == ["knuth1984", "smith2021"]


def test_text_sets_citations_in_line_or_raised():
    sx.bibliography(BIB, style="apa")
    plain = sx.textw("Shown (Knuth, 1984).", 10)
    w = []
    capture(lambda: w.append(sx.text(f"Shown {sx.cite('knuth1984')}.", 10, 20, 10)))
    w = w[0]
    assert w == pytest.approx(plain, rel=1e-6)
    _cite.reset()
    sx.bibliography(BIB, style="nature")
    w2 = []
    items = capture(lambda: w2.append(sx.text(f"Shown{sx.cite('knuth1984')}.", 10, 40, 10))).items
    w2 = w2[0]
    # The number drawn smaller and higher than the text.
    tops = [it.bbox()[1] for it in items]
    assert min(tops) < 40 - 7.5
    # A raised number: narrower than the same digit at full size.
    assert w2 < sx.textw("Shown1.", 10)


def test_tex_labels_get_the_citation_as_text():
    sx.bibliography(BIB)
    assert _cite.tex_resolve(r"Flow " + sx.cite("doe2019", "smith2021", "knuth1984")) == "Flow [1--3]"
    assert _cite.tex_resolve(r"$x$ " + sx.cite("doe2019")) == "$x$ [1]"
    assert _cite.tex_resolve(r"$x " + sx.cite("doe2019") + "$") == r"$x \text{[1]}$"
    _cite.reset()
    sx.bibliography(BIB, style="nature")
    assert _cite.tex_resolve("Flow" + sx.cite("knuth1984")) == r"Flow\textsuperscript{1}"


def test_references_list_the_cited_works_in_the_document(tmp_path):
    sx.bibliography(BIB)
    with sx.doc("refs", 400, 300):
        sx.text(f"A {sx.cite('knuth1984')} and {sx.cite('doe2019')}", 10, 20, 10)
        rid = sx.references(10, 60, 300, size=8).id
        ses = sx.session()
        t = ses.ex("text.getRange", id=rid)["text"]
        assert t.split("\n")[0].startswith("[1]\tKnuth DE."), t
        assert t.split("\n")[1].startswith("[2]\tDoe J."), t
        # The drawing's document keeps the bibliography (opened in the app, it can cite the works).
        assert ses.ex("bib.list")["total"] == 3
    assert (tmp_path / "refs.pdf").exists()


def test_a_deck_bbl_fixes_the_numbers(tmp_path):
    bbl = tmp_path / "main.bbl"
    bbl.write_text("\\begin{thebibliography}{3}\n\\bibitem[{Smith et~al.}(2021)]{smith2021} x\n"
                   "\\bibitem[Doe(2019)]{doe2019} y\n\\bibitem{knuth1984} z\n\\end{thebibliography}\n")
    sx.bibliography(BIB, order=str(bbl))
    assert _cite.resolve(sx.cite("knuth1984"))[0] == ("[3]", False)
    assert _cite.resolve(sx.cite("smith2021"))[0] == ("[1]", False)


def test_citing_needs_a_bibliography():
    _cite._STATE["text"] = None
    with pytest.raises(RuntimeError):
        _cite.resolve(sx.cite("x"))
    assert json.dumps(_cite.__all__)


def test_deck_text_turns_markers_into_cite():
    from splinx.deck.frames import frame_tex
    from splinx.deck.generator import _tex_escape
    assert _tex_escape("As shown " + sx.cite("smith2021", "doe2019") + " & more") == r"As shown \cite{smith2021,doe2019} \& more"
    tex = frame_tex("Results", ["Fast " + sx.cite("knuth1984")])
    assert r"\item Fast \cite{knuth1984}" in tex
    assert r"\cite{doe2019}" in frame_tex("R", "Plain " + sx.cite("doe2019"))
