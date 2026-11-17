"""The waveforms of the sound examples: every file under `public/media/audio/` decoded with ffmpeg and summed up into
buckets (the peak and the RMS of each), written to `data/audio-peaks.json`.

    python scripts/audio_peaks.py

The site's audio player reads it at build time and draws the waveform before the sound is loaded (`preload="none"`),
so a page with many examples downloads none of them until one is played. Each entry holds the duration in seconds,
`peaks` and `rms` as integers in 1/10000 of full scale, `BUCKETS_PER_SECOND` buckets a second, and the word times
of `<name>.words.json` when there is one. The player scales the heights by the loudest peak and draws them with the
app's curve, (|a|/P)^0.6.
"""
from __future__ import annotations

import json
import subprocess
from pathlib import Path

import numpy as np

SITE = Path(__file__).resolve().parent.parent
AUDIO = SITE / "public" / "media" / "audio"
DATA = SITE / "data" / "audio-peaks.json"
RATE = 24_000
BUCKETS_PER_SECOND = 80
EXTS = {".m4a", ".mp3", ".wav", ".ogg", ".flac", ".aac"}


def decode(path: Path) -> np.ndarray:
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"],
                         check=True, capture_output=True).stdout
    return np.frombuffer(raw, "<f4").astype(np.float64)


def summary(path: Path) -> dict:
    x = decode(path)
    seconds = len(x) / RATE
    n = max(1, round(seconds * BUCKETS_PER_SECOND))
    edges = np.linspace(0, len(x), n + 1).astype(int)
    peaks, rms = [], []
    for a, b in zip(edges[:-1], edges[1:]):
        seg = x[a:max(b, a + 1)]
        peaks.append(int(round(min(np.abs(seg).max(), 1.0) * 10_000)))
        rms.append(int(round(min(np.sqrt(np.mean(seg ** 2)), 1.0) * 10_000)))
    out = {"duration": round(seconds, 3), "peaks": peaks, "rms": rms}
    words = path.with_suffix(".words.json")
    if words.exists():
        out["words"] = [[w["text"], w["start"], w["end"]] for w in json.loads(words.read_text())]
    return out


def main() -> dict:
    files = sorted(p for p in AUDIO.rglob("*") if p.suffix.lower() in EXTS)
    data = {p.relative_to(AUDIO).with_suffix("").as_posix(): summary(p) for p in files}
    DATA.write_text(json.dumps(data, separators=(",", ":")) + "\n")
    print(f"{len(data)} waveforms -> {DATA.relative_to(SITE)} ({DATA.stat().st_size // 1024} KB)")
    return data


if __name__ == "__main__":
    main()
