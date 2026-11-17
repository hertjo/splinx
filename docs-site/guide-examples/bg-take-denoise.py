import os
import subprocess
import wave

import numpy as np
from scipy.signal import resample_poly
from splinx import draw as sx
from splinx.anim import speech
from splinx.client import find_cli

# A noisy take cleaned by the app's own code (splinx-cli audio clean, the steps run when a take loads). The take is a
# line read by the neural voice at 48 kHz with 0.9 s of room tone before it and 1.1 s after, and a steady hiss at
# about -50 dBFS added throughout. Cleaned with the high-pass and noise reduction at strength 0.5 (trim off, so the
# two keep the same length): the noise profile is the quietest half second, and each band is turned down by how
# little it rises above it, gain max(floor, 1 - alpha N/|X|^2), smoothed over 5 bands and released slowly.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
R, FFT, HOP = 48_000, 1024, 256
cli = os.environ.get("SPLINX_CLI") or find_cli()

with wave.open(speech.speak("Take a single atom. It might decay in the next second, or wait for a thousand years.",
                            "am_onyx")) as f:
    voice = resample_poly(np.frombuffer(f.readframes(f.getnframes()), "<i2") / 32768, R // f.getframerate(), 1)
take = np.concatenate([np.zeros(int(0.9 * R)), voice, np.zeros(int(1.1 * R))])
hiss = np.convolve(np.random.default_rng(7).standard_normal(len(take)), [0.6, 0.3, 0.1], mode="same")
take += hiss * 10 ** (-50 / 20) / np.sqrt(np.mean(hiss ** 2))
with wave.open("take.wav", "wb") as f:
    f.setnchannels(1), f.setsampwidth(2), f.setframerate(R)
    f.writeframes((np.clip(take, -1, 1) * 32767).astype("<i2").tobytes())


def read_float(path):
    import scipy.io.wavfile
    return scipy.io.wavfile.read(path)[1].astype(float)


def cleaned(*flags):
    subprocess.run([cli, "audio", "clean", "take.wav", "out.wav", "--no-trim", *flags], check=True, capture_output=True)
    return read_float("out.wav")


before = cleaned()                      # high-pass only: what the noise reduction starts from
after = cleaned("--denoise", "--strength", "0.5")
T = len(take) / R

# the STFT the code uses: frames centred every 256 samples, sqrt-Hann windows
win = np.sqrt(0.5 - 0.5 * np.cos(2 * np.pi * np.arange(FFT) / FFT))


def stft(x):
    pad = np.concatenate([np.zeros(FFT // 2), x, np.zeros(2 * FFT)])
    k = (len(x) + FFT) // HOP
    frames = np.stack([pad[i * HOP:i * HOP + FFT] * win for i in range(k)])
    return np.abs(np.fft.rfft(frames, axis=1)) ** 2


S0, S1 = stft(before), stft(after)
# the quietest half second, as the code picks it (whole frames, not the padded ends)
span = int(0.5 * R) // HOP
energy = S0.sum(1)
runs = np.convolve(energy, np.ones(span), mode="valid")
ok = np.arange(len(runs))
best = int(ok[(ok >= 2) & (ok + span + 2 <= len(energy))][np.argmin(runs[(ok >= 2) & (ok + span + 2 <= len(energy))])])
t_noise = (best * HOP - FFT / 2) / R

KHZ = 8.0
bins = int(KHZ * 1000 / (R / FFT)) + 1
LO, HI = -22.0, 50.0                    # dB range shown (relative)


def picture(S):
    d = 10 * np.log10(S[:, :bins].T + 1e-12)
    u = np.clip((d - LO) / (HI - LO), 0, 1)[::-1]
    # white through blue to ink
    c0, c1, c2 = np.array([255, 255, 255]), np.array([59, 91, 219]), np.array([22, 20, 60])
    rgb = np.where(u[..., None] < 0.6, c0 + (c1 - c0) * (u[..., None] / 0.6), c1 + (c2 - c1) * ((u[..., None] - 0.6) / 0.4))
    return rgb.astype(np.uint8)


def level(x):
    n = len(x) // 480 * 480
    return 20 * np.log10(np.sqrt((x[:n].reshape(-1, 480) ** 2).mean(1)) + 1e-9)


L0, L1 = level(before), level(after)
quiet = lambda L: np.median(np.concatenate([L[5:80], L[-100:-5]]))  # the room tone before and after the line
q0, q1 = quiet(L0), quiet(L1)
print(f"room tone {q0:.1f} -> {q1:.1f} dBFS, noise profile at {t_noise:.2f} s")

X0, W, H = 62, 600, 104
X = lambda t: X0 + W * t / T
P1, P2, P3 = 40, 180, 320
with sx.doc("bg-take-denoise", X0 + W + 30, P3 + 140):
    for y0, S, title in ((P1, S0, "as recorded, with a steady hiss"), (P2, S1, "cleaned: noise reduction at strength 0.5")):
        sx.image(picture(S), X0, y0, W, H, name=f"spec{y0}", smooth=True)
        sx.rect(X0, y0, W, H, fill=None, stroke=FAINT, width=0.7)
        sx.text(title, X0, y0 - 8, 12, INK)
        for k in (0, 2, 4, 6, 8):
            y = y0 + H - H * k / KHZ
            sx.line(X0 - 4, y, X0, y, stroke=INK, width=0.8)
            sx.text(f"{k}", X0 - 8, y, 10.5, DIM, anchor="right", valign="middle")
        sx.text("kHz", X0 - 8, y0 - 13, 10.5, DIM, anchor="right")
    # where the noise profile came from
    a, b = X(t_noise), X(t_noise + 0.5)
    sx.line(a, P1 + H + 6, b, P1 + H + 6, stroke=ORANGE, width=1.6)
    sx.line(a, P1 + H + 3, a, P1 + H + 9, stroke=ORANGE, width=1.2)
    sx.line(b, P1 + H + 3, b, P1 + H + 9, stroke=ORANGE, width=1.2)
    sx.text("noise profile: the quietest 0.5 s", b + 8, P1 + H + 10, 11, ORANGE, valign="middle")
    # the level every 10 ms, before and after
    top, bot = 10.0, -80.0
    Y = lambda d: P3 + 90 * (top - np.clip(d, bot, top)) / (top - bot)
    for d in (0, -30, -60):
        sx.line(X0, Y(d), X0 + W, Y(d), stroke=FAINT, width=0.5)
        sx.text(f"{d}".replace("-", "−"), X0 - 8, Y(d), 10.5, DIM, anchor="right", valign="middle")
    sx.text("dBFS", X0 - 8, P3 - 13, 10.5, DIM, anchor="right")
    sx.text("level every 10 ms", X0, P3 - 8, 12, INK)
    ts = (np.arange(len(L0)) + 0.5) * 0.01
    sx.polyline(np.c_[[X(t) for t in ts], Y(L0)], stroke="#AEB6EE", width=1.0)
    sx.polyline(np.c_[[X(t) for t in ts], Y(L1)], stroke=BLUE, width=1.2)
    sx.text(f"as recorded −{-q0:.0f} dBFS", X(T) - 4, Y(q0) - 5, 11, DIM, anchor="right")
    sx.text(f"cleaned −{-q1:.0f} dBFS", X(T) - 4, Y(q1) + 14, 11, BLUE, anchor="right")
    yb = P3 + 102
    sx.line(X0, yb, X0 + W, yb, stroke=INK, width=0.9)
    for s in range(0, int(T) + 1):
        sx.line(X(s), yb, X(s), yb + 4, stroke=INK, width=0.9)
        sx.text(f"{s} s", X(s), yb + 17, 11, DIM, anchor="center")
