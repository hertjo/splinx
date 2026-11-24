"""Word times moved onto where the words are heard: speech.onset_times and the words files that use it."""
import json
import os
import wave

import numpy as np
import pytest

from splinx import storage
from splinx.anim import speech

RATE = 24000


def speechlike(spans, length):
    """A voice-like sound: a buzz (harmonics of 140 Hz) inside each (start, end), silence elsewhere."""
    t = np.arange(int(length * RATE)) / RATE
    x = np.zeros_like(t)
    buzz = sum(np.sin(2 * np.pi * 140 * h * t) / h for h in range(1, 8))
    for a, b in spans:
        i, j = int(a * RATE), int(b * RATE)
        ramp = np.minimum(1, np.minimum(np.arange(j - i), np.arange(j - i)[::-1]) / (0.004 * RATE))
        x[i:j] = 0.3 * buzz[i:j] * ramp
    return x


# four words after pauses (clean onsets) and two run on from the word before (no pause, so no onset of their own)
HEARD = [(0.20, 0.45), (0.45, 0.70), (0.90, 1.20), (1.40, 1.62), (1.62, 1.90), (2.20, 2.60)]
SOUNDS = [(0.20, 0.70), (0.90, 1.20), (1.40, 1.90), (2.20, 2.60)]
LATE = 0.04


def test_clean_onsets_are_taken_and_the_rest_move_by_the_median():
    x = speechlike(SOUNDS, 3.0)
    model = [(a + LATE + 0.005 * (k % 3), b + LATE) for k, (a, b) in enumerate(HEARD)]
    got = speech.onset_times(x, RATE, model)
    for k in (0, 2, 3, 5):  # after a pause: on the sound's onset, within one 5 ms step
        assert abs(got[k][0] - HEARD[k][0]) <= 0.0051, (k, got[k])
    # run-on words: moved by the median offset of the line, so close to where they're heard
    for k in (1, 4):
        assert abs(got[k][0] - HEARD[k][0]) <= 0.012, (k, got[k])
    # ends move by the median too, stay after their start and before the next start
    assert all(abs(b - (mb - LATE)) <= 0.012 for (_, b), (_, mb) in zip(got, model))
    assert all(a <= b <= n for (a, b), (n, _) in zip(got, got[1:] + [(9, 9)]))


def test_an_onset_far_from_the_rest_is_not_taken():
    # a short burst 100 ms before word 3 (like a stop's release after a pause): far from the line's median offset, so
    # word 3 keeps its own onset and the burst is ignored
    sounds = SOUNDS[:2] + [(1.30, 1.31)] + SOUNDS[2:]
    x = speechlike(sounds, 3.0)
    model = [(a + LATE, b + LATE) for a, b in HEARD]
    got = speech.onset_times(x, RATE, model)
    assert abs(got[3][0] - HEARD[3][0]) <= 0.0051
    # with word 3 itself running on (no pause before it), the burst is its only onset: too far off, the median wins
    x = speechlike(SOUNDS[:2] + [(1.30, 1.31), (1.33, 1.90), (2.20, 2.60)], 3.0)
    got = speech.onset_times(x, RATE, model)
    assert abs(got[3][0] - HEARD[3][0]) <= 0.012


def test_silence_or_no_onsets_keep_the_times():
    times = [(0.1, 0.2), (0.3, 0.6)]
    assert speech.onset_times(np.zeros(RATE), RATE, times) == times
    assert speech.onset_times(np.zeros(10), RATE, times) == times
    assert speech.onset_times(speechlike([(0.0, 1.0)], 1.0), RATE, []) == []
    # one sound from 0.1 s on: its onset is far from both words, so nothing moves
    assert speech.onset_times(speechlike([(0.1, 1.0)], 1.0), RATE, [(0.5, 0.6), (0.6, 0.9)]) == [(0.5, 0.6), (0.6, 0.9)]


def test_it_is_deterministic_and_scale_free():
    x = speechlike(SOUNDS, 3.0)
    model = [(a + LATE, b + LATE) for a, b in HEARD]
    once = speech.onset_times(x, RATE, model)
    assert once == speech.onset_times(x * 1000, RATE, model) == speech.onset_times(x, RATE, model)


def write_wav(path, x):
    with wave.open(str(path), "wb") as f:
        f.setnchannels(1), f.setsampwidth(2), f.setframerate(RATE)
        f.writeframes((np.clip(x, -1, 1) * 32767).astype("<i2").tobytes())


@pytest.fixture
def cache(tmp_path, monkeypatch):
    monkeypatch.setenv(storage.CACHE_ENV, str(tmp_path / "cache"))
    folder = storage.cache_dir(speech.KIND)
    os.makedirs(folder, exist_ok=True)
    return folder


def test_words_files_hold_the_heard_starts_and_old_ones_are_moved_once(cache, tmp_path):
    x = speechlike(SOUNDS, 3.0)
    model = [(a + LATE, b + LATE) for a, b in HEARD]
    written = [{"written": f"w{k}", "spoken": f"w{k}"} for k in range(len(HEARD))]
    p = os.path.join(cache, "line.wav")
    write_wav(p, x)
    speech._write_words(p, written, model)
    w = speech.words(p)
    assert abs(w[0]["start"] - 0.20) <= 0.0051 and w[0]["model"] == round(model[0][0], 4)
    # a line made before: its words file has the model's times only; read once, it is rewritten with the heard ones
    old = os.path.join(cache, "old.wav")
    write_wav(old, x)
    with open(old + ".words.json", "w") as f:
        json.dump([{"text": f"w{k}", "start": a, "end": b} for k, (a, b) in enumerate(model)], f)
    first = speech.words(old)
    assert abs(first[2]["start"] - 0.90) <= 0.0051
    with open(old + ".words.json") as f:
        assert json.load(f) == first
    assert speech.words(old) == first
    # a recording's own words file, outside the cache, is never rewritten
    mine = tmp_path / "take.wav"
    write_wav(mine, x)
    data = [{"text": f"w{k}", "start": a, "end": b} for k, (a, b) in enumerate(model)]
    (tmp_path / "take.wav.words.json").write_text(json.dumps(data))
    assert speech.words(str(mine)) == data
