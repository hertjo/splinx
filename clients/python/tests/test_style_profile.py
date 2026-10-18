"""The house style agents work with (style.json): read by sx.style_profile() and sx.Palette.profile()."""
import json
from pathlib import Path

from splinx import draw as sx

DEFAULT = Path(__file__).resolve().parents[3] / "crates/engine/src/agent/style.json"


def test_the_default_profile_reads_by_name(tmp_path, monkeypatch):
    monkeypatch.setenv("SPLINX_STYLE", str(DEFAULT))
    p = sx.style_profile()
    assert p.palette["navy"] == "#0500B5" and p.backgrounds["midnight"] == "#08072A"
    assert any("orange" in a for a in p.avoid) and p.rules and p.fonts
    pal = sx.Palette.profile()
    assert pal.navy == "#0500B5" and pal.night == "#0B0A1F" and pal.violet == "#6B67EE"


def test_the_support_folder_and_bad_files(tmp_path, monkeypatch):
    monkeypatch.delenv("SPLINX_STYLE", raising=False)
    monkeypatch.setenv("SPLINX_SUPPORT_DIR", str(tmp_path))
    assert sx.style_profile().palette == {} and sx.style_profile().path is None
    (tmp_path / "style.json").write_text(json.dumps({"palette": {"ink": "#abcdef", "bad": "red"}, "rules": "one"}))
    p = sx.style_profile()
    assert p.palette == {"ink": "#ABCDEF"} and p.rules == ["one"] and p.path == tmp_path / "style.json"
    (tmp_path / "style.json").write_text("{not json")
    assert sx.style_profile().palette == {}
