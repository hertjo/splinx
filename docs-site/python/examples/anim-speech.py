# Examples for splinx.anim.speech. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown. Draft narration uses the system's voice (macOS say, Windows speech, espeak elsewhere).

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
    sx.text(f"{d:.2f} s of draft narration", 170, 118, 11, "#16143C", anchor="center")

# %% narrator
from splinx import draw as sx

lines = ["Take a circle.", "Cut it into thin wedges.", "Lay them side by side: a rectangle appears."]
with sx.doc("narration-timing", 380, 130):
    sx.text("draft narration, timed at 150 and 220 words a minute", 20, 20, 11, "#16143C")
    for row, rate in enumerate([150, 220]):
        sx.narrator(rate=rate)                              # every draft from now on at this rate
        x, y = 70, 42 + 40 * row
        sx.text(f"{rate} wpm", 62, y + 15, 9, "#6C6A8E", anchor="right")
        for k, line in enumerate(lines):
            d = sx.audio_duration(sx.speak(line))
            sx.rect(x, y, 30 * d - 2, 22, radius=3, fill=["#9FD3F5", "#3B5BDB", "#16143C"][k], stroke=None)
            x += 30 * d
        sx.text(f"{(x - 70) / 30:.1f} s", x + 6, y + 15, 9, "#16143C")
