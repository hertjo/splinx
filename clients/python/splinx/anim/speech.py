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
made once and kept in the cache (by its engine, text, voice and rate)."""
from __future__ import annotations

import hashlib
import importlib.util
import os
import re
import shutil
import subprocess
import sys
import threading
import warnings

from .. import storage

__all__ = ["speak", "narrator", "engine", "engines", "voices"]

KIND = "voice"
# the default engine, voice and rate (words a minute) of narration; sx.narrator sets them
ENGINE: str | None = None
VOICE: str | None = None
RATE: float | None = None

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


def narrator(voice: str | None = None, rate: float | None = None, engine: str | None = None):
    """Set the voice, speaking rate and engine of narration from now on.

    ``voice`` is a voice of the engine: for ``"kokoro"`` a name such as ``"af_heart"`` or ``"bm_george"`` (see
    :func:`voices`), for the system a name it knows (``say -v '?'`` lists them on macOS). A Kokoro voice name picks
    the neural engine, any other name the system's. ``rate`` is in words a minute, about 150–190 by default; a calm
    explainer reads well at 150–165. ``engine`` is ``"kokoro"``, ``"neural"`` (the best neural engine installed),
    ``"system"``, one of ``"say"``, ``"sapi"``, ``"espeak-ng"``, ``"espeak"``, or None for the best installed.
    None keeps each default."""
    global ENGINE, VOICE, RATE
    if rate is not None and not (40 <= rate <= 500):
        raise ValueError(f"rate: words a minute from 40 to 500, not {rate!r}")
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


def speak(text: str, voice: str | None = None, rate: float | None = None, engine: str | None = None) -> str:
    """Return an audio file of ``text`` spoken aloud, made once and then taken from the cache.

    ``voice``, ``rate`` and ``engine`` default to those set with :func:`narrator`."""
    if not isinstance(text, str) or not text.strip():
        raise ValueError("speak() needs the text to say")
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
    tag = f"{eng}|{voice}|{rate}|{text}" if eng != "kokoro" else f"kokoro-v1.0|{voice or KOKORO_VOICE}|{rate}|{text}"
    key = hashlib.sha1(tag.encode()).hexdigest()[:20]
    folder = storage.cache_dir(KIND)
    path = os.path.join(folder, f"{key}.{ext}")
    if os.path.exists(path):
        storage.touch(path)
        return path
    os.makedirs(folder, exist_ok=True)
    part, words = f"{path}.{os.getpid()}.part.{ext}", f"{path}.{os.getpid()}.txt"
    try:
        if eng == "kokoro":
            _kokoro_say(text, voice or KOKORO_VOICE, rate, part)
        else:
            with open(words, "w", encoding="utf-8") as f:
                f.write(text)
            subprocess.run(_command(eng, words, part, voice, rate), check=True, capture_output=True)
        os.replace(part, path)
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


def _kokoro():
    global _KOKORO
    with _KOKORO_LOCK:
        if _KOKORO is None:
            from kokoro_onnx import Kokoro
            _KOKORO = Kokoro(*kokoro_model())
        return _KOKORO


def voices() -> list[str]:
    """Return the names of the neural voices (downloading the model on first use), such as ``"af_heart"``.

    The first letter is the language and accent (``a`` American English, ``b`` British English, ``e`` Spanish,
    ``f`` French, ``h`` Hindi, ``i`` Italian, ``j`` Japanese, ``p`` Brazilian Portuguese, ``z`` Mandarin), the
    second ``f`` or ``m``."""
    return sorted(_kokoro().get_voices())


def _kokoro_say(text: str, voice: str, rate: float | None, out: str):
    import wave

    import numpy as np
    k = _kokoro()
    if not KOKORO_NAME.match(voice) or voice not in k.get_voices():
        raise ValueError(f"no neural voice {voice!r}; voices() lists them, such as 'af_heart' or 'bm_george'")
    speed = 1.0 if rate is None else min(2.0, max(0.5, rate / KOKORO_WPM.get(voice, KOKORO_WPM_OTHER)))
    audio, sr = k.create(text, voice=voice, speed=speed, lang=KOKORO_LANG[voice[0]], sentence_pause=0.3,
                         clause_pause=0.12)
    pcm = (np.clip(np.asarray(audio, np.float32), -1, 1) * 32767).astype("<i2")
    with wave.open(out, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(sr)
        w.writeframes(pcm.tobytes())
