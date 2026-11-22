"""Script tools for explainer videos: contact sheets at chosen times, built-in effect sounds, the script's own
pronunciations, a measured narration pace, and text widths that count spaces."""
import os
import shutil
import wave

import pytest

from splinx import Session, plaintext
from splinx import draw as sx
from splinx.anim import speech


@pytest.fixture
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def test_spaces_have_a_width():
    w = plaintext.textw(" ", 12)
    assert w > 2, "a space is as wide as the font says, not 0"
    assert plaintext.textw("a ", 12) == pytest.approx(plaintext.textw("a", 12) + w, abs=0.05)
    assert plaintext.textw("  ", 12) == pytest.approx(2 * w, abs=0.05)
    assert plaintext.textw("a b", 12) == pytest.approx(plaintext.textw("a ", 12) + plaintext.textw("b", 12), abs=0.3)


def test_stills_at_chosen_times(engine):
    from PIL import Image
    seq = sx.Sequence()
    dot = lambda: sx.circle(20, 25, 10, fill="#3B5BDB", stroke=None)  # noqa: E731
    seq.add(dot)
    seq.play(sx.MoveTo(dot, by=(60, 0)), duration=1.0)
    a = sx.Anim("dot", 100, 50, seq, fps=11)  # 11 frames: 0.1 s apart
    r = a.stills(times=[0, 0.5, 1.0], folder=str(engine / "f"), cols=3)
    assert r["frames"] == [1, 6, 11] and r["times"] == pytest.approx([0, 0.5, 1.0])
    assert os.path.isfile(r["sheet"]) and len(r["files"]) == 3
    sheet = Image.open(r["sheet"])
    assert sheet.width > 3 * 100 and sheet.height > 50
    # the dot moves right between the first and the last still
    first, last = (Image.open(f).convert("L") for f in (r["files"][0], r["files"][2]))
    assert first.getpixel((20, 25)) < 128 and last.getpixel((80, 25)) < 128 and last.getpixel((20, 25)) > 200
    assert a.stills(frames="1,last", sheet=False, folder=str(engine / "g"))["frames"] == [1, 11]
    with pytest.raises(Exception, match="sheet"):
        a.stills(times=[0], sheet=False)


def test_effect_sounds_by_name(engine):
    p = sx.effect_sound("chime")
    with wave.open(p) as w:
        assert w.getframerate() == 48000 and w.getnframes() / 48000 == pytest.approx(2.2, abs=0.05)
    assert sx.effect_sound("chime") == p, "made once, then cached"
    with pytest.raises(ValueError, match="whoosh"):
        sx.effect_sound("boom")
    seq = sx.Sequence()
    seq.sound("whoosh")
    seq.sound("builtin:click", offset=0.0)
    assert [os.path.basename(s["path"]).split("-")[0] for s in seq.sounds] == ["whoosh", "click"]


def test_script_pronunciations(monkeypatch):
    monkeypatch.setattr(speech, "_SCRIPT_LEXICON", [])
    monkeypatch.setenv("SPLINX_LEXICON", '[{"written": "DDPM", "spoken": "dee dee"}, {"written": "SDE", "spoken": "S D E"}]')
    sx.pronounce("DDPM", "D D P M")
    sx.pronounce("Kokoro", ipa="kˈOkəɹO")
    lex = speech.lexicon()
    assert {"written": "SDE", "spoken": "S D E"} in lex
    assert [e for e in lex if e["written"] == "DDPM"] == [{"written": "DDPM", "spoken": "D D P M"}], "the script's wins"
    from splinx.anim.lexicon import respell
    assert respell("the DDPM update", lex)[0] == "the D D P M update"
    assert sx.pronounce("Kokoro") == [{"written": "DDPM", "spoken": "D D P M"}], "no spelling removes the entry"
    with pytest.raises(ValueError):
        sx.pronounce("x", "y", kind="phoneme")


@pytest.mark.skipif(speech._neural() is None or not speech._kokoro_ready(), reason="needs the neural voice")
def test_a_measured_pace():
    text = "A diffusion model learns to undo noise, one small step at a time, until a clear picture is left."
    for target in (140, 190):
        got = speech.wpm(speech.speak(text, "af_heart", wpm=target))
        assert got == pytest.approx(target, rel=0.025)


@pytest.mark.skipif(not shutil.which("ffmpeg"), reason="needs ffmpeg")
def test_a_script_export_ducks_the_music_and_levels_the_mix(engine):
    import subprocess

    import numpy as np

    def tone(path, hz, seconds, amp):
        t = np.arange(int(48000 * seconds)) / 48000
        with wave.open(str(path), "wb") as w:
            w.setnchannels(1), w.setsampwidth(2), w.setframerate(48000)
            w.writeframes((amp * 32767 * np.sin(2 * np.pi * hz * t)).astype("<i2").tobytes())

    voice, music = engine / "voice.wav", engine / "music.wav"
    tone(voice, 2000, 1.0, 0.3)
    tone(music, 110, 4.0, 0.3)
    seq = sx.Sequence()
    seq.wait(1.5)
    with seq.voiceover(str(voice), "A line."):
        seq.wait(0.1)
    seq.wait(1.4)
    out = sx.Anim("mix", 64, 36, seq, fps=10, audio={"path": str(music), "volume": 0.5}).mp4(str(engine / "mix.mp4"), scale=1)
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", out, "-f", "s16le", "-ac", "1", "-ar", "48000", "-"],
                         capture_output=True, check=True).stdout
    y = np.frombuffer(raw, "<i2") / 32768

    def level(a, b, hz):
        seg = y[int(a * 48000):int(b * 48000)]
        t = np.arange(len(seg)) / 48000
        return abs(np.dot(seg, np.exp(-2j * np.pi * hz * t))) * 2 / len(seg)

    before, under = level(0.3, 1.2, 110), level(1.8, 2.3, 110)
    assert under < before * 10 ** (-6 / 20), f"music ducked under the voice: {before:.3f} → {under:.3f}"
    assert level(1.8, 2.3, 2000) > 0.05, "the voice is there"
    assert np.abs(y).max() < 10 ** (-0.9 / 20), "under the ceiling"
