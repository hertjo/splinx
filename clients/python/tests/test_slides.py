"""Slides: ``sx.slide`` marks where a slide begins; ``Sequence.slides`` / ``Anim.slides`` list them with the frames a
presentation holds, and the app's timeline receives them with ``script.timeline.begin``."""
import pytest

from splinx import Session
from splinx import draw as sx
from splinx.transitions import FadeIn, FadeOut, Sequence, _slide_frames, _slides_from_marks

from test_timeline import TimelineApp, live  # noqa: F401  (the fixture)


def dot(x=20):
    return lambda: sx.circle(x, 20, 6, fill="#0500b5", stroke=None)


def deck():
    a, b = dot(20), dot(60)
    q = Sequence()
    q.play(FadeIn(a), duration=1)              # before the first mark: slide 1
    q.slide("b")
    q.play(FadeIn(b), duration=2)
    q.slide("idle", loop=True)
    q.wait(1)
    q.slide("gone")
    q.play(FadeOut(a), FadeOut(b), duration=0.5)
    return q


def test_marks_split_the_sequence_into_slides():
    s = deck().slides
    assert [x["label"] for x in s] == ["Slide 1", "b", "idle", "gone"]
    assert [(x["start"], x["end"]) for x in s] == [(0, 1), (1, 3), (3, 4), (4, 4.5)]
    assert [x["loop"] for x in s] == [False, False, True, False]
    # the nearest frames at 30 fps over 4.5 s (135 frames, k at (k - 1) / 134 × 4.5 s)
    assert [(x["start_frame"], x["hold_frame"]) for x in s] == [(1, 31), (31, 90), (90, 120), (120, 135)]


def test_a_sequence_without_marks_has_no_slides():
    q = Sequence().play(FadeIn(dot()), duration=1)
    assert q.slides == []
    assert sx.Anim("plain", 100, 50, q).slides == []


def test_marks_at_the_start_together_and_at_the_end_make_no_empty_slides():
    q = Sequence().slide("first").slide("second").play(FadeIn(dot()), duration=1).slide("after the end")
    s = q.slides
    assert [(x["label"], x["start"], x["end"]) for x in s] == [("second", 0, 1)]


def test_only_marks_is_one_still_slide():
    q = Sequence().add(dot()).slide("still")
    assert [(x["label"], x["start_frame"], x["hold_frame"]) for x in q.slides] == [("still", 1, 1)]


def test_next_slide_is_slide():
    assert Sequence.next_slide is Sequence.slide
    assert sx.next_slide is sx.slide


def test_the_default_sequence_takes_marks():
    sx.sequence(reset=True)
    try:
        sx.play(FadeIn(dot()), duration=1)
        sx.next_slide("two", loop=True)
        sx.wait(1)
        assert [(x["label"], x["loop"]) for x in sx.sequence().slides] == [("Slide 1", False), ("two", True)]
    finally:
        sx.sequence(reset=True)


def test_anim_counts_frames_at_its_own_rate():
    a = sx.Anim("deck", 100, 50, deck(), fps=10)
    assert a.n_frames() == 45
    assert [(x["start_frame"], x["hold_frame"]) for x in a.slides] == [(1, 11), (11, 30), (30, 40), (40, 45)]
    assert a.slides_at(10)[-1]["hold_frame"] == 10


def test_anim_slides_for_a_scene_function():
    a = sx.Anim("fn", 100, 50, lambda t: None, duration=4, loop=False,
                slides=[2, {"at": 1, "label": "one", "loop": True}])
    s = a.slides
    assert [(x["label"], x["start"], x["end"], x["loop"]) for x in s] == [
        ("Slide 1", 0, 1, False), ("one", 1, 2, True), ("Slide 3", 2, 4, False)]
    with pytest.raises(ValueError):
        sx.Anim("bad", 10, 10, lambda t: None, slides=[-1])


def test_frames_of_a_looping_animation_wrap_onto_the_last_frame():
    s = _slide_frames([{"label": "a", "start": 0, "end": 2, "loop": False}], 60, 2, loop=True)
    assert (s[0]["start_frame"], s[0]["hold_frame"]) == (1, 60)
    assert _slides_from_marks([], 3) == []


def test_slides_go_to_the_app_with_the_timeline(live):  # noqa: F811
    app = TimelineApp(live)
    a = sx.Anim("deck", 100, 50, deck(), fps=4)
    n = a.preview()
    assert n == 18
    sent = app.begun["slides"]
    assert [(x["label"], x["hold_frame"], x["loop"]) for x in sent] == [
        ("Slide 1", 5, False), ("b", 12, False), ("idle", 16, True), ("gone", 18, False)]
    assert app.begun["segments"], "segments still sent"


def test_no_slides_key_without_marks(live):  # noqa: F811
    app = TimelineApp(live)
    sx.Anim("plain", 100, 50, Sequence().play(FadeIn(dot()), duration=1), fps=4).preview()
    assert "slides" not in app.begun
