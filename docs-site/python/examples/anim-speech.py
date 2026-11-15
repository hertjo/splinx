# Examples for splinx.anim.speech. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown. Narration uses the neural voice when splinx[voice] is installed, else the system's (macOS say, Windows
# speech, espeak elsewhere).

# %% speak
import subprocess
import numpy as np
from splinx import draw as sx

path = sx.speak("A circle of radius r has area pi r squared.")   # an audio file, made once and cached
d = sx.audio_duration(path)
raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "s16le", "-ac", "1", "-ar", "4000", "-"],
                     capture_output=True).stdout
s = np.frombuffer(raw, "<i2") / 32768
env = np.abs(s[: len(s) // 20 * 20]).reshape(-1, 20).max(1)          # the loudness, 200 per second
with sx.doc("speak", 340, 130):
    P = sx.Plot(20, 20, 300, 70, (0, d), (-1, 1))
    xs = np.linspace(0, d, len(env))
    P.area(xs, -env / env.max(), env / env.max(), "#3B5BDB", 70)
    sx.text(f"{d:.2f} s of narration", 170, 118, 11, "#16143C", anchor="center")

# %% narrator
from splinx import draw as sx

lines = ["Take a circle.", "Cut it into thin wedges.", "Lay them side by side: a rectangle appears."]
with sx.doc("narration-timing", 380, 130):
    sx.text("narration, timed at 150 and 220 words a minute", 20, 20, 11, "#16143C")
    for row, rate in enumerate([150, 220]):
        sx.narrator(rate=rate)                              # every line from now on at this rate
        x, y = 70, 42 + 40 * row
        sx.text(f"{rate} wpm", 62, y + 15, 9, "#6C6A8E", anchor="right")
        for k, line in enumerate(lines):
            d = sx.audio_duration(sx.speak(line))
            sx.rect(x, y, 30 * d - 2, 22, radius=3, fill=["#9FD3F5", "#3B5BDB", "#16143C"][k], stroke=None)
            x += 30 * d
        sx.text(f"{(x - 70) / 30:.1f} s", x + 6, y + 15, 9, "#16143C")

# %% engines
from splinx import draw as sx
from splinx.anim import speech

found = speech.engines()                                 # best first: the neural voice, then the system's
with sx.doc("engines", 340, 90):
    sx.text("speech engines on this computer, best first", 20, 22, 11, "#16143C")
    for k, e in enumerate(found):
        sx.rect(20 + 105 * k, 38, 95, 30, radius=4, fill="#3B5BDB" if e == "kokoro" else "#9FD3F5", stroke=None)
        sx.text(e, 67 + 105 * k, 58, 11, "#FFFFFF" if e == "kokoro" else "#16143C", anchor="center")

# %% engine
from splinx import draw as sx
from splinx.anim import speech

asks = [{}, {"voice": "bm_george"}, {"voice": "Daniel"}, {"name": "system"}]   # what picks which engine
with sx.doc("engine", 340, 130):
    for k, a in enumerate(asks):
        label = ", ".join(f"{key}={v!r}" for key, v in a.items()) or "the default"
        sx.text(label, 150, 26 + 26 * k, 11, "#16143C", anchor="right")
        sx.text(f"→ {speech.engine(**a)}", 165, 26 + 26 * k, 11, "#3B5BDB")

# %% voices
from splinx import draw as sx
from splinx.anim import speech

names = [v for v in speech.voices() if v[0] in "ab"]    # the English voices: a American, b British
with sx.doc("voices", 380, 150):
    sx.text(f"{len(names)} English neural voices", 20, 22, 11, "#16143C")
    for k, v in enumerate(names):
        sx.text(v, 20 + 90 * (k % 4), 44 + 13 * (k // 4), 9, "#3B5BDB" if v == "af_heart" else "#6C6A8E")
