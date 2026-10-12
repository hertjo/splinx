"""jz.help() stays complete; labels with % and # work; LaTeX errors are short and say what's wrong."""
import pytest

from jonzier import draw as jz
from jonzier.tex import LatexError, escape, render


def test_the_sheet_mentions_every_public_name(capsys):
    text = jz.help()
    assert capsys.readouterr().out == text
    missing = [n for n in jz.__all__ if n not in text and n not in ("session", "use")]
    assert not missing, f"add to jonzier/help.py: {missing}"
    assert len(text.splitlines()) < 70, "keep it to one screen"


def test_help_on_one_object(capsys):
    text = jz.help(jz.Plot.heat)
    assert text.startswith("Plot.heat(self, arr, lo, hi") and "bottom row first" in text


def test_escape_only_unescaped_percent_and_hash():
    assert escape(r"50% of #3") == r"50\% of \#3"
    assert escape(r"already 50\% and \#") == r"already 50\% and \#"
    assert escape(r"$a & b$") == r"$a & b$"


def test_labels_with_percent_typeset_fully():
    whole = render(r"loss falls by 40% overall", 10)
    cut = render(r"loss falls by 40", 10)
    assert whole["width"] > cut["width"] + 20, "the text after % is kept"


def test_latex_errors_are_short_and_name_the_label():
    with pytest.raises(LatexError) as e:
        render(r"$\frac{1}{$", 10)
    msg = str(e.value)
    assert r"\frac{1}{" in msg and len(msg) < 400, msg
    with pytest.raises(LatexError, match="Undefined control sequence"):
        render(r"$\nosuchmacro x$", 10)
