"""Markers from Python: set, move, list, remove; words of the narration as markers that expressions read."""
import pytest

from splinx import draw as sx
from splinx.anim import keys, markers


def test_markers_drive_expressions_and_follow_the_narration(tmp_path):
    with sx.doc("markers", 120, 80, out=str(tmp_path)):
        ball = sx.circle(60, 20, 6, fill="#3B5BDB", stroke=None)
        assert markers.set("drop", 1.0) == [{"t": 1.0, "name": "drop"}]
        keys.expression(ball, "y", "linear(since('drop'), 0, 1, 0, 40)")
        assert keys.value_at(ball, "y", 1.5) == pytest.approx(20.0)
        markers.set("drop", 2.0)
        assert keys.value_at(ball, "y", 1.5) == pytest.approx(0.0)
        s = sx.session()
        s.ex("narration.add", text="First the agent, then the tool.")
        line = s.ex("narration.list")["lines"][0]["id"]
        assert markers.from_narration({line: 3.0}) == {"words": 6, "lines": 1}
        keys.expression(ball, "x", "marker('tool')")
        at = keys.value_at(ball, "x", 0)
        markers.from_narration({line: 6.0})                      # re-voiced at half the speed
        assert keys.value_at(ball, "x", 0) == pytest.approx(2 * at)
        assert [m["name"] for m in markers.listing()] == ["drop"]
        assert len(markers.listing(words=True)) == 7
        assert markers.remove(words=True) == 6 and markers.remove("drop") == 1


def test_a_word_moved_by_hand_keeps_its_offset_through_re_voicing(tmp_path):
    with sx.doc("move-word", 120, 80, out=str(tmp_path)):
        ball = sx.circle(60, 20, 6, fill="#3B5BDB", stroke=None)
        s = sx.session()
        s.ex("narration.add", text="First the agent, then the tool.")
        line = s.ex("narration.list")["lines"][0]["id"]
        markers.from_narration({line: 3.0})
        keys.expression(ball, "x", "marker('tool')")
        at = keys.value_at(ball, "x", 0)
        r = markers.move_word("tool", by=0.25)
        assert r["moved"] == 1 and r["shift"] == pytest.approx(0.25)
        assert keys.value_at(ball, "x", 0) == pytest.approx(at + 0.25)
        markers.from_narration({line: 6.0})                      # re-voiced: the offset stays
        assert keys.value_at(ball, "x", 0) == pytest.approx(2 * at + 0.25)
        markers.move_word("tool", reset=True)
        assert keys.value_at(ball, "x", 0) == pytest.approx(2 * at)


def test_spans_tied_to_words_follow_a_re_voiced_line(tmp_path):
    with sx.doc("tied", 120, 80, out=str(tmp_path)):
        card = sx.rect(10, 10, 40, 30, fill="#3B5BDB", stroke=None)
        s = sx.session()
        s.ex("narration.add", text="Agent calls the agent tool.")
        line = s.ex("narration.list")["lines"][0]["id"]
        markers.from_narration({line: 3.0})
        span = keys.span(card, start=markers.at("tool", offset=-0.1))["spans"][0]
        first = span["in"]
        markers.from_narration({line: 6.0})                      # re-voiced at half the speed
        sp = s.ex("anim.span", ids=[card.id])["spans"][0]
        assert sp["in"] == pytest.approx(2 * (first + 0.1) - 0.1)
        keys.expression(card, "x", "marker('agent', 1, 'case') - marker('agent', 2)")
        assert keys.value_at(card, "x", 0) == pytest.approx(0.0)  # the lower-case one is the second "agent"
