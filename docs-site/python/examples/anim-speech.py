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

# %% words
import subprocess
import numpy as np
from splinx import draw as sx
from splinx.anim import speech

path = sx.speak("The slope of the tangent is the derivative.")
ws = speech.words(path)                                    # [{"text", "start", "end"}], seconds into the file
d = sx.audio_duration(path)
raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "s16le", "-ac", "1", "-ar", "4000", "-"],
                     capture_output=True).stdout
s = np.frombuffer(raw, "<i2") / 32768
env = np.abs(s[: len(s) // 20 * 20]).reshape(-1, 20).max(1)       # the loudness, 200 per second
env /= env.max()
with sx.doc("speech-words", 440, 170):
    P = sx.Plot(20, 20, 400, 60, (0, d), (-1, 1))
    for k, w in enumerate(ws):                             # each word's span, shaded in turn
        x0, x1 = float(P.X(w["start"])), float(P.X(w["end"]))
        sx.rect(x0, 18, x1 - x0, 64, fill="#EEF2FB" if k % 2 == 0 else "#FFFFFF", stroke=None)
        y = 100 if k % 2 == 0 else 118                     # short words alternate rows so labels never touch
        sx.line(x0, 84, x0, y - 10, stroke="#C9CCDA", width=0.6)
        sx.text(w["text"], x0 + 2, y, 9, "#16143C")
    xs = np.linspace(0, d, len(env))
    P.area(xs, -env, env, "#3B5BDB", 70)
    sx.line(20, 140, 420, 140, stroke="#16143C", width=0.8)
    for t in np.arange(0, d, 0.5):
        sx.line(float(P.X(t)), 140, float(P.X(t)), 144, stroke="#16143C", width=0.8)
        sx.text(f"{t:.1f} s", float(P.X(t)), 158, 9, "#6C6A8E", anchor="center")

# %% align
import subprocess
import numpy as np
from splinx import draw as sx
from splinx.anim import speech

line = "The slope of the tangent is the derivative."
voice = sx.speak(line)
# a stand-in for a recording: the same line spoken 25 % slower, after 0.7 s of silence
subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", voice, "-af", "atempo=0.8,adelay=700:all=1", "take.wav"], check=True)
found = speech.align("take.wav", line.split())             # [(start, end)] of each word in the take, or None
truth = [(0.7 + w["start"] / 0.8, 0.7 + w["end"] / 0.8) for w in speech.words(voice)]
err = 1000 * np.median([abs(a - b) for f, t in zip(found, truth) for a, b in zip(f, t)])
d = sx.audio_duration("take.wav")
with sx.doc("speech-align", 460, 156):
    P = sx.Plot(110, 20, 330, 80, (0, d), (0, 2))
    for row, (label, spans, fill) in enumerate([("the voice's timing,\nmoved and slowed", truth, "#FFFFFF"),
                                                ("found by align", found, "#DDEFFA")]):
        y = 26 + 40 * row
        sx.text(label, 100, y + 13, 9, "#6C6A8E", anchor="right", valign="middle")
        for k, (a, b) in enumerate(spans):
            x0, x1 = float(P.X(a)), float(P.X(b))
            sx.rect(x0, y, x1 - x0, 26, fill=fill, stroke="#3B5BDB", width=0.8)
    sx.line(110, 104, 440, 104, stroke="#16143C", width=0.8)
    for t in range(0, int(d) + 1):
        sx.line(float(P.X(t)), 104, float(P.X(t)), 108, stroke="#16143C", width=0.8)
        sx.text(f"{t} s", float(P.X(t)), 121, 9, "#6C6A8E", anchor="center")
    sx.text(f"median difference between the two: {err:.0f} ms", 440, 142, 9, "#16143C", anchor="right")

# %% lexicon
import json
import os
from splinx import draw as sx
from splinx.anim import speech
from splinx.anim.lexicon import respell

# the app passes the document's and the global pronunciations this way; a script can set them the same way
os.environ["SPLINX_LEXICON"] = json.dumps([
    {"written": "DDPM", "spoken": "D D P M"},
    {"kind": "regex", "written": r"v(\d+)", "spoken": r"version \1"},
    {"kind": "latex", "written": r"\mathcal{L}", "spoken": "the loss"},
])
entries = speech.lexicon()                                 # the list sx.speak reads every line through
spoken, _ = respell(r"In v2 the DDPM trains on $\mathcal{L}$.", entries)
with sx.doc("speech-lexicon", 380, 40 + 26 * len(entries) + 50):
    sx.text("kind", 20, 24, 9, "#6C6A8E")
    sx.text("written", 90, 24, 9, "#6C6A8E")
    sx.text("spoken", 220, 24, 9, "#6C6A8E")
    for k, e in enumerate(entries):
        y = 48 + 26 * k
        sx.text(e.get("kind", "word"), 20, y, 10, "#6C6A8E")
        sx.text(e["written"], 90, y, 10, "#16143C", font="JetBrains Mono")
        sx.text(e["spoken"], 220, y, 10, "#3B5BDB")
    y = 48 + 26 * len(entries) + 14
    sx.line(20, y - 18, 360, y - 18, stroke="#C9CCDA", width=0.6)
    sx.text(f"read as: {spoken}", 20, y, 10, "#16143C")

# %% pronounce  [no picture]
from splinx import draw as sx
from splinx.anim import speech
from splinx.anim.lexicon import respell

sx.pronounce("DDPM", "D D P M")                            # this script's own entries, after the app's
sx.pronounce("Kokoro", ipa="kˈOkəɹO")                      # a phoneme spelling for the neural voice
print(respell("The DDPM paper, read by Kokoro.", speech.lexicon())[0])
# from a recording: a voice told to say "win" stands in for a person here
said = speech.speak("Nguyen", "bm_george", engine="kokoro", lexicon=[{"written": "Nguyen", "ipa": "wˈɪn"}])
print(sx.pronounce("Nguyen", recording=said)[-1]["ipa"])   # the phonemes heard, stored as the entry's ipa

# %% wpm  [no picture]
from splinx.anim import speech

line = "A diffusion model learns to undo noise, one small step at a time, until a clear picture is left."
for pace in (140, 180):
    path = speech.speak(line, wpm=pace)                    # a measured pace, pauses included
    print(pace, "asked,", round(speech.wpm(path)), "measured")

# %% onset_times  [no picture]
import numpy as np
from splinx.anim import speech

rate = 24000
t = np.arange(rate) / rate
x = np.where((t > 0.2) & (t < 0.5) | (t > 0.7), np.sin(2 * np.pi * 180 * t), 0.0)   # two words after pauses
model = [(0.24, 0.54), (0.74, 0.98)]                       # reported 40 ms after the sound rises
print([(round(a, 3), round(b, 3)) for a, b in speech.onset_times(x, rate, model)])  # starts on the rises, ends moved too
