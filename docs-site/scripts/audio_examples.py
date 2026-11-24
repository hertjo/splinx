"""The sound examples of the explainer-video pages: `public/media/audio/*.m4a` (with `<name>.words.json` where a
player shows word timing) and the voice table's samples, `public/media/voices/<line>/<voice>.m4a`, and the pronunciation table's,
`public/media/pronounce/<term>/{before,recording,after}.m4a` (the recordings from $SX_PRONOUNCE_SRC, a person's own).

    PYTHONPATH=../clients/python SPLINX_CLI=…/splinx-cli python scripts/audio_examples.py [jobs…] [--voices] [--pronounce]

What the app does is done by the app's own code: loudness, true peak, the clean-up of a take and the ducking by
`splinx-cli audio`, the voices by `splinx.anim.speech` (the neural voice), the respelling by `splinx.anim.lexicon`.
The limiter and the K-weighting filter, which the CLI does not run on a file, are ported line by line from
`crates/audio/src/loudness.rs`. Recordings of a person come from LJ Speech (public domain); the music bed is the
narration demo's synthesised score. See `public/media/audio/SOURCES.md`. Then run `scripts/audio_peaks.py` for the
waveforms the players draw.
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path

import numpy as np
import soundfile as sf
from scipy import signal
from scipy.signal import resample_poly

from splinx.anim import speech
from splinx.anim.lexicon import respell

SITE = Path(__file__).resolve().parent.parent
OUT = SITE / "public" / "media" / "audio"
VOICES = SITE / "public" / "media" / "voices"
SRC = Path(os.environ.get("SX_AUDIO_SRC", "/tmp/sx-audio-docs/src"))
CLI = os.environ.get("SPLINX_CLI", "splinx-cli")
R = 48_000
TMP = Path(tempfile.mkdtemp(prefix="sx-audio-"))
LJ = "https://huggingface.co/datasets/flexthink/ljspeech/resolve/main/wavs/{}.wav"
RNG = np.random.default_rng(11)


def db(v):
    return 10 ** (np.asarray(v) / 20)


# ---- tools

def cli(*args) -> dict:
    return json.loads(subprocess.run([CLI, "audio", *map(str, args)], check=True, capture_output=True, text=True).stdout)


def wav(path: Path, x: np.ndarray, rate: int = R) -> Path:
    sf.write(str(path), np.asarray(x, np.float32), rate, subtype="FLOAT")
    return path


def load(path) -> np.ndarray:
    """A file as mono floats at 48 kHz."""
    x, rate = sf.read(str(path), dtype="float64", always_2d=True)
    x = x.mean(1)
    if rate != R:
        g = np.gcd(rate, R)
        x = resample_poly(x, R // g, rate // g)
    return x


def loudness(x: np.ndarray) -> dict:
    """The app's reading of mono `x` as it plays: on both channels."""
    return cli("loudness", wav(TMP / "meter.wav", np.c_[x, x]))


def say(text: str, voice: str | None = "am_onyx", rate: float | None = None, lexicon=None) -> tuple[np.ndarray, list]:
    """A line of the neural voice at 48 kHz (through `lexicon` and the maths reading table), and its word times."""
    p = speech.speak(text, voice, rate, "kokoro", lexicon=[] if lexicon is None else lexicon)
    return load(p), speech.words(p)


def say_raw(text: str, voice="af_heart", rate=None) -> np.ndarray:
    """The text handed to the voice as written: no pronunciation list, no maths reading table."""
    out = TMP / "raw.wav"
    written = [{"written": w, "spoken": w, "ipa": None} for w in text.split()]
    speech._kokoro_say(text, written, voice, rate, str(out))
    return load(out)


def lj(uid: str) -> np.ndarray:
    """An utterance of LJ Speech (public domain), fetched on its own once."""
    path = SRC / f"{uid}.wav"
    if not path.exists():
        SRC.mkdir(parents=True, exist_ok=True)
        urllib.request.urlretrieve(LJ.format(uid), path)
    return load(path)


def clean(x: np.ndarray, *flags) -> tuple[np.ndarray, dict]:
    info = cli("clean", wav(TMP / "take.wav", x), TMP / "clean.wav", *flags)
    return load(TMP / "clean.wav"), info


def gap(s: float) -> np.ndarray:
    return np.zeros(int(round(s * R)))


def pink(n: int) -> np.ndarray:
    """Pink noise (−3 dB an octave) at unit RMS."""
    f = np.fft.rfftfreq(n, 1 / R)
    spec = (RNG.standard_normal(len(f)) + 1j * RNG.standard_normal(len(f))) / np.sqrt(np.maximum(f, 20))
    x = np.fft.irfft(spec, n)
    return x / np.sqrt(np.mean(x ** 2))


def limit(x: np.ndarray, ceiling: float = -1.0) -> np.ndarray:
    """`splinx_audio::loudness::limit` for a mono signal (both channels alike): the gain is lowered 5 ms before a
    peak that would cross `ceiling` dBTP (the sample peak kept 0.5 dB lower) and recovers over 80 ms."""
    lim = float(db(ceiling - 0.5))
    need = np.minimum(lim / np.maximum(np.abs(x), 1e-9), 1.0)
    if need.min() >= 1:
        return x.copy()
    ahead = int(0.005 * R)
    padded = np.r_[need, np.ones(ahead)]
    want = np.minimum(np.lib.stride_tricks.sliding_window_view(padded, ahead + 1).min(1)[: len(x)], need)
    rel = 1 - np.exp(-1 / (0.08 * R))
    g, out = 1.0, np.empty_like(x)
    for i, w in enumerate(want):
        g = w if w < g else g + (w - g) * rel
        out[i] = x[i] * g
    return out


def k_weight(x: np.ndarray) -> np.ndarray:
    """The BS.1770 K-weighting filter at 48 kHz: the high shelf, then the 38 Hz high-pass."""
    shelf = ([1.53512485958697, -2.69169618940638, 1.19839281085285], [1.0, -1.69065929318241, 0.73248077421585])
    hp = ([1.0, -2.0, 1.0], [1.0, -1.99004745483398, 0.99007225036621])
    return signal.lfilter(*hp, signal.lfilter(*shelf, x))


def encode(name: str, x: np.ndarray, folder: Path = OUT, words=None, offset: float = 0.0, quiet=False) -> dict:
    """`x` (mono, 48 kHz) as AAC at 96 kbit/s in `folder/<name>.m4a`; `words` (moved by `offset` s) beside it."""
    folder.mkdir(parents=True, exist_ok=True)
    src = wav(TMP / "enc.wav", np.clip(x, -1, 1))
    out = folder / f"{name}.m4a"
    codec = ["-c:a", "aac_at", "-aac_at_mode", "cbr"] if sys.platform == "darwin" else ["-c:a", "aac"]
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(src), "-ac", "1", "-ar", "48000", *codec, "-b:a", "96k",
                    "-movflags", "+faststart", str(out)], check=True)
    if words is not None:
        ws = [{"text": w["text"], "start": round(w["start"] + offset, 3), "end": round(w["end"] + offset, 3)} for w in words]
        (folder / f"{name}.words.json").write_text(json.dumps(ws) + "\n")
    m = loudness(x)
    if not quiet:
        print(f"{out.relative_to(SITE)}: {len(x) / R:.2f} s, {m['integrated']} LUFS, true peak {m['truePeak']} dBTP, "
              f"sample peak {20 * np.log10(np.abs(x).max() + 1e-12):.1f} dBFS")
    return m


def music_bed(start: float, seconds: float) -> np.ndarray:
    return load(SRC / "music.wav")[int(start * R):int(start * R) + int(seconds * R)]


def fades(x: np.ndarray, s=0.03) -> np.ndarray:
    k = np.minimum(np.arange(len(x)), np.arange(len(x))[::-1]) / (s * R)
    return x * np.minimum(1, k)


def two_lines(first="Take a single atom.", second="It might decay in the next second.", pause=1.4, lead=0.8):
    a, _ = say(first)
    b, _ = say(second)
    return np.concatenate([gap(lead), a, gap(pause), b, gap(0.9)])


# ---- Loudness and mixing

ATOM = "Take a single atom. It might decay in the next second, or wait for a thousand years."


def lufs_vs_peak():
    """As the figure: a line, the line squashed, ticks twice a second; all at one sample peak."""
    voice, _ = say(ATOM)
    cli("sfx", "tick", TMP / "tick.wav")
    tick = load(TMP / "tick.wav")
    ticks = np.zeros(len(voice))
    for k in range(0, len(voice) - len(tick), R // 2):
        ticks[k:k + len(tick)] += tick
    squashed = np.tanh(8 * voice / np.abs(voice).max())
    for name, x in (("lufs-peak-voice", voice), ("lufs-peak-squashed", squashed), ("lufs-peak-ticks", ticks)):
        encode(name, x / np.abs(x).max() * db(-7))   # the figure's −1 dBFS, 6 dB down to spare the ears


def kweighting():
    """Two sounds of the same plain level (RMS): a line of speech and a deep hum. The ear hears the hum as much
    quieter, and so does the meter, because K-weighting turns the lowest frequencies down before measuring."""
    voice, _ = say("This line and the hum after it have exactly the same level.", "af_heart", 160)
    t = np.arange(int(3.2 * R)) / R
    hum = sum(a * np.sin(2 * np.pi * f * t) for f, a in ((42, 1.0), (84, 0.35), (126, 0.12)))
    hum *= np.minimum(1, np.minimum(t, t[::-1]) / 0.25)                  # soft in and out
    rms = lambda v: np.sqrt(np.mean(v[np.abs(v) > 1e-4] ** 2))
    level = db(-24)
    v, h = voice / rms(voice) * level, hum / rms(hum) * level
    out = {}
    for name, x in (("kweight-voice", v), ("kweight-hum", h)):
        out[name] = encode(name, fades(np.r_[gap(0.4), x, gap(0.5)], 0.03))
    print("LUFS:", {k: m["integrated"] for k, m in out.items()})


def normalise():
    voice = two_lines()
    x = voice * db(-7) + music_bed(12.0, len(voice) / R) * db(-25)   # a quiet recording over a bed 14 dB under it
    before = loudness(x)["integrated"]
    encode("normalise-before", x)
    encode("normalise-after", limit(x * db(-16 - before)))


def ducking():
    voice = two_lines()
    d = cli("duck", wav(TMP / "voice.wav", voice))
    gain = np.array(d["gain"])
    g = db(np.interp(np.arange(len(voice)) / R, np.arange(len(gain)) * 0.01, gain))
    music = music_bed(12.0, len(voice) / R) * db(-14)   # 10 dB under the voice; ducked, 18 dB under
    off, on = voice + music, voice + music * g
    master = -16 - loudness(on)["integrated"]      # one master gain for both: the voice is the same in each
    encode("duck-off", limit(off * db(master)))
    encode("duck-on", limit(on * db(master)))


def limiter():
    a, _ = say("And the result lands here.", "af_heart", 160)
    b, _ = say("The curve settles on its value.", "af_heart", 160)
    voice = np.concatenate([gap(1.0), a, gap(0.8), b, gap(0.8)])
    impact = load(SRC / "impact.wav")
    x = voice + music_bed(40.0, len(voice) / R) * db(-19)   # the bed 14 dB under the voice
    for at in (0.15, 1.0 + len(a) / R + 0.25):
        k = int(at * R)
        x[k:k + len(impact)] += impact[: len(x) - k] * db(-1)
    x *= db(-9 - loudness(x)["integrated"])   # pushed to −9 LUFS: the peaks go well over full scale
    print(f"hot mix: sample peak {20 * np.log10(np.abs(x).max()):.1f} dBFS")
    encode("limiter-off", np.clip(x, -1, 1))   # written as it is: everything over full scale is cut off
    encode("limiter-on", limit(x, -1.0))


# ---- Recording your voice

def noisy_take(uid="LJ001-0161", before=1.0, after=0.6, noise=-46, hum=-54):
    """A real reading with a room's steady noise under it: pink noise and a 60 Hz hum with two harmonics."""
    v = lj(uid)
    v *= db(-4) / np.abs(v).max()
    x = np.concatenate([gap(before), v, gap(after)])
    t = np.arange(len(x)) / R
    h = np.sin(2 * np.pi * 60 * t) + 0.5 * np.sin(2 * np.pi * 120 * t + 1) + 0.3 * np.sin(2 * np.pi * 180 * t + 2)
    return x + pink(len(x)) * db(noise) + h / np.sqrt(np.mean(h ** 2)) * db(hum)


def denoise():
    x = noisy_take()
    encode("denoise-take", x)
    for s in (0, 0.4, 0.8):
        y, _ = clean(x, "--denoise", "--strength", s, "--no-trim", "--no-highpass")
        encode(f"denoise-{int(s * 10)}", y)


def trim():
    x = noisy_take("LJ001-0151", before=1.3, after=1.2, noise=-52, hum=-60)
    y, info = clean(x)
    print("trim: kept", info)
    encode("trim-before", x)
    encode("trim-after", y)


def highpass():
    v = lj("LJ008-0288")
    v *= db(-5) / np.abs(v).max()
    x = np.concatenate([gap(0.6), v, gap(0.6)])
    # rumble: traffic and handling noise, nearly all of it under 60 Hz
    rumble = signal.sosfilt(signal.butter(4, 55, "low", fs=R, output="sos"), pink(len(x) + R))[R:]
    t = np.arange(len(x)) / R
    x = x + rumble / np.sqrt(np.mean(rumble ** 2)) * db(-24) + np.sin(2 * np.pi * 31 * t) * db(-32)
    y, _ = clean(x, "--no-trim")
    encode("highpass-before", x)
    encode("highpass-after", y)


# ---- Pronunciation

def pronunciation():
    line = "From Legendre to Alpöge, the zeros stay on the line."
    encode("lexicon-without", say(line, "af_heart", 160)[0])
    lex = [{"written": "Legendre", "spoken": "Le-zhahn-druh"}, {"written": "Alpöge", "spoken": "Alpuh-gay"}]
    encode("lexicon-with", say(line, "af_heart", 160, lex)[0])

    greek_letter()

    line = r"So \frac{dN}{dt} = -\lambda N gives the decay."
    encode("formula-raw", say_raw(line, "af_heart", 160))
    print("formula spoken:", respell(line, [])[0])
    encode("formula-table", say(line, "af_heart", 160)[0])

    line = "The Hermite polynomials are orthogonal."
    encode("ipa-without", say(line, "af_heart", 160)[0])
    lex = [{"written": "Hermite", "spoken": "air meet", "ipa": "ɛɹmˈiːt"}]
    encode("ipa-with", say(line, "af_heart", 160, lex)[0])


def greek_letter():
    line = "With every zero ρ, its mirror ρ̄ is a zero too."
    encode("rhobar-raw", say_raw(line, "af_heart", 160))
    encode("rhobar-table", say(line, "af_heart", 160)[0])


# ---- Pronunciation from a recording: the comparison table

PRONOUNCE = SITE / "public" / "media" / "pronounce"
# the owner's recordings, one file per term (<key>.wav, .flac or .m4a), plus <key>.ipa when the review's phonemes were
# edited before Keep; a term without a recording shows "not recorded yet"
PRONOUNCE_SRC = Path(os.environ.get("SX_PRONOUNCE_SRC", str(SRC / "pronounce")))
# key, term as written, the sample sentence it is read in
TERMS = [("llama", "LLaMA", "We fine-tuned LLaMA on our own data."),
         ("kubectl", "kubectl", "Check the pods with kubectl before you deploy."),
         ("sql", "SQL", "The results are stored in SQL tables."),
         ("nguyen", "Nguyen", "The proof is due to Nguyen and her students."),
         ("hermite", "Hermite", "The Hermite polynomials are orthogonal."),
         ("gpt", "GPT", "We asked GPT to summarise the paper.")]


def pronounce_table():
    """Before (the voice's default reading), the recording, and after (the reading learned from the recording), in
    the sentence of each term; `data/pronounce.json` for the table. Recordings are never made up: a term whose file
    is missing gets no recording and no after."""
    from splinx.anim import phonemes
    rows = []
    for key, term, line in TERMS:
        folder = PRONOUNCE / key
        x, _ = say(line, "af_heart", 160)
        encode("before", limit(x * db(-18 - loudness(x)["integrated"])), folder, quiet=True)
        row = {"key": key, "term": term, "line": line, "before": phonemes.default(term), "after": None,
               "recorded": False}
        src = next((PRONOUNCE_SRC / f"{key}{e}" for e in (".wav", ".flac", ".m4a") if (PRONOUNCE_SRC / f"{key}{e}").exists()), None)
        if src is not None:
            heard = phonemes.recognise(str(src), term)
            kept = PRONOUNCE_SRC / f"{key}.ipa"  # the phonemes the person kept in the review, when they edited them
            if kept.exists():
                heard["ipa"] = kept.read_text(encoding="utf-8").strip()
            rec = load(src)[int(max(0.0, heard["phonemes"][0]["start"] - 0.15) * R):int((heard["phonemes"][-1]["end"] + 0.2) * R)]
            encode("recording", limit(fades(rec) * db(-18 - loudness(rec)["integrated"])), folder, quiet=True)
            x, _ = say(line, "af_heart", 160, [{"written": term, "ipa": heard["ipa"]}])
            encode("after", limit(x * db(-18 - loudness(x)["integrated"])), folder, quiet=True)
            row.update(after=heard["ipa"], recorded=True)
        else:
            for old in ("recording.m4a", "after.m4a"):
                (folder / old).unlink(missing_ok=True)
        rows.append(row)
        print(f"pronounce/{key}: before {row['before']}, after {row['after'] or '(not recorded yet)'}")
    (SITE / "data" / "pronounce.json").write_text(json.dumps({"voice": "af_heart", "rows": rows}, ensure_ascii=False, indent=1) + "\n")


# ---- Narration panel

HALF = "A half-life is the time it takes for half the nuclei to decay."


def word_timing():
    x, w = say(HALF, "af_heart", 160)
    encode("word-timing", np.concatenate([gap(0.3), x, gap(0.4)]), words=w, offset=0.3)


def rates():
    for r in (130, 160, 190):
        x, _ = say(HALF, "af_heart", r)
        encode(f"rate-{r}", np.concatenate([gap(0.25), x, gap(0.35)]))


def pause():
    a, _ = say("Start with a circle of radius r.", "af_heart", 160)
    b, _ = say("Its area is pi r squared.", "af_heart", 160)
    for name, p in (("pause-0", 0.0), ("pause-08", 0.8)):
        encode(name, np.concatenate([gap(0.25), a, gap(p), b, gap(0.4)]))
    print(f"pause: the first line ends at {0.25 + len(a) / R:.2f} s")


def music_loop():
    """An 8 s bed looped once as the export places it (the next copy starts `cf` s before the last ends), against
    the bed simply played again: 8 s around the seam of each."""
    L, cf = 8.0, 2.0
    bed = music_bed(20.0, L)
    n = len(bed)
    cut = np.r_[bed, bed][int((L - 4) * R):int((L + 4) * R)]
    t = np.arange(n) / R
    u, v = np.clip(t / cf, 0, 1), np.clip((L - t) / cf, 0, 1)
    out = {}
    for name, fin, fout in (("loop-linear", u, v), ("loop-equal-power", np.sin(u * np.pi / 2), np.sin(v * np.pi / 2))):
        k = int((L - cf) * R)
        y = np.zeros(k + n)
        y[:n] += bed * fout
        y[k:] += bed * fin
        mid = L - cf / 2
        out[name] = y[int((mid - 4) * R):int((mid - 4) * R) + len(cut)]
    lvl = float(db(-4)) / max(np.abs(cut).max(), *(np.abs(y).max() for y in out.values()))
    encode("loop-cut", cut * lvl)
    for name, y in out.items():
        encode(name, y * lvl)
    print(f"loop: the cut at 4.0 s, the crossfade from {4.0 - cf / 2} to {4.0 + cf / 2} s")


# ---- the voice table: every English voice, three kinds of line, at one rate

LINES = {
    "explains": "The noise is added in small steps, and the network learns to take it away.",
    "asks": "So what is left of the picture after a thousand steps?",
    "formula": r"The decay law is \frac{dN}{dt} = -\lambda N, with \lambda the decay constant.",
}
RATE = 160


def voice_table():
    names = [v for v in speech.voices() if v[0] in "ab"]
    for key, text in LINES.items():
        for v in names:
            x, _ = say(text, v, RATE, [])
            x = np.concatenate([gap(0.08), x, gap(0.2)])
            # every voice at the same speech loudness, as the panel evens out lines (−18 LUFS)
            x = limit(x * db(-18 - loudness(x)["integrated"]))
            encode(v, x, VOICES / key, quiet=True)
        print(f"voices/{key}: {len(names)} samples")
    (SITE / "data" / "voices.json").write_text(json.dumps({"rate": RATE, "lines": LINES, "voices": names}, indent=1) + "\n")


JOBS = {"lufs": lufs_vs_peak, "kweight": kweighting, "normalise": normalise, "duck": ducking, "limiter": limiter,
        "denoise": denoise, "trim": trim, "highpass": highpass, "pronunciation": pronunciation, "greek": greek_letter,
        "words": word_timing, "rates": rates, "pause": pause, "loop": music_loop, "--voices": voice_table,
        "--pronounce": pronounce_table}

if __name__ == "__main__":
    for job in sys.argv[1:] or [j for j in JOBS if not j.startswith("--")]:
        JOBS[job]()
