"""Narration spoken by the computer into an audio file, offline.

This module lets an explainer be timed and heard before, or instead of, a recording. ``sx.voiceover(text="…")``
without a file speaks the text this way; swap in a recording later (``sx.voiceover("vo/01.m4a", "…")``) and the
animation follows its timing.

Two kinds of engine speak:

* ``"kokoro"``, a neural voice (the Kokoro-82M model, Apache-2.0) that sounds close to a person. It needs the optional
  package (``pip install "splinx[voice]"``); the model, about 350 MB, is downloaded once into the Splinx cache on first
  use. It runs on the computer's own processor on macOS, Windows and Linux, and no text leaves the machine.
* the system's voice: macOS ``say``, Windows' speech synthesizer (System.Speech, through PowerShell), elsewhere
  ``espeak-ng`` or ``espeak``.

The default is the best one installed: the neural voice when its package is there, else the system's. Each line is
made once and kept in the cache (by its engine, text, voice and rate).

**Word timing.** Next to each line's sound a ``.words.json`` file holds when each written word is spoken
(:func:`words`). The neural voice reports it exactly: its model predicts how many frames each phoneme lasts, and those
durations, summed over each word's phonemes, place the word (the model file is extended once, locally, to output them;
this needs the ``onnx`` package of ``splinx[voice]``). For the system's voices and recordings, ``splinx-cli align``
finds the words in the sound by forced alignment. Either way each start is then moved onto where the word is heard
(:func:`onset_times`): the model's phoneme times sit about 40 ms after the sound rises.

**Pronunciation.** ``speak(text, lexicon=[…])`` reads the text through :func:`splinx.anim.lexicon.respell` first:
the voice says the respelling ("D D P M"), the word timings stay on the written words ("DDPM")."""
from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import warnings

from .. import storage

__all__ = ["speak", "narrator", "engine", "engines", "voices", "words", "onset_times", "align", "lexicon", "pronounce", "wpm"]

KIND = "voice"
# the default engine, voice and rate (words a minute) of narration; sx.narrator sets them
ENGINE: str | None = None
VOICE: str | None = None
RATE: float | None = None
WPM: float | None = None  # a measured pace (sx.narrator(wpm=…)), instead of RATE

SYSTEM = ("say", "sapi", "espeak-ng", "espeak")
NEURAL = ("kokoro",)

# ---- the neural voice: Kokoro-82M, run through ONNX Runtime by the kokoro-onnx package
KOKORO_VOICE = "af_heart"  # the model's best-rated voice
# words a minute each voice speaks at speed 1 (measured over a narration), so that a rate means the same in each
KOKORO_WPM = {"af_heart": 184.0, "am_michael": 165.0, "bf_emma": 187.0, "bm_george": 153.0}
KOKORO_WPM_OTHER = 172.0
KOKORO_URL = "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/"
KOKORO_FILES = {"kokoro-v1.0.onnx": 325_532_387, "voices-v1.0.bin": 28_214_398}
# a voice name is <language><f|m>_<name>; the language letter picks the pronunciation
KOKORO_LANG = {"a": "en-us", "b": "en-gb", "e": "es", "f": "fr-fr", "h": "hi", "i": "it", "j": "ja", "p": "pt-br",
               "z": "cmn"}
KOKORO_NAME = re.compile(r"^[abefhijpz][fm]_[a-z]+$")
_KOKORO = None
_KOKORO_LOCK = threading.Lock()
# the cache tag of the neural voice's lines: a new one when how they are made changes (now: timed, with the pauses
# the timings place after each comma and full stop, words matched by their phonemes when the line's split differs)
KOKORO_TAG = "kokoro-v1.0t2"


def narrator(voice: str | None = None, rate: float | None = None, engine: str | None = None,
             wpm: float | None = None):
    """Set the voice, speaking rate and engine of narration from now on.

    ``voice`` is a voice of the engine: for ``"kokoro"`` a name such as ``"af_heart"`` or ``"bm_george"`` (see
    :func:`voices`), for the system a name it knows (``say -v '?'`` lists them on macOS). A Kokoro voice name picks
    the neural engine, any other name the system's. ``rate`` is in words a minute, about 150–190 by default; a calm
    explainer reads well at 150–165. ``engine`` is ``"kokoro"``, ``"neural"`` (the best neural engine installed),
    ``"system"``, one of ``"say"``, ``"sapi"``, ``"espeak-ng"``, ``"espeak"``, or None for the best installed.
    ``wpm``: a measured pace instead of ``rate`` (see :func:`speak`): a line of n words, pauses included, lasts
    n / wpm minutes. None keeps each default."""
    global ENGINE, VOICE, RATE, WPM
    for name, v in (("rate", rate), ("wpm", wpm)):
        if v is not None and not (40 <= v <= 500):
            raise ValueError(f"{name}: words a minute from 40 to 500, not {v!r}")
    WPM = wpm
    if engine is not None and engine not in ("neural", "system", *NEURAL, *SYSTEM):
        raise ValueError(f"engine: one of 'kokoro', 'neural', 'system', {', '.join(map(repr, SYSTEM))}, not {engine!r}")
    ENGINE, VOICE, RATE = engine, voice, rate


def _system() -> str | None:
    if sys.platform == "darwin" and shutil.which("say"):
        return "say"
    if sys.platform == "win32" and shutil.which("powershell"):
        return "sapi"
    for e in ("espeak-ng", "espeak"):
        if shutil.which(e):
            return e
    return None


def _neural() -> str | None:
    return "kokoro" if importlib.util.find_spec("kokoro_onnx") is not None else None


def engines() -> list[str]:
    """Return the speech engines installed on this machine, best first: ``"kokoro"``, then the system's."""
    return [e for e in (_neural(), _system()) if e]


def engine(name: str | None = None, voice: str | None = None) -> str | None:
    """Return the engine that speaks narration with engine ``name`` and ``voice``, or None when there is none.

    ``name`` defaults to the one set with :func:`narrator`; without one, a Kokoro voice name picks ``"kokoro"``,
    another name the system's voice, and no voice the best engine installed. The result is ``"kokoro"``, ``"say"``,
    ``"sapi"``, ``"espeak-ng"`` or ``"espeak"``."""
    name = ENGINE if name is None else name
    if name in NEURAL or name == "neural":
        return _neural()
    if name == "system":
        return _system()
    if name in SYSTEM:
        return name if shutil.which("powershell" if name == "sapi" else name) else None
    if voice is not None:
        return _neural() if KOKORO_NAME.match(voice) else _system()
    return _neural() or _system()


# the script's own pronunciations (sx.pronounce), after the app's
_SCRIPT_LEXICON: list[dict] = []


def lexicon() -> list[dict]:
    """The pronunciation list in force: ``$SPLINX_LEXICON`` (a JSON list the app passes with the document's and the
    global entries), then the script's own (:func:`pronounce`), which win for the same written form; with neither,
    none (the maths reading table still applies)."""
    raw = os.environ.get("SPLINX_LEXICON", "").strip()
    app: list = []
    if raw:
        try:
            v = json.loads(raw)
        except ValueError:
            v = []
        app = [e for e in v if isinstance(e, dict)] if isinstance(v, list) else []
    mine = {e["written"] for e in _SCRIPT_LEXICON}
    return [e for e in app if e.get("written") not in mine] + [dict(e) for e in _SCRIPT_LEXICON]


def pronounce(written: str, spoken: str | None = None, ipa: str | None = None, kind: str = "word",
              case: bool = False, recording: str | None = None) -> list[dict]:
    """Say ``written`` as ``spoken`` (or the phoneme spelling ``ipa``, for the neural voice) in this script's
    narration, as the Narration panel's pronunciation list does for a document. ``kind``: "word" (a word or phrase),
    "regex" (a pattern matched against a whole word, ``spoken`` may use ``\\1``) or "latex" (a LaTeX command for
    the maths reader); ``case``: match case. ``recording``: a sound file of someone saying the word; its phonemes
    become ``ipa`` (see :mod:`splinx.anim.phonemes`), and the entry keeps ``source: "recording"``, the file and
    how long the word lasts in it (``seconds``). Captions keep the written text. ``spoken=None``, ``ipa=None`` and
    no recording removes the entry. Returns the script's entries."""
    if not isinstance(written, str) or not written.strip():
        raise ValueError("pronounce() needs the written word or phrase")
    if kind not in ("word", "regex", "latex"):
        raise ValueError(f"kind: 'word', 'regex' or 'latex', not {kind!r}")
    if kind == "regex":
        re.compile(written)
    _SCRIPT_LEXICON[:] = [e for e in _SCRIPT_LEXICON if e["written"] != written]
    heard = None
    if recording is not None:
        if kind != "word":
            raise ValueError("a recording gives the phonemes of a word or phrase (kind 'word')")
        if not os.path.isfile(recording):
            raise FileNotFoundError(f"no recording at {recording!r}")
        from . import phonemes
        heard = phonemes.recognise(recording, written)
        if ipa is None:
            ipa = heard["ipa"]
    if spoken is not None or ipa is not None:
        e: dict = {"written": written}
        if spoken is not None:
            e["spoken"] = str(spoken)
        if ipa is not None:
            e["ipa"] = str(ipa)
        if kind != "word":
            e["kind"] = kind
        if case:
            e["case"] = True
        if heard is not None:
            e.update(source="recording", file=os.path.abspath(recording), seconds=heard["seconds"])
        _SCRIPT_LEXICON.append(e)
    return [dict(e) for e in _SCRIPT_LEXICON]


def wpm(path: str) -> float:
    """The words a minute of a spoken line: its written words over the file's length (pauses included)."""
    from .timeline import audio_duration
    n = len(words(path))
    d = audio_duration(path)
    return 60.0 * n / d if d > 0 and n else 0.0


# (text, voice, engine, lexicon, wpm) → the rate that reads at that pace
_WPM_RATES: dict = {}


def _at_wpm(text: str, voice, target: float, engine, lexicon) -> str:
    """The line spoken at ``target`` words a minute, measured: the voices' speed doesn't scale the pauses and isn't
    linear, so the rate is corrected by the measured pace until it is within 2 % (each try is cached)."""
    if not (40 <= target <= 500):
        raise ValueError(f"wpm: words a minute from 40 to 500, not {target!r}")
    key = (text, voice, engine, json.dumps(lexicon, sort_keys=True), round(float(target), 3))
    rate = _WPM_RATES.get(key, float(target))
    best = None
    for _ in range(5):
        path = speak(text, voice, rate, engine, lexicon)
        got = wpm(path)
        if got <= 0:
            return path
        if best is None or abs(got - target) < abs(best[1] - target):
            best = (path, got, rate)
        if abs(got - target) <= 0.02 * target:
            break
        rate = min(500.0, max(40.0, rate * target / got))
    _WPM_RATES[key] = best[2]
    return best[0]


def speak(text: str, voice: str | None = None, rate: float | None = None, engine: str | None = None,
          lexicon: list[dict] | None = None, wpm: float | None = None) -> str:
    """Return an audio file of ``text`` spoken aloud, made once and then taken from the cache.

    ``voice``, ``rate`` and ``engine`` default to those set with :func:`narrator`; ``lexicon`` (default
    :func:`lexicon`) respells words before the voice reads them (see :mod:`splinx.anim.lexicon`). ``rate`` sets the
    voice's speed (about that many words a minute); ``wpm`` (default :func:`narrator`'s) instead asks for a measured
    pace: a line of n words, pauses included, lasts n / wpm minutes, within 2 % (a few tries, each cached). Next to the file, ``<file>.words.json`` says when each written word is spoken (:func:`words`)."""
    if not isinstance(text, str) or not text.strip():
        raise ValueError("speak() needs the text to say")
    wpm = WPM if wpm is None and rate is None else wpm
    if wpm is not None:
        return _at_wpm(text, voice, float(wpm), engine, lexicon)
    from .lexicon import respell
    spoken, written = respell(text, globals()["lexicon"]() if lexicon is None else lexicon)
    ipa = [w.get("ipa") for w in written]
    voice = VOICE if voice is None else voice
    rate = RATE if rate is None else rate
    asked = ENGINE if engine is None else engine
    eng = _pick(asked, voice)
    if eng is None:
        if asked in ("kokoro", "neural") or (voice and KOKORO_NAME.match(voice)):
            raise RuntimeError("the neural voice needs its package: pip install \"splinx[voice]\" (or kokoro-onnx)")
        raise RuntimeError("no speech engine for narration: pip install \"splinx[voice]\" for the neural voice; macOS "
                           "has `say`; on Linux install espeak-ng; or give sx.voiceover a recorded file")
    if eng == "kokoro" and asked is None and voice is None and not _kokoro_ready():
        try:
            kokoro_model()
        except OSError as e:  # offline on first use: the system's voice, when there is one, rather than nothing
            if _system() is None:
                raise
            warnings.warn(f"couldn't download the neural voice ({e}); using the system's voice for now", stacklevel=2)
            eng = _system()
    ext = "aiff" if eng == "say" else "wav"
    said = spoken + ("|" + "|".join(i or "" for i in ipa) if any(ipa) else "")
    tag = f"{eng}|{voice}|{rate}|{said}" if eng != "kokoro" else f"{KOKORO_TAG}|{voice or KOKORO_VOICE}|{rate}|{said}"
    key = hashlib.sha1(tag.encode()).hexdigest()[:20]
    folder = storage.cache_dir(KIND)
    path = os.path.join(folder, f"{key}.{ext}")
    if os.path.exists(path):
        storage.touch(path)
        if not os.path.exists(path + ".words.json"):
            _write_words(path, written, align(path, [w["written"] for w in written]))
        return path
    os.makedirs(folder, exist_ok=True)
    part, words = f"{path}.{os.getpid()}.part.{ext}", f"{path}.{os.getpid()}.txt"
    try:
        timed = None
        if eng == "kokoro":
            timed = _kokoro_say(spoken, written, voice or KOKORO_VOICE, rate, part)
        else:
            with open(words, "w", encoding="utf-8") as f:
                f.write(spoken)
            subprocess.run(_command(eng, words, part, voice, rate), check=True, capture_output=True)
        os.replace(part, path)
        _write_words(path, written, timed if timed is not None else align(path, [w["written"] for w in written]))
    except subprocess.CalledProcessError as e:
        msg = (e.stderr or b"").decode(errors="replace").strip()
        raise RuntimeError(f"the {eng} voice couldn't say {text[:40]!r}: {msg or e}") from None
    finally:
        for f in (part, words):
            if os.path.exists(f):
                os.remove(f)
    storage.note_write(folder, storage.cap(KIND))
    return path


_pick = engine  # speak() takes an argument named engine


def _write_words(path: str, written: list[dict], times: list | None):
    """Keep the written words' times next to the sound: ``[{"text", "start", "end", "spoken"?, "model"}]``
    (``spoken``: what the voice read for a respelled word; ``model``: the start before it was moved onto the heard
    onset, see :func:`onset_times`; none when the times are unknown)."""
    if not times or len(times) != len(written):
        return
    heard = _heard_times(path, times)
    data = [{"text": w["written"], "start": round(a, 4), "end": round(b, 4),
             **({"spoken": w["spoken"]} if w.get("spoken") is not None and w["spoken"] != w["written"] else {}),
             "model": round(float(m[0]), 4)}
            for w, (a, b), m in zip(written, heard, times)]
    _save_words(path, data)


def _save_words(path: str, data: list[dict]):
    tmp = f"{path}.words.{os.getpid()}.tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(data, f)
    os.replace(tmp, path + ".words.json")


def words(path: str) -> list[dict]:
    """When each written word of a spoken line is said: ``[{"text", "start", "end"}]`` in seconds from the start of
    the file at ``path`` (empty when it isn't known). The starts are where each word is heard (:func:`onset_times`);
    a line made before that was done is moved once, here."""
    try:
        with open(path + ".words.json", encoding="utf-8") as f:
            v = json.load(f)
    except (OSError, ValueError):
        return []
    if not isinstance(v, list):
        return []
    if v and not all(isinstance(w, dict) and "model" in w for w in v) and _in_cache(path):
        try:
            times = [(float(w["start"]), float(w["end"])) for w in v]
        except (KeyError, TypeError, ValueError):
            return v
        v = [{**w, "start": round(a, 4), "end": round(b, 4), "model": round(m[0], 4)}
             for w, (a, b), m in zip(v, _heard_times(path, times), times)]
        try:
            _save_words(path, v)
        except OSError:
            pass
    return v


def _in_cache(path: str) -> bool:
    """Is `path` one of the voice cache's lines (whose word files speak() writes, and so may rewrite)?"""
    try:
        folder = os.path.realpath(storage.cache_dir(KIND))
        return os.path.commonpath([folder, os.path.realpath(path)]) == folder
    except (OSError, ValueError):
        return False


# ---------------------------------------------------------------- where each word is heard
ONSET_HOP = 0.005    # the loudness envelope's step, seconds
ONSET_LEVEL = 0.06   # a word is heard from where the loudness first passes this share of the line's peak …
ONSET_QUIET = 0.05   # … after at least this long below 0.6 of that level
ONSET_RISE = 0.02    # (the rise from below 0.6 of the level to above it may take this long)
ONSET_PAIR = 0.15    # an onset belongs to the nearest word's start within this many seconds
ONSET_CLEAN = 0.05   # and is taken only within this many seconds of the line's median offset


def onset_times(samples, rate: int, times: list) -> list[tuple[float, float]]:
    """Move word times (start, end) onto where the words are heard in ``samples`` (mono, any scale) at ``rate``.

    The voice's own word times are where its model puts each phoneme, which is a few hundredths of a second after
    the sound actually rises (about 40 ms for the neural voice). The loudness envelope e (root mean square over 5 ms
    steps) finds the rises: an onset is the first step with e > 0.06·max(e) that comes within 20 ms of at least 50 ms
    below 0.6 of that level.
    Each onset is paired with the nearest word start within 0.15 s; d = onset − start for each pair and m is their
    median. A word whose pair is within 0.05 s of m (a clean onset after a pause) starts at its onset; every other
    start and every end moves by m. Starts stay in order and each end at or after its start and at or before the
    next start. With no onset found (silence, a sound starting mid-word) the times are kept."""
    import numpy as np
    times = [(float(a), float(b)) for a, b in times]
    onsets = _onsets(samples, rate)
    if not times or not len(onsets):
        return times
    x = np.asarray(samples).ravel()
    starts = np.array([a for a, _ in times])
    best: dict[int, float] = {}
    for on in onsets:
        k = int(np.argmin(np.abs(starts - on)))
        d = float(on - starts[k])
        if abs(d) <= ONSET_PAIR and (k not in best or abs(d) < abs(best[k])):
            best[k] = d
    if not best:
        return times
    m = float(np.median(list(best.values())))
    dur = len(x) / rate
    out = []
    for k, (a, b) in enumerate(times):
        d = best.get(k)
        s = a + (d if d is not None and abs(d - m) <= ONSET_CLEAN else m)
        s = min(dur, max(0.0, s, out[-1][0] if out else 0.0))
        if out and out[-1][1] > s:
            out[-1] = (out[-1][0], s)
        out.append((s, min(dur, max(s, b + m))))
    return out


def _onsets(samples, rate: int):
    """Where the sound rises after a pause (seconds): see :func:`onset_times`."""
    import numpy as np
    x = np.asarray(samples, dtype=np.float64).ravel()
    hop = max(1, round(ONSET_HOP * rate))
    n = len(x) // hop
    if n < 2:
        return np.zeros(0)
    e = np.sqrt(np.mean(x[: n * hop].reshape(n, hop) ** 2, axis=1))
    level = ONSET_LEVEL * float(e.max())
    if level <= 0:
        return np.zeros(0)
    q = max(1, round(ONSET_QUIET / ONSET_HOP))
    # quiet[i]: how many steps up to i in a row are below 0.6 of the level (before the sound counts as quiet)
    quiet = np.zeros(n, dtype=np.int64)
    run = q
    for i, low in enumerate(e < 0.6 * level):
        run = run + 1 if low else 0
        quiet[i] = run
    up = np.flatnonzero((e > level) & (np.concatenate([[0.0], e[:-1]]) <= level))
    rise = max(1, round(ONSET_RISE / ONSET_HOP))
    ok = [j for j in up if quiet[max(0, j - rise):j].max(initial=q if j == 0 else 0) >= q]
    return np.array(ok, dtype=np.float64) * (hop / rate)


def _heard_times(path: str, times: list) -> list[tuple[float, float]]:
    """:func:`onset_times` for the sound at `path` (a WAV file; other files keep their times)."""
    import wave

    import numpy as np
    times = [(float(a), float(b)) for a, b in times]
    try:
        with wave.open(path, "rb") as w:
            ch, width, rate = w.getnchannels(), w.getsampwidth(), w.getframerate()
            raw = w.readframes(w.getnframes())
    except (OSError, EOFError, wave.Error):
        return times
    if width == 2:
        x = np.frombuffer(raw, "<i2").astype(np.float64)
    elif width == 4:
        x = np.frombuffer(raw, "<i4").astype(np.float64)
    elif width == 1:
        x = np.frombuffer(raw, np.uint8).astype(np.float64) - 128
    else:
        return times
    if ch > 1:
        x = x[: len(x) // ch * ch].reshape(-1, ch).mean(axis=1)
    return onset_times(x, rate, times)


def align(path: str, written: list[str], start: float | None = None, end: float | None = None) -> list[tuple[float, float]] | None:
    """Find `written` words in the sound at `path` by forced alignment (``splinx-cli align``): their (start, end) in
    seconds, or None when the tool isn't there or fails. With the neural voice installed, the same words read by it are
    the reference the recording is matched to (median error a few milliseconds); else the words are found from the
    sound's loudness (about a tenth of a second)."""
    try:
        from ..client import find_cli
        cli = find_cli()
    except (FileNotFoundError, ImportError):
        return None
    args = [cli, "align", path, "--text", " ".join(written)]
    # only the speech of a trimmed take (times stay the file's)
    if start is not None:
        args += ["--start", f"{float(start):.4f}"]
    if end is not None:
        args += ["--end", f"{float(end):.4f}"]
    # the same words read by the neural voice, whose timing is exact: the recording is matched to it (far closer than
    # finding the words from the loudness alone)
    if _neural() is not None and _kokoro_ready():
        try:
            ref = speak(" ".join(written), KOKORO_VOICE, None, "kokoro")
            if len(words(ref)) == len(written):
                args += ["--reference", ref]
        except (RuntimeError, ValueError, OSError):
            pass
    try:
        r = subprocess.run(args, capture_output=True, text=True, timeout=120)
        v = json.loads(r.stdout)
    except (OSError, ValueError, subprocess.SubprocessError):
        return None
    times = [(float(w["start"]), float(w["end"])) for w in v.get("words", [])] if isinstance(v, dict) else []
    return times if len(times) == len(written) else None


def _command(eng, words, out, voice, rate) -> list[str]:
    if eng == "say":
        return ["say", *(["-v", voice] if voice else []), *(["-r", str(round(rate))] if rate else []), "-f", words, "-o", out]
    if eng == "sapi":
        sel = f"$s.SelectVoice('{voice.replace(chr(39), chr(39) * 2)}');" if voice else ""
        # System.Speech's rate is -10 … 10 around its usual ~180 words a minute
        r = f"$s.Rate = {max(-10, min(10, round((rate / 180 - 1) * 10)))};" if rate else ""
        q = lambda p: p.replace("'", "''")  # noqa: E731
        script = ("Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; "
                  f"{sel}{r}$s.SetOutputToWaveFile('{q(out)}'); "
                  f"$s.Speak([IO.File]::ReadAllText('{q(words)}', [Text.Encoding]::UTF8)); $s.Dispose()")
        return ["powershell", "-NoProfile", "-NonInteractive", "-Command", script]
    return [eng, *(["-v", voice] if voice else []), *(["-s", str(round(rate))] if rate else []), "-f", words, "-w", out]


# ---------------------------------------------------------------- the neural voice
def model_dir() -> str:
    """Return the folder the neural voice's model files are kept in (``<Splinx cache>/models/kokoro``)."""
    return os.path.join(storage.cache_dir("models"), "kokoro")


def _kokoro_ready() -> bool:
    d = model_dir()
    return all(os.path.exists(os.path.join(d, f)) for f in KOKORO_FILES)


def kokoro_model() -> tuple[str, str]:
    """Return the paths of the Kokoro model and its voices, downloading them once into :func:`model_dir`."""
    d = model_dir()
    paths = []
    for name, size in KOKORO_FILES.items():
        path = os.path.join(d, name)
        if not os.path.exists(path):
            import urllib.request
            os.makedirs(d, exist_ok=True)
            print(f"splinx: downloading the neural voice's {name} ({size / 1e6:.0f} MB, once) into {d}",
                  file=sys.stderr, flush=True)
            part = f"{path}.{os.getpid()}.part"
            try:
                urllib.request.urlretrieve(KOKORO_URL + name, part)
                if os.path.getsize(part) != size:
                    raise OSError(f"{name} arrived incomplete ({os.path.getsize(part)} of {size} bytes)")
                os.replace(part, path)
            finally:
                if os.path.exists(part):
                    os.remove(part)
        paths.append(path)
    return paths[0], paths[1]


def timed_model(model: str) -> str:
    """The model at `model` with its phoneme durations as a second output (``duration``), made once next to it; the
    model itself when the ``onnx`` package isn't installed. The sound is the same model's: the durations are the
    ones it predicts anyway, read out of the graph (the rounded, clipped frame counts its decoder expands)."""
    out = os.path.splitext(model)[0] + "-timed.onnx"
    if os.path.exists(out):
        return out
    try:
        import onnx
        from onnx import TensorProto, helper
    except ImportError:
        return model
    m = onnx.load(model)
    g = m.graph
    clips = [n for n in g.node if n.op_type == "Clip" and n.input and "Round" in n.input[0]]
    if len(clips) != 1 or any(o.name == "duration" for o in g.output):
        return model
    g.node.append(helper.make_node("Cast", [clips[0].output[0]], ["duration"], to=TensorProto.INT64, name="duration_out"))
    g.output.append(helper.make_tensor_value_info("duration", TensorProto.INT64, None))
    part = f"{out}.{os.getpid()}.part"
    onnx.save(m, part)
    os.replace(part, out)
    return out


def _kokoro():
    global _KOKORO
    with _KOKORO_LOCK:
        if _KOKORO is None:
            from kokoro_onnx import Kokoro
            model, voices_file = kokoro_model()
            _KOKORO = Kokoro(timed_model(model), voices_file)
        return _KOKORO


def voices() -> list[str]:
    """Return the names of the neural voices (downloading the model on first use), such as ``"af_heart"``.

    The first letter is the language and accent (``a`` American English, ``b`` British English, ``e`` Spanish,
    ``f`` French, ``h`` Hindi, ``i`` Italian, ``j`` Japanese, ``p`` Brazilian Portuguese, ``z`` Mandarin), the
    second ``f`` or ``m``."""
    return sorted(_kokoro().get_voices())


_MARKS = ",.;:!?…—-\"'()"


def _phoneme_words(timing) -> list[tuple[float, float]]:
    """The phoneme timings grouped into words (split at spaces), each (start, end) without trailing punctuation."""
    groups, cur = [], []
    for t in timing:
        if t.phoneme == " ":
            if cur:
                groups.append(cur)
            cur = []
        else:
            cur.append(t)
    if cur:
        groups.append(cur)
    out = []
    for g in groups:
        sounding = [t for t in g if t.phoneme not in _MARKS] or g
        out.append((sounding[0].start, sounding[-1].end))
    return out


def _said(k, lang: str, w: dict) -> str:
    """The phonemes of one written word as the voice reads it (empty when it says nothing)."""
    if w.get("ipa"):
        return w["ipa"]
    said = w["spoken"].strip()
    return k.tokenizer.phonemize(said, lang) if said else ""


def _word_times(k, lang: str, written: list[dict], timing):
    """Each written word's (start, end) from the spoken phonemes' timing (a respelling may say several words).

    The line is phonemized as a whole, so its words can differ from the written ones read one by one ("on the" is
    said as one word ``ɔnðə``, "a" as ``ɐ`` rather than ``ˈeɪ``). When the counts agree, word k is spoken word k;
    otherwise the words' phonemes are matched to the line's in order (longest matching runs) and each word spans the
    phonemes matched to it, a word with none matched filling the gap between its neighbours."""
    groups = _phoneme_words(timing)
    said = [_said(k, lang, w) for w in written]
    counts = [len(p.split()) or (1 if w["spoken"].strip() else 0) for p, w in zip(said, written)]
    if sum(counts) == len(groups) and groups:
        out, i = [], 0
        for n in counts:
            if n == 0:
                at = out[-1][1] if out else groups[0][0]
                out.append((at, at))
                continue
            out.append((groups[i][0], groups[i + n - 1][1]))
            i += n
        return out
    import difflib
    line = [t for t in timing if t.phoneme != " " and t.phoneme not in _MARKS]
    if not line:
        return [(0.0, 0.0)] * len(written)
    chars, owner = [], []
    for n, p in enumerate(said):
        for c in p:
            if c != " " and c not in _MARKS:
                chars.append(c)
                owner.append(n)
    hit: list[list[int]] = [[] for _ in written]
    m = difflib.SequenceMatcher(None, "".join(chars), "".join(t.phoneme for t in line), autojunk=False)
    for a, b, size in m.get_matching_blocks():
        for d in range(size):
            hit[owner[a + d]].append(b + d)
    spans: list[tuple[float, float] | None] = [(line[h[0]].start, line[h[-1]].end) if h else None for h in hit]
    out = []
    for n, sp in enumerate(spans):
        prev = out[-1][1] if out else line[0].start
        if sp is None:
            if not said[n].strip():
                out.append((prev, prev))
                continue
            nxt = next((x[0] for x in spans[n + 1:] if x is not None), line[-1].end)
            sp = (prev, max(prev, nxt))
        a = max(prev, sp[0])
        out.append((a, max(a, sp[1])))
    return out


def _kokoro_say(text: str, written: list[dict], voice: str, rate: float | None, out: str):
    """Speak `text` with the neural voice into `out`; the written words' times when the model reports them."""
    import wave

    import numpy as np
    k = _kokoro()
    if not KOKORO_NAME.match(voice) or voice not in k.get_voices():
        raise ValueError(f"no neural voice {voice!r}; voices() lists them, such as 'af_heart' or 'bm_george'")
    speed = 1.0 if rate is None else min(2.0, max(0.5, rate / KOKORO_WPM.get(voice, KOKORO_WPM_OTHER)))
    lang = KOKORO_LANG[voice[0]]
    if any(w.get("ipa") for w in written):
        # a phoneme spelling for some words: the rest phonemized word by word around them
        text = " ".join(w["ipa"] if w.get("ipa") else k.tokenizer.phonemize(w["spoken"], lang)
                        for w in written if w["spoken"].strip() or w.get("ipa"))
        phonemes = True
    else:
        phonemes = False
    audio, sr, timing = k.create_timed(text, voice=voice, speed=speed, lang=lang, is_phonemes=phonemes,
                                       sentence_pause=0.3, clause_pause=0.12)
    pcm = (np.clip(np.asarray(audio, np.float32), -1, 1) * 32767).astype("<i2")
    with wave.open(out, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(sr)
        w.writeframes(pcm.tobytes())
    return _word_times(k, lang, written, timing) if timing else None
