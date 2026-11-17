"""Sound in animations: sx.sound and sx.voiceover clips on a sequence, Anim(audio=…), mixed into exports' audio."""
import json
import os
import shutil
import subprocess

import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
from splinx.anim.export import CAPTION_GAP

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


LINE = ("A circle is the set of every point in the plane at the same distance from one point, its centre, "
        "and that distance is the radius.")


def test_voiceover_text_becomes_timed_caption_cues(engine):
    vo = tone(engine / "vo.wav", 6.0)
    seq = sx.Sequence()
    c = dot(seq)
    with seq.voiceover(vo, LINE):
        seq.play(sx.MoveTo(c, by=(20, 0)), duration=1)
    with seq.voiceover(tone(engine / "short.wav", 1.0), "Short."):
        pass
    a = sx.Anim("cap", 64, 36, seq, fps=10)
    cues = a.captions
    assert len(cues) == 3 and cues[-1]["text"] == "Short."
    assert all(len(line) <= 42 for q in cues for line in q["text"].split("\n"))
    assert all(len(q["text"].split("\n")) <= 2 for q in cues)
    # back to back but for the gap that lets a player show the change
    assert cues[0]["start"] == 0 and cues[1]["end"] == pytest.approx(6.0)
    assert cues[1]["start"] - cues[0]["end"] == pytest.approx(CAPTION_GAP)
    assert " ".join(" ".join(q["text"].split("\n")) for q in cues[:2]) == LINE, "every word, in order"
    srt = open(a.srt()).read()
    assert srt.startswith("1\n00:00:00,000 --> ") and "\n3\n00:00:06,000 --> 00:00:07,000\nShort.\n" in srt, srt
    assert open(a.vtt()).read().startswith("WEBVTT\n\n00:00:00.000 --> ")


def test_exports_carry_captions_as_a_track_or_burned_in(engine):
    def anim(**kw):
        seq = sx.Sequence()
        seq.background("#203040")
        with seq.voiceover(tone(engine / "vo.wav", 1.0), "Hello there."):
            pass
        seq.wait(1.0)
        return sx.Anim("cap", 240, 135, seq, fps=10, **kw)
    path = anim().mp4(scale=1)
    kinds = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_type,codec_name", "-of", "csv=p=0", path],
                           capture_output=True, text=True, check=True).stdout.split()
    assert "mov_text,subtitle" in kinds and "aac,audio" in kinds, kinds
    burned = anim(captions=True).mp4(scale=1, path=str(engine / "burned.mp4"))
    kinds = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0", burned],
                           capture_output=True, text=True, check=True).stdout.split()
    assert "subtitle" not in kinds, "drawn on the frames instead of a track"

    def bottom(path, sec):
        from PIL import Image
        png = str(engine / f"f{sec}.png")
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-ss", str(sec), "-i", path, "-frames:v", "1", png], check=True)
        im = np.asarray(Image.open(png).convert("L"), float)
        return im[int(im.shape[0] * 0.7):, :].max()
    assert bottom(burned, 0.5) > 200, "white caption text while it is spoken"
    assert bottom(burned, 1.5) < 120, "gone once the line has ended"


@pytest.mark.skipif(__import__("splinx.anim.speech", fromlist=["engine"]).engine("system") is None,
                    reason="no system speech engine")
def test_a_voiceover_without_a_file_speaks_its_text(engine, monkeypatch):
    from splinx.anim import speech
    monkeypatch.setenv("SPLINX_CACHE_DIR", str(engine / "cache"))
    monkeypatch.setattr(speech, "ENGINE", "system")
    seq = sx.Sequence()
    c = dot(seq)
    with seq.voiceover(text="One, two, three.") as d:
        assert 0.4 < d < 6, d
        seq.play(sx.MoveTo(c, by=(10, 0)), duration=0.2)
    (s,) = seq.sounds
    assert s["text"] == "One, two, three." and seq.duration == pytest.approx(d, abs=0.01)
    made = os.path.getmtime(s["path"])
    assert speech.speak("One, two, three.") == s["path"] and os.path.getmtime(s["path"]) == made, "from the cache"
    assert speech.speak("One, two, three.", rate=300) != s["path"], "another rate is another file"
    with pytest.raises(ValueError, match="text"):
        with seq.voiceover():
            pass
    with pytest.raises(ValueError, match="words a minute"):
        sx.narrator(rate=5)


def test_narration_picks_the_best_engine_installed(monkeypatch):
    from splinx.anim import speech
    monkeypatch.setattr(speech, "ENGINE", None)
    monkeypatch.setattr(speech, "_neural", lambda: "kokoro")
    monkeypatch.setattr(speech, "_system", lambda: "say")
    assert speech.engines() == ["kokoro", "say"]
    assert speech.engine() == "kokoro", "the neural voice when it is installed"
    assert speech.engine(voice="bm_george") == "kokoro" and speech.engine(voice="Daniel") == "say", "the voice's own"
    assert speech.engine("neural") == "kokoro" and speech.engine("system") == "say"
    monkeypatch.setattr(speech, "ENGINE", "system")
    assert speech.engine() == "say", "sx.narrator(engine=...) is kept"
    monkeypatch.setattr(speech, "ENGINE", None)
    monkeypatch.setattr(speech, "_neural", lambda: None)
    assert speech.engines() == ["say"] and speech.engine() == "say", "else the system's voice"
    assert speech.engine(voice="af_heart") is None
    with pytest.raises(RuntimeError, match=r"splinx\[voice\]"):
        speech.speak("Hello.", engine="kokoro")
    monkeypatch.setattr(speech, "_system", lambda: None)
    assert speech.engine() is None
    with pytest.raises(RuntimeError, match="no speech engine"):
        speech.speak("Hello.")
    with pytest.raises(ValueError, match="engine"):
        sx.narrator(engine="robot")
    sx.narrator()


def _neural_voice_ready():
    from splinx.anim import speech
    return speech._neural() is not None and speech._kokoro_ready()


@pytest.mark.skipif(not _neural_voice_ready(), reason="the neural voice (splinx[voice] and its model) isn't installed")
def test_the_neural_voice_speaks_a_line_at_its_rate(engine, monkeypatch):
    import wave

    from splinx.anim import speech
    models = speech.model_dir()
    monkeypatch.setattr(speech, "model_dir", lambda: models)  # the installed model; the lines in a fresh cache
    monkeypatch.setenv("SPLINX_CACHE_DIR", str(engine / "cache"))
    seq = sx.Sequence()
    with seq.voiceover(text="Half of them are left after one half-life.", voice="af_heart", rate=160) as d:
        assert 1.5 < d < 6, d
    (s,) = seq.sounds
    with wave.open(s["path"]) as w:
        assert w.getnchannels() == 1 and w.getframerate() == 24000
        a = np.frombuffer(w.readframes(w.getnframes()), "<i2") / 32768
    assert 0.1 < np.abs(a).max() < 0.999, "audible and not clipped"
    slow = sx.audio_duration(speech.speak("Half of them are left after one half-life.", "af_heart", 120))
    assert slow > d * 1.2, "a lower rate speaks slower"
    with pytest.raises(ValueError, match="neural voice"):
        speech.speak("Hello.", voice="xx_nobody", engine="kokoro")


def test_caption_cues_share_the_words_evenly():
    from splinx.anim.export import _cues
    # 85 characters: greedily that is two full lines and "is." alone on a third cue; cut at phrases, the second cue
    # starts after the comma
    line = "Each one has the same small chance of decaying in every second, however old it is."
    cues = _cues(line, 0.0, 4.0)
    assert len(cues) == 2, cues
    assert cues[0]["text"].replace("\n", " ").endswith("second,") and cues[1]["text"] == "however old it is."
    assert all(len(l) <= 42 for q in cues for l in q["text"].split("\n"))
    assert " ".join(q["text"].replace("\n", " ") for q in cues) == line
    # the short last cue shows for at least a second (past the line's end, into the quiet after it)
    assert cues[0]["start"] == 0 and cues[-1]["end"] == pytest.approx(cues[-1]["start"] + 1.0)
    assert _cues("Short.", 0, 1) == [{"start": 0, "end": 1, "text": "Short.", "words": []}]


def test_a_motion_blurred_frame_keeps_its_own_caption(engine, monkeypatch):
    from splinx.anim import export
    seq = sx.Sequence()
    dot(seq)
    with seq.voiceover(tone(engine / "a.wav", 1.0), "First."):
        pass
    with seq.voiceover(tone(engine / "b.wav", 1.0), "Second."):
        pass
    a = sx.Anim("blurcap", 64, 36, seq, fps=10, captions=True, motion_blur=0.5)
    drawn = []
    monkeypatch.setattr(export, "_draw_caption", lambda text, *args: drawn.append(text))
    from splinx.morph import capture
    capture(lambda: a.draw_frame(0.49))                  # a moment of the shutter just before the cut …
    capture(lambda: a.draw_frame(0.49, caption_t=0.51))  # … in a frame just after it: that frame's caption
    assert drawn == ["First.", "Second."]


def test_holds_wait_after_their_segment_and_everything_after_moves(engine):
    seq = sx.Sequence()
    c = dot(seq)
    seq.play(sx.MoveTo(c, by=(20, 0)), duration=1.0, label="go")
    seq.wait(0.5, label="rest")
    seq.sound(tone(engine / "ping.wav", 0.2, 880))
    seq.play(sx.MoveTo(c, by=(-20, 0)), duration=1.0, label="go")
    assert seq.duration == pytest.approx(2.5)
    seq.set_holds([{"segment": "go", "occurrence": 1, "seconds": 0.75}, {"segment": "", "occurrence": 0, "seconds": 0.25}])
    assert seq.duration == pytest.approx(3.5)
    assert [(s["label"], s["start"]) for s in seq.segments] == [
        ("narration hold", 0.0), ("go", 0.25), ("narration hold", 1.25), ("rest", 2.0), ("go", 2.5)]
    (ping,) = seq.sounds
    assert ping["start"] == pytest.approx(2.5) and ping["kind"] == "sound", "the sound after the hold moved with it"
    seq.set_holds([])
    assert seq.duration == pytest.approx(2.5)
    with pytest.raises(ValueError):
        seq.set_holds([{"segment": "go", "seconds": -1}])


def test_the_panels_narration_is_mixed_into_the_export_with_its_captions(engine):
    """The app's export of a script with Narration panel lines: the lines play at their places (sped up where
    asked), the holds stretch the animation, the music track's level applies, and the captions carry the text."""
    seq = sx.Sequence()
    c = dot(seq)
    seq.play(sx.MoveTo(c, by=(20, 0)), duration=1.0, label="spread")
    seq.wait(1.0, label="rest")
    a = sx.Anim("narrated", 64, 36, seq, fps=10, audio={"path": tone(engine / "bed.wav", 3.5, 220), "volume": 0.5})
    assert [s["kind"] for s in a.sounds] == ["music"]
    line = tone(engine / "line.wav", 1.0, 660)
    a.narrate({"clips": [{"path": line, "start": 1.2, "text": "A line from the panel.", "tempo": 2.0}],
               "holds": [{"segment": "spread", "occurrence": 1, "seconds": 1.0}],
               "tracks": {"music": {"db": 0, "mute": True}}})
    assert a.duration == pytest.approx(3.0), "the hold after spread adds a second"
    voice = [s for s in a.sounds if s["kind"] == "voice"]
    assert voice[0]["end"] == pytest.approx(1.7, abs=0.01), "1 s of sound at 2× is half a second"
    assert [(round(q["start"], 2), q["text"]) for q in a.captions] == [(1.2, "A line from the panel.")]
    path = a.mp4(scale=1)
    probe = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_type:format=duration", "-of", "csv=p=0", path],
                           capture_output=True, text=True, check=True).stdout.split()
    assert "audio" in probe and "subtitle" in probe, probe
    rms = loudness(path)
    on = rms > 0.1 * rms.max()
    # the music is muted: silence until the line at 1.2 s, which lasts 0.5 s
    assert not on[:11].any() and on[13:16].all() and not on[18:].any(), np.round(rms).tolist()


def test_exports_carry_tagged_soft_subtitles_and_chapters(engine):
    """MP4 and WebM get a subtitle stream tagged with its language, chapters at their times (ffprobe), and a WebVTT
    chapters file next to the video."""
    def anim():
        seq = sx.Sequence()
        seq.background("#203040")
        seq.slide("Intro")
        with seq.voiceover(tone(engine / "a.wav", 1.0), "Hello there."):
            pass
        seq.wait(0.5)
        seq.slide("The idea")
        with seq.voiceover(tone(engine / "b.wav", 1.0), "Here is the idea."):
            pass
        seq.wait(0.5)
        return sx.Anim("chap", 240, 135, seq, fps=10)
    a = anim()
    a.narrate({"clips": [], "chapters": [{"start": 0.0, "title": "Intro"}, {"start": 1.5, "title": "The idea"}],
               "captions": {"cues": [{"start": 0.0, "end": 1.0, "text": "Hello there."},
                                     {"start": 1.5, "end": 2.5, "text": "Here is the idea."}], "mode": "track", "language": "de"}})
    for path in (a.mp4(scale=1), a.webm(scale=1, path=str(engine / "chap.webm"))):
        probe = json.loads(subprocess.run(["ffprobe", "-v", "error", "-show_chapters", "-show_streams", "-of", "json", path],
                                          capture_output=True, text=True, check=True).stdout)
        subs = [s for s in probe["streams"] if s["codec_type"] == "subtitle"]
        assert subs and subs[0]["codec_name"] in ("mov_text", "webvtt") and subs[0]["tags"].get("language") == "deu", subs
        ch = probe["chapters"]
        assert [c["tags"]["title"] for c in ch] == ["Intro", "The idea"], ch
        assert abs(float(ch[1]["start_time"]) - 1.5) < 0.01 and abs(float(ch[0]["start_time"])) < 0.01
        assert abs(float(ch[-1]["end_time"]) - a.duration) < 0.15
        vtt = open(os.path.splitext(path)[0] + ".chapters.vtt").read()
        assert vtt.startswith("WEBVTT") and "00:00:01.500 --> " in vtt and "The idea" in vtt
    # without the app, a sequence's slides are the chapters
    assert [c["title"] for c in anim().chapters()] == ["Intro", "The idea"]
