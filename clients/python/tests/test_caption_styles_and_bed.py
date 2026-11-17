"""The app's caption styles burned into frames, and the music bed looped through the holds (as the app plays them)."""
from splinx.anim import export as e


def _cue(text, start, per):
    words = [{"text": w, "start": start + i * per, "end": start + i * per + 0.8 * per} for i, w in enumerate(text.split())]
    return {"start": start, "end": words[-1]["end"], "text": text, "words": words}


STYLE = {"color": "#ffffff", "highlightColor": "#7c8cff", "dimColor": "#8c8c8c"}


def test_pop_on_with_word_highlight_lights_the_spoken_word():
    cues = [_cue("The forward process\nadds noise.", 0.0, 0.4)]
    lines, slide = e._caption_shown(cues, 0.85, {**STYLE, "mode": "popOn", "highlight": "word"})
    assert slide == 0.0
    assert lines[0] == [("The", "#ffffff"), ("forward", "#ffffff"), ("process", "#7c8cff")]
    assert [c for _, c in lines[1]] == ["#8c8c8c", "#8c8c8c"]
    assert e._caption_shown(cues, 5.0, {**STYLE, "mode": "popOn"})[0] == []


def test_paint_on_reveals_words_and_roll_up_scrolls_lines():
    cues = [_cue("The forward process\nadds noise.", 0.0, 0.4), _cue("Then more.", 2.2, 0.4)]
    lines, _ = e._caption_shown(cues, 0.85, {**STYLE, "mode": "paintOn"})
    assert [c is not None for _, c in lines[0]] == [True, True, True] and all(c is None for _, c in lines[1])
    lines, slide = e._caption_shown(cues, 2.25, {**STYLE, "mode": "rollUp"})
    assert len(lines) == e.ROLL_LINES and lines[-1][0][0] == "Then" and 0 < slide < 1


def test_without_word_timing_words_share_the_cue_by_characters():
    rows = e._cue_lines({"start": 0.0, "end": 2.0, "text": "aa bb\ncc dd", "words": []})
    starts = [a for row in rows for _, a in row]
    assert starts == sorted(starts) and starts[0] == 0.0 and starts[-1] < 2.0


def test_the_bed_loops_with_a_crossfade_and_fades_out_at_the_end():
    bed = [{"kind": "music", "start": 0.0, "end": 30.0, "path": "x", "offset": 0.0, "volume": 1.0}]
    out = e._bed(bed, {"loop": True, "crossfade": 2.0, "fadeOut": 3.0}, 70.0, 30.0)
    assert [(c["start"], c["end"]) for c in out] == [(0.0, 30.0), (28.0, 58.0), (56.0, 70.0)]
    assert out[1]["fade_in"] == 2.0 and out[0]["fade_out"] == 2.0 and out[-1]["fade_out"] == 3.0 and out[-1]["cut"]
    # not looping: it plays once; a bed that stopped long before the animation's end (a sting) is never looped
    assert len(e._bed(bed, {"loop": False, "crossfade": 2.0, "fadeOut": 3.0}, 70.0, 30.0)) == 1
    assert len(e._bed(bed, {"loop": True, "crossfade": 2.0, "fadeOut": 3.0}, 70.0, 50.0)) == 1


def test_narrate_takes_the_apps_captions_and_music():
    a = e.Anim(name="t", W=320, H=180, duration=4.0)
    cues = [_cue("Hello there.", 0.5, 0.3)]
    a.narrate({"clips": [], "captions": {"cues": cues, "style": {"mode": "paintOn"}, "mode": "burn"},
               "music": {"loop": False, "crossfade": 1.0, "fadeOut": 2.0}})
    assert a.captions[0]["text"] == "Hello there." and a.captions[0]["words"][1]["text"] == "there."
    assert a._styled["mode"] == "paintOn" and a._music == {"loop": False, "crossfade": 1.0, "fadeOut": 2.0}
    b = e.Anim(name="u", W=320, H=180, duration=4.0)
    b.narrate({"clips": [], "captions": {"cues": cues, "mode": "none"}})
    assert b.captions == []


def test_webvtt_carries_word_timestamps():
    cues = [_cue("Hello there,\nworld.", 1.0, 0.25)]
    v = e._captions_text(cues, "vtt", words=True)
    assert "00:00:01.000 --> " in v and "Hello <00:00:01.250>there,\n<00:00:01.500>world." in v
    assert "<" not in e._captions_text(cues, "srt", words=True)
