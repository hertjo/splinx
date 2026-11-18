"""splinx.spell: checking strings and drawings, suggestions, the custom dictionary and Change All."""
import pytest

from splinx import Session
from splinx import draw as sx
from splinx import spell


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def test_check_a_string_and_latex():
    issues = spell.check("Teh rate of chnage is is small")
    assert [(i["word"], i["kind"]) for i in issues] == [("Teh", "misspelled"), ("chnage", "misspelled"), ("is", "repeated")]
    assert issues[1]["suggestions"][0]["word"] == "change"
    assert [i["word"] for i in spell.check(r"\int f \,dx \text{for evrey } x", latex=True)] == ["evrey"]


def test_check_a_drawing_and_change_all():
    with sx.doc("spell-test", 300, 120):
        sx.session().ex("text.create", x=10, y=30, text="The colour of the colour bar", size=12)
        found = spell.check_drawing()
        assert [i["word"] for i in found] == ["colour", "colour"]   # British spelling, US dictionary
        assert found[0]["source"] == "text" and found[0]["suggestions"][0]["word"] == "color"
        assert spell.change_all("colour", "color") == 2
        assert spell.check_drawing() == []


def test_custom_dictionary_and_suggestions():
    assert not spell.is_correct("Splinx")
    assert spell.add_words("Splinx") == ["Splinx"]
    assert spell.is_correct("Splinx")
    assert any(s["word"] == "Splinx" for s in spell.suggest("Splinks"))
    assert spell.remove_words("Splinx") == []
    assert spell.languages()[0]["code"] == "en_US"
