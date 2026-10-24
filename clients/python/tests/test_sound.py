"""Sound in animations: sx.sound and sx.voiceover clips on a sequence, Anim(audio=…), mixed into exports' audio."""
import shutil
import subprocess

import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx

pytestmark = pytest.mark.skipif(not (shutil.which("ffmpeg") and shutil.which("ffprobe")), reason="needs ffmpeg")


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def tone(path, seconds, hz=440):
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", f"sine=frequency={hz}:duration={seconds}",
                    "-c:a", "pcm_s16le", str(path)], check=True)
    return str(path)


def loudness(path, step=0.1):
    """RMS of the file's audio per ``step`` seconds (mono, 8 kHz)."""
    raw = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", str(path), "-ac", "1", "-ar", "8000", "-f", "s16le", "-"],
                         capture_output=True, check=True).stdout
    a = np.frombuffer(raw, np.int16).astype(float)
    n = int(8000 * step)
    return np.array([np.sqrt(np.mean(a[i:i + n] ** 2)) for i in range(0, len(a) - n + 1, n)])


def dot(seq):
    c = lambda: sx.circle(10, 10, 4, fill="#1EAAF3", stroke=None)  # noqa: E731
    seq.add(c)
    return c


def test_a_voiceover_holds_the_sequence_until_it_has_spoken(engine):
    vo = tone(engine / "vo.wav", 1.5)
    seq = sx.Sequence()
    c = dot(seq)
    with seq.voiceover(vo, "A dot moves.") as d:
        assert d == pytest.approx(1.5, abs=0.01)
        seq.play(sx.MoveTo(c, by=(20, 0)), duration=0.5)
    seq.play(sx.MoveTo(c, by=(-20, 0)), duration=0.5)
    assert seq.duration == pytest.approx(2.0, abs=0.01), "the 0.5 s move waits out the 1.5 s line, then 0.5 s more"
    assert [s["label"] for s in seq.segments][1] == "voiceover"
    (s,) = seq.sounds
    assert s["start"] == 0 and s["end"] == pytest.approx(1.5, abs=0.01) and s["text"] == "A dot moves."
    # animations that outlast the narration: no wait added
    seq2 = sx.Sequence()
    c2 = dot(seq2)
    with seq2.voiceover(vo):
        seq2.play(sx.MoveTo(c2, by=(20, 0)), duration=2.0)
    assert seq2.duration == pytest.approx(2.0, abs=0.01)


def test_sounds_are_mixed_into_the_mp4_where_they_play(engine):
    seq = sx.Sequence()
    c = dot(seq)
    seq.wait(0.5)
    seq.sound(tone(engine / "ping.wav", 0.3, 880))  # at 0.5 s
    seq.play(sx.MoveTo(c, by=(20, 0)), duration=1.5)
    a = sx.Anim("clip", 64, 36, seq, fps=10, audio={"path": tone(engine / "bed.wav", 0.4, 220), "start": 1.4, "volume": 0.5})
    assert [round(s["start"], 2) for s in a.sounds] == [0.5, 1.4]
    path = a.mp4(scale=1)
    streams = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_type,duration", "-of", "csv=p=0", path],
                             capture_output=True, text=True, check=True).stdout.split()
    assert any(s.startswith("audio") for s in streams), streams
    rms = loudness(path)
    assert len(rms) == pytest.approx(20, abs=1), "the audio lasts as long as the animation (2 s)"
    on = rms > 0.1 * rms.max()
    assert not on[:4].any() and on[5:8].all(), f"silent until the ping at 0.5 s: {np.round(rms).tolist()}"
    assert on[14:18].all() and not on[19:].any(), f"the soundtrack clip from 1.4 to 1.8 s: {np.round(rms).tolist()}"
    webm = a.webm(scale=1, bg="#FFFFFF")
    codecs = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_name", "-of", "csv=p=0", webm],
                            capture_output=True, text=True, check=True).stdout.split()
    assert "opus" in codecs, codecs


def test_bad_sounds_say_why(engine):
    seq = sx.Sequence()
    with pytest.raises(FileNotFoundError):
        seq.sound(engine / "missing.wav")
    with pytest.raises(ValueError):
        seq.sound(tone(engine / "a.wav", 0.2), volume=-1)
    with pytest.raises(ValueError, match="unknown keys"):
        sx.Anim("x", 10, 10, seq, audio={"path": str(engine / "a.wav"), "when": 2})
