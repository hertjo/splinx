"""Pronunciation from a recording: splinx.anim.phonemes and sx.pronounce(recording=…)."""
import itertools
import math
import os

import numpy as np
import pytest

from splinx import draw as sx
from splinx.anim import phonemes, speech


def _brute_ctc(p, seq):
    """p(seq | frames) by summing every frame path that collapses to seq."""
    T, V = p.shape
    total = 0.0
    for path in itertools.product(range(V), repeat=T):
        if phonemes.collapse(path) == list(seq):
            total += math.prod(p[t, s] for t, s in enumerate(path))
    return total


def test_ctc_decoding_and_likelihood():
    assert phonemes.collapse([0, 3, 3, 0, 3, 2, 2, 0]) == [3, 3, 2], "repeats merge, a blank between keeps both"
    rng = np.random.default_rng(4)
    p = rng.random((5, 3))
    p /= p.sum(1, keepdims=True)
    for seq in ([1], [1, 2], [2, 2], [1, 2, 1]):
        assert math.isclose(math.exp(phonemes.ctc_logp(np.log(p), seq)), _brute_ctc(p, seq), rel_tol=1e-9)


def _frames(spans, n, labels, floor=1e-4):
    """Log-probabilities that say symbol k over each (k, start, end) frame span and blank elsewhere."""
    lp = np.full((n, len(labels)), math.log(floor))
    lp[:, 0] = math.log(0.9)
    for k, a, b in spans:
        lp[a:b] = math.log(floor)
        lp[a:b, k] = math.log(0.9)
    return lp - np.log(np.exp(lp).sum(1, keepdims=True))


def test_alignment_finds_each_symbol():
    lp = _frames([(1, 2, 5), (2, 7, 9), (1, 9, 10)], 12, ["", "a", "b"])
    assert phonemes.collapse(lp.argmax(1)) == [1, 2, 1]
    assert phonemes.align(lp, [1, 2, 1]) == [(2, 5), (7, 9), (9, 10)]


def test_the_default_guides_only_where_the_sound_allows():
    labels = ["", "l", "ɑː", "m", "ə", "ɛ"]
    # heard "l ɑː m ɛ"; the last vowel is nearly as likely to be ə
    lp = _frames([(1, 1, 3), (2, 4, 8), (3, 9, 11), (5, 12, 15)], 17, labels)
    lp[12:15, 4] = lp[12:15, 5] - 0.3
    heard = phonemes.collapse(lp.argmax(1))
    assert heard == [1, 2, 3, 5]
    assert phonemes.towards(lp, heard, [1, 2, 3, 4]) == [1, 2, 3, 4], "a cheap change towards the default is taken"
    # a default that the sound contradicts (an extra syllable, another vowel) is not
    assert phonemes.towards(lp, heard, [5, 1, 1, 2, 3, 2]) == heard


def test_stress_and_spaces_for_the_voice():
    # stress carried over from the default where the vowels match
    assert phonemes.marks(phonemes.split("kuːbɚnɛtiːz"), "kˌuːbɚnˈɛɾiːz", [0] * 9) == "kˌuːbɚnˈɛtiːz"
    # the same vowels, a schwa for the r-coloured one: still the default's stress
    assert phonemes.marks(phonemes.split("kuːbənɛtiz"), "kˌuːbɚnˈɛɾiːz", [5, 0, 0, 0, 0, 0, 0, 0, 0]) == "kˌuːbənˈɛtiz"
    # a different vowel takes no mark from the default; the loudest vowel takes the main stress
    assert phonemes.marks(["l", "ɑː", "m", "ə"], "ˈɛl lˌæ mˈɑː", [0, 3, 0, 1]) == "lˈɑːmə"
    # spaces between words only for a phrase, where the default has them
    two = phonemes.split("joʊhɑnəshɛɹtɚ")
    assert phonemes.marks(two, "dʒˈoʊhænz hˈɜːɾɚ", [1] * len(two), words=2) == "jˈoʊhɑnəs hɛɹtɚ"
    assert " " not in phonemes.marks(["l", "æ", "m", "ɑː"], "ˈɛl lˌæ mˈɑː", [0, 1, 0, 2], words=1)
    assert phonemes.split("ʤˈiː") == ["dʒ", "ˈ", "iː"]
    # said differently from the default: stress from the recording only, an open final vowel is a schwa and the
    # stressed open "a" the voices' "ɑː"
    assert phonemes.marks(["l", "a", "m", "a"], "ˈɛl lˌæ mˈɑː", [0, 3, 0, 1]) == "lˈɑːmə"
    # a final vowel as strong as the stressed one stays (but takes no stress copied from the default)
    assert phonemes.marks(["l", "a", "m", "ɑː"], "ˈɛl lˌæ mˈɑː", [0, 3, 0, 2.9]) == "lˈɑːmɑː"
    assert phonemes.to_voice(["oːɹ", "n̩"]) == "ɔːrən".replace("r", "ɹ")


def test_pronounce_from_a_recording(monkeypatch, tmp_path):
    monkeypatch.setattr(speech, "_SCRIPT_LEXICON", [])
    wav = tmp_path / "llama.wav"
    wav.write_bytes(b"RIFF")
    calls = []

    def fake(path, written=None, lang="en-us", tau=phonemes.TAU):
        calls.append((path, written))
        return {"ipa": "lˈɑːmə", "heard": "lɑːmə", "default": "ˈɛl lˌæ mˈɑː", "phonemes": [], "seconds": 0.41}

    monkeypatch.setattr(phonemes, "recognise", fake)
    lex = sx.pronounce("LLaMA", recording=str(wav))
    assert calls == [(str(wav), "LLaMA")]
    assert lex == [{"written": "LLaMA", "ipa": "lˈɑːmə", "source": "recording", "file": str(wav), "seconds": 0.41}]
    # a respelling for the other voices can come with it; an ipa given wins over the recording's
    lex = sx.pronounce("LLaMA", "lahma", ipa="lˈɑːmɐ", recording=str(wav))
    assert lex[0]["spoken"] == "lahma" and lex[0]["ipa"] == "lˈɑːmɐ" and lex[0]["source"] == "recording"
    with pytest.raises(FileNotFoundError):
        sx.pronounce("GPT", recording=str(tmp_path / "missing.wav"))
    with pytest.raises(ValueError):
        sx.pronounce(r"v(\d+)", recording=str(wav), kind="regex")


@pytest.mark.skipif(not phonemes.ready() or speech._neural() is None, reason="needs the phoneme recogniser")
def test_a_person_saying_llama():
    # a real recording (the owner saying "LLaMA" as "LAH-muh"): the stress stays on the first syllable and the final
    # vowel short, though the voice's default spells the letters with the stress on the last ("ˈɛl lˌæ mˈɑː")
    r = phonemes.recognise(os.path.join(os.path.dirname(__file__), "data", "pronounce-llama.wav"), "LLaMA")
    assert r["ipa"] == "lˈɑːmə", r
    assert r["heard"].startswith("l") and 0.3 < r["seconds"] < 1.5


@pytest.mark.skipif(not phonemes.ready() or speech._neural() is None or not speech._kokoro_ready(),
                    reason="needs the phoneme recogniser and the neural voice")
def test_a_word_said_by_another_voice_comes_back(tmp_path):
    # the British voice says "Nguyen" as "win"; recognised with the default reading as a guide, the word keeps "w…n"
    import soundfile as sf
    k = speech._kokoro()
    audio, rate = k.create("wˈɪn", voice="bm_george", is_phonemes=True, lang="en-gb")
    path = str(tmp_path / "win.wav")
    sf.write(path, audio, rate)
    r = phonemes.recognise(path, "Nguyen")
    assert r["default"].startswith("n") and r["ipa"].startswith("w") and r["ipa"].endswith("n")
    assert "ˈ" in r["ipa"] and 0.15 < r["seconds"] < 0.8
    assert [p["phoneme"] for p in r["phonemes"]][0] == "w"
    assert all(a["end"] <= b["start"] + 1e-9 for a, b in zip(r["phonemes"], r["phonemes"][1:]))
    # said as the voice would say it, a word comes back as the voice's own spelling
    audio, rate = k.create(r["default"], voice="af_heart", is_phonemes=True, lang="en-us")
    sf.write(path, audio, rate)
    assert phonemes.recognise(path, "Nguyen")["ipa"] == r["default"]
    assert 0.8 <= phonemes.pace(0.4, "wˈɪn") <= 1.25
