import wave
import numpy as np
from splinx import draw as sx

RATE = 48000

def write_wav(path, samples):
    with wave.open(path, "wb") as f:
        f.setnchannels(1); f.setsampwidth(2); f.setframerate(RATE)
        f.writeframes((np.clip(samples, -1, 1) * 32767).astype("<i2").tobytes())

# two sounds made here so the example runs anywhere: a short click and a quiet two-note bed
t = np.arange(int(0.08 * RATE)) / RATE
write_wav("click.wav", np.sin(2 * np.pi * 1200 * t) * np.exp(-t * 60))
t = np.arange(int(6 * RATE)) / RATE
write_wav("bed.wav", 0.4 * (np.sin(2 * np.pi * 220 * t) + np.sin(2 * np.pi * 330 * t)) / 2)

dots = [(80 + 80 * k, 110) for k in range(4)]
for k, (x, y) in enumerate(dots):
    sx.sound("click.wav", volume=0.8)                 # starts now; does not change the timing
    sx.play(sx.FadeIn(lambda x=x, y=y: sx.circle(x, y, 18, fill="#3B5BDB", stroke=None), shift=(0, -30)),
            duration=0.5)
    sx.wait(0.3)
with sx.voiceover(text="Four samples, and a click for each one."):
    sx.play(sx.FadeIn(lambda: sx.text("n = 4", 200, 180, 16, "#16143C", anchor="center")), duration=0.6)

# the music bed under the whole video, kept low so the narration stays clear
a = sx.Anim("explainer-video-sound-and-music", 400, 220, fps=24, audio={"path": "bed.wav", "volume": 0.25})
for s in a.sounds:
    print(f"{s['start']:5.2f} s  {s.get('text') or s['path']}")
a.mp4()                                               # narration, clicks and bed mixed into one track
