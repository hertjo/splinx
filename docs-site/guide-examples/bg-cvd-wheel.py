import colorsys
import numpy as np
from splinx import draw as sx

# The hue circle at full saturation and brightness, unrolled into a strip, as it looks, and through the two
# colour-blindness proofs. Each colour goes through the proof's conversion (crates/color/src/cms/mod.rs,
# simulate_cvd): sRGB decoded to linear light, multiplied by the Machado, Oliveira and Fernandes (2009) matrix at
# full severity, clipped to [0, 1] and encoded back. (The canvas reads the same conversion from a 17^3 table.)
INK, DIM = "#16143C", "#6B6F86"
PROT = np.array([[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]])
DEUT = np.array([[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]])


def to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(v):
    return np.where(v <= 0.0031308, v * 12.92, 1.055 * np.maximum(v, 0) ** (1 / 2.4) - 0.055)


def simulate(rgb, M):
    return to_srgb(np.clip(to_linear(rgb) @ M.T, 0, 1))


N = 360
hues = np.array([colorsys.hsv_to_rgb(i / N, 1, 1) for i in range(N)])
ROWS = [("full colour vision", hues), ("protanopia", simulate(hues, PROT)), ("deuteranopia", simulate(hues, DEUT))]

with sx.doc("bg-cvd-wheel", 640, 236):
    x0, w, h = 150, 470, 40
    for k, (name, rgb) in enumerate(ROWS):
        y = 14 + k * 62
        arr = np.repeat((np.clip(rgb, 0, 1) * 255).round().astype(np.uint8)[None, :, :], 4, axis=0)
        sx.image(arr, x0, y, w, h, name=f"strip{k}")
        sx.text(name, x0 - 12, y + h / 2 + 5, 14, INK, anchor="right")
    for deg in (0, 60, 120, 180, 240, 300, 360):
        x = x0 + w * deg / 360
        sx.text(f"{deg}°", x, 224, 14, DIM, anchor="center")
