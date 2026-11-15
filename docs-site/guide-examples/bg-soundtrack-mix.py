import numpy as np
from splinx import draw as sx

# The export's mix: every clip delayed to its start, scaled by its volume and summed sample by sample (amix with
# normalize=0), then padded or trimmed to the animation's length. Two narration lines, a sound effect and a music
# bed at volume 0.3; the waveforms are synthetic, the mix is their exact sum.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
RATE, LEN = 400, 8.0                          # drawing samples per second, the animation's length (s)
rng = np.random.default_rng(3)


def speech(dur):
    t = np.arange(int(dur * RATE)) / RATE
    syll = 0.5 + 0.5 * np.sin(2 * np.pi * 3.2 * t) ** 2       # syllables
    env = np.minimum(1, t / 0.08) * np.minimum(1, (dur - t) / 0.15)
    return 0.7 * env * syll * np.sin(2 * np.pi * 37 * t + rng.normal(0, 0.6, t.size))


def click(dur):
    t = np.arange(int(dur * RATE)) / RATE
    return 0.9 * np.exp(-t / 0.08) * np.sin(2 * np.pi * 61 * t)


def music(dur):
    t = np.arange(int(dur * RATE)) / RATE
    return 0.8 * np.sin(2 * np.pi * 23 * t) * (0.6 + 0.4 * np.sin(2 * np.pi * 0.5 * t))


CLIPS = [("narration 1", speech(3.0), 0.0, 1.0, ORANGE), ("narration 2", speech(2.6), 4.2, 1.0, ORANGE),
         ("sound", click(0.6), 2.4, 1.0, BLUE), ("music", music(9.0), 0.0, 0.3, DIM)]
X0, U, RH = 110, 60, 22                        # page x of 0 s, pt per second, half height of a row
X = lambda t: X0 + U * t


def wave(y, x, gain, col, t0=0.0):
    t = t0 + np.arange(x.size) / RATE
    keep = t <= LEN
    sx.poly(list(zip(X(t[keep]), y - RH * gain * x[keep])), stroke=col, width=0.7)


mix = np.zeros(int(LEN * RATE))
with sx.doc("bg-soundtrack-mix", 680, 346):
    for r, (name, x, start, vol, col) in enumerate(CLIPS):
        y = 30 + 50 * r
        sx.line(X(0), y, X(LEN), y, stroke="#E3E5EE", width=0.8)
        wave(y, x, vol, col, start)
        sx.text(name, X0 - 14, y, 16, INK, anchor="right", valign="middle")
        if vol != 1:
            sx.tex(f"$g = {vol:g}$", X(LEN) + 8, y + 4, 16, DIM)
        n0 = int(round(start * RATE))
        k = min(x.size, mix.size - n0)
        mix[n0:n0 + k] += vol * x[:k]
    y = 270
    for lv in (-1, 1):
        sx.line(X(0), y - RH * lv, X(LEN), y - RH * lv, stroke=DIM, width=0.7, dash=[2, 2])
    sx.line(X(0), y, X(LEN), y, stroke="#E3E5EE", width=0.8)
    wave(y, mix, 1.0, INK)
    sx.text("mix", X0 - 14, y, 16, INK, anchor="right", valign="middle")
    sx.tex("$\\pm 1$", X(LEN) + 8, y - RH + 4, 16, DIM)
    sx.line(X(0), 314, X(LEN), 314, stroke=INK, width=0.9)
    for s in range(0, int(LEN) + 1, 2):
        sx.line(X(s), 314, X(s), 318, stroke=INK, width=0.9)
    sx.text("0 s", X(0), 336, 16, DIM, anchor="center")
    sx.text("animation's end", X(LEN), 336, 16, DIM, anchor="center")
