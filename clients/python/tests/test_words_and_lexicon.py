"""Word timing, cues on words and pronunciation: splinx.anim.lexicon, speech.words / align, sx.at_word."""
import json
import os
import shutil
import subprocess
import wave

import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
from splinx.anim import lexicon, speech


def test_maths_is_read_aloud():
    r = lexicon.read_maths
    assert r(r"$\frac{dN}{dt} = -\lambda N$") == "d N over d t equals minus lambda N"
    assert r("ᾱ") == "alpha bar"
    assert r(r"$\bar\alpha_k$") == "alpha bar sub k"
    assert r("T_{1/2}") == "T one half"
    assert r("x^2") == "x squared"
    assert r(r"$x_t \mid x_0$") == "x sub t given x sub zero"
    assert r(r"\sqrt{2}") == "the square root of 2"


def test_respelling_keeps_each_spoken_word_on_its_written_word():
    entries = [{"written": "DDPM", "spoken": "D D P M"}, {"written": "Kokoro", "ipa": "kˈOkəɹO"},
               {"written": "score matching", "spoken": "score-matching"}, {"kind": "regex", "written": r"v(\d+)", "spoken": r"version \1"}]
    spoken, words = lexicon.respell("The DDPM uses ᾱ, score matching and Kokoro v2.", entries)
    assert spoken == "The D D P M uses alpha bar, score-matching and Kokoro version 2."
    assert [w["written"] for w in words] == "The DDPM uses ᾱ, score matching and Kokoro v2.".split()
    assert words[1]["spoken"] == "D D P M" and words[5]["spoken"] == "" and words[7]["ipa"] == "kˈOkəɹO"
    # case: a case-sensitive entry leaves other spellings alone; maths can be left as written
    assert lexicon.respell("ddpm DDPM", [{"written": "DDPM", "spoken": "D D P M", "case": True}])[0] == "ddpm D D P M"
    assert lexicon.respell("ᾱ", maths=False)[0] == "ᾱ"


def test_the_pronunciation_list_comes_from_the_app():
    os.environ["SPLINX_LEXICON"] = json.dumps([{"written": "DDPM", "spoken": "D D P M"}])
    try:
        assert speech.lexicon() == [{"written": "DDPM", "spoken": "D D P M"}]
    finally:
        del os.environ["SPLINX_LEXICON"]
    assert speech.lexicon() == []


@pytest.fixture
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def line(path, words):
    """A sound file with word timing beside it, as the neural voice leaves them."""
    with wave.open(str(path), "wb") as f:
        f.setnchannels(1), f.setsampwidth(2), f.setframerate(16000)
        f.writeframes(np.zeros(int(16000 * words[-1][2] + 1600), "<i2").tobytes())
    with open(f"{path}.words.json", "w") as f:
        json.dump([{"text": t, "start": a, "end": b} for t, a, b in words], f)
    return str(path)


@pytest.mark.skipif(not shutil.which("ffprobe"), reason="needs ffprobe")
def test_an_animation_starts_on_a_word(engine):
    p = line(engine / "l.wav", [("The", 0.1, 0.2), ("curve", 0.3, 0.6), ("appears", 0.7, 1.1), ("on", 1.2, 1.3),
                                ("lambda.", 1.45, 1.9)])
    seq = sx.Sequence()
    c = lambda: sx.circle(1, 1, 1)  # noqa: E731
    seq.add(c)
    with seq.voiceover(p, "The curve appears on lambda.") as d:
        assert d.word("lambda") == 1.45 and d.word("the curve") == 0.1 and d.word("lambda", end=True) == 1.9
        seq.play(sx.MoveTo(c, by=(5, 0)), duration=0.4, label="before")
        seq.at_word("lambda")
        seq.play(sx.MoveTo(c, by=(5, 0)), duration=0.3, label="on lambda")
        with pytest.raises(ValueError):
            d.word("gamma")
    labels = [(s["label"], round(s["start"], 3)) for s in seq.segments]
    assert labels[:3] == [("before", 0.0), ("until lambda", 0.4), ("on lambda", 1.45)]
    # past the word already: no wait
    seq2 = sx.Sequence()
    seq2.add(c)
    with seq2.voiceover(p, "The curve appears on lambda."):
        seq2.play(sx.MoveTo(c, by=(5, 0)), duration=1.6, label="long")
        seq2.at_word("curve")
    assert not any(s["label"].startswith("until") for s in seq2.segments)
    with pytest.raises(ValueError):
        seq2.at_word("curve")


def test_kokoro_words_are_exact(engine):
    if speech.engine("kokoro") is None or not speech._kokoro_ready():
        pytest.skip("the neural voice isn't installed")
    pytest.importorskip("onnx")
    p = speech.speak("The DDPM update uses ᾱ.", "af_heart", 160, lexicon=[{"written": "DDPM", "spoken": "D D P M"}])
    w = speech.words(p)
    assert [x["text"] for x in w] == ["The", "DDPM", "update", "uses", "ᾱ."]
    assert all(a["start"] < a["end"] <= b["start"] + 1e-6 for a, b in zip(w, w[1:]))
    # "D D P M" is four spoken letters: the written word takes far longer than "The"
    assert (w[1]["end"] - w[1]["start"]) > 3 * (w[0]["end"] - w[0]["start"])


def test_prose_stays_prose_and_more_maths_is_read():
    from splinx.anim.lexicon import respell
    # a hyphenated word is not a subtraction; "and/or" is not a fraction
    assert respell("the half-life is short")[0] == "the half-life is short"
    assert respell("a well-known and/or rule")[0] == "a well-known and/or rule"
    # a slash between symbols is "over", Unicode super- and subscripts are read, common fractions by name
    assert respell("dN/dt")[0] == "d N over d t"
    assert respell("σ² and x₀")[0] == "sigma squared and x sub zero"
    assert respell("1/2")[0] == "one half"
    assert respell(r"\vec{v}")[0] == "v vector"


def test_words_follow_their_phonemes_when_the_line_is_split_differently():
    # the line read as a whole says "on the" as one word and "a" as ɐ; read one by one they are ˈɔn, ðə and ˈeɪ
    from types import SimpleNamespace as NS
    alone = {"Pick": "pˈɪk", "a": "ˈeɪ", "point": "pˈɔɪnt", "on": "ˈɔn", "the": "ðə", "curve.": "kˈɜːv."}
    k = NS(tokenizer=NS(phonemize=lambda w, lang: alone[w]))
    said, t, timing = "pˈɪk ɐ pˈɔɪnt ɔnðə kˈɜːv.", 0.0, []
    for c in said:  # each phoneme 50 ms, a space 20 ms
        d = 0.02 if c == " " else 0.05
        timing.append(NS(phoneme=c, start=t, end=t + d))
        t += d
    starts = {}
    t = 0.0
    for i, c in enumerate(said):
        if c != " " and (i == 0 or said[i - 1] == " "):
            starts[len(starts)] = round(t, 4)
        t += 0.02 if c == " " else 0.05
    written = [{"written": w, "spoken": w} for w in alone]
    got = speech._word_times(k, "en-us", written, timing)
    s = [round(a, 4) for a, _ in got]
    assert s[0] == starts[0] and s[2] == starts[2] and s[5] == starts[4]  # Pick, point, curve: their own phonemes
    assert s[1] == round(starts[0] + 4 * 0.05, 4)                          # "a": the gap between Pick and point, ɐ's time
    assert s[3] == starts[3] and abs(s[4] - (starts[3] + 2 * 0.05)) < 1e-9  # "on the" split inside ɔnðə
    assert all(a <= b <= c for (a, b), (c, _) in zip(got, got[1:]))
