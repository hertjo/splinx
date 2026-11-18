"""The command reference generator (docs-site/scripts/reference.py) writes example code and prose that stay right."""
import importlib.util
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[3] / "docs-site" / "scripts" / "reference.py"


@pytest.fixture(scope="module")
def ref():
    if not SCRIPT.exists():
        pytest.skip("no docs site in this checkout")
    spec = importlib.util.spec_from_file_location("docs_reference", SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def test_a_dollar_string_stays_a_string(ref):
    assert ref.py("$rect") == "rect", "a stored id is the variable"
    assert ref.py("$E = mc^2$") == '"$E = mc^2$"', "LaTeX is a string, not a variable"
    assert ref.py(r"$\sqrt{\pi}$") == r'"$\\sqrt{\\pi}$"'


def test_formulas_in_prose_keep_their_braces(ref):
    out = ref.esc("stops follow $e^{-r^2/2}$ → {changed} for `a{b}` <file>")
    assert "$e^{-r^2/2}$" in out
    assert r"\{changed\}" in out and "`a{b}`" in out and "&lt;file&gt;" in out
