"""sx.help / splinx.help.resolve find a name wherever it lives: on sx, in any pack (chem.FoldFunnel is not on sx),
through the short import names (sm, sp, chem), and say where a lookup stopped when nothing has it."""
import pytest

from splinx import draw as sx
from splinx.help import packs_with, resolve


def test_names_in_any_pack_resolve():
    from splinx.chem.funnel import FoldFunnel
    from splinx.math.domain import colorize, domain_color
    from splinx.math.prob.ot import sinkhorn
    assert resolve("FoldFunnel") is FoldFunnel, "a pack-only name, not on sx"
    assert resolve("chem.FoldFunnel") is FoldFunnel and resolve("splinx.chem.FoldFunnel") is FoldFunnel
    assert resolve("FoldFunnel.draw") is FoldFunnel.draw
    assert resolve("sm.domain_color") is domain_color and resolve("sx.math.domain.colorize") is colorize
    assert resolve("sinkhorn") is sinkhorn and resolve("sp.sinkhorn") is sinkhorn
    assert resolve("sx.Plot.heat") is sx.Plot.heat and resolve("Plot.heat") is sx.Plot.heat


def test_misses_say_where_and_what_is_close():
    with pytest.raises(LookupError, match=r"No `FoldFunel` in splinx .* Closest: `FoldFunnel`"):
        resolve("FoldFunel")
    with pytest.raises(LookupError, match=r"No `hea` in Plot\. Closest: `heat`"):
        resolve("sx.Plot.hea")
    with pytest.raises(LookupError, match=r"`FoldFunnel` is in splinx\.chem"):
        resolve("sm.FoldFunnel")
    assert packs_with("FoldFunnel") == ["chem"]


def test_a_miss_says_where_for_tools():
    from splinx.help import HelpMiss
    with pytest.raises(HelpMiss) as e:
        resolve("sm.FoldFunnel")
    assert (e.value.at, e.value.missing, e.value.packs) == ("splinx.math", "FoldFunnel", ["chem"])
    assert "domain_color" in e.value.names
    with pytest.raises(HelpMiss) as e:
        resolve("FoldFunel")
    assert e.value.missing == "FoldFunel" and "FoldFunnel" in e.value.names and e.value.packs == []


def test_help_takes_a_name(capsys):
    text = sx.help("FoldFunnel")
    assert text.startswith("FoldFunnel(f, grid") and capsys.readouterr().out == text
    assert sx.help("NoSuchThing").startswith("No `NoSuchThing`")
    assert sx.help("anim").startswith("ANIM") or "Anim" in sx.help("anim"), "pack sheets still win"
