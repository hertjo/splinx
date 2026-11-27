import numpy as np

from splinx import draw as sx
import splinx.math as sm
from splinx.math.theme import phase_lut

# Figure style v2: values on one axis, short labels only; the maths is in the caption.
# Each strip is the Domain Coloring effect's own picture of f(z) = exp(i Re z) over -π ≤ Re z ≤ π, so the phase runs
# from -π to π left to right, in the three palettes; under them the OKLab lightness L of each loop on the same axis.
INK, DIM, FAINT = "#16143C", "#62667E", "#C9CCDA"
X0, W = 120, 680
NAMES = [("splinx", "#1EAAF3"), ("perceptual", "#2B8A3E"), ("classic", "#E8590C")]


def srgb_lin(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def lin_srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, 12.92 * c, 1.055 * c ** (1 / 2.4) - 0.055)


def oklab(rgb):
    c = srgb_lin(rgb)
    lms = c @ np.array([[0.4122214708, 0.2119034982, 0.0883024619], [0.5363325363, 0.6806995451, 0.2817188376],
                        [0.0514459929, 0.1073969566, 0.6299787005]])
    return np.cbrt(lms) @ np.array([[0.2104542553, 1.9779984951, 0.0259040371], [0.7936177850, -2.4285922050, 0.7827717662],
                                    [-0.0040720468, 0.4505937099, -0.8086757660]])


def from_oklab(lab):
    lms = lab @ np.array([[1, 1, 1], [0.3963377774, -0.1055613458, -0.0894841775], [0.2158037573, -0.0638541728, -1.2914855480]])
    lin = lms ** 3 @ np.array([[4.0767416621, -1.2684380046, -0.0041960863], [-3.3077115913, 2.6097574011, -0.7034186147],
                               [0.2309699292, -0.3413193965, 1.7076147010]])
    return lin_srgb(lin)


def table(name):
    """The palette's 256 colours, as the engine builds them (splinx_math::domain::lut)."""
    n = np.arange(256) / 256
    if name == "splinx":
        return phase_lut(256) / 255.0
    if name == "perceptual":
        h = np.radians(30 + 360 * n)
        return np.round(from_oklab(np.stack([np.full(256, 0.72), 0.125 * np.cos(h), 0.125 * np.sin(h)], 1)) * 255) / 255
    hsv = 6 * n
    x = 1 - np.abs(hsv % 2 - 1)
    one, zero = np.ones(256), np.zeros(256)
    sectors = [(one, x, zero), (x, one, zero), (zero, one, x), (zero, x, one), (x, zero, one), (one, zero, x)]
    seg = hsv.astype(int)
    rgb = np.stack([np.choose(seg, [s[ch] for s in sectors]) for ch in range(3)], 1)
    return np.round(rgb * 255) / 255


with sx.doc("bg-complex-palettes", 900, 420):
    for k, (name, col) in enumerate(NAMES):
        y = 20 + k * 44
        sm.live_domain((X0, y, W, 32), "exp(i * re(z))", cx=0, cy=0, span=2 * np.pi, palette=name, modulus="none",
                       brightness=1.0)
        sx.text(name, X0 - 10, y + 16, 12, col, anchor="right", valign="middle")
    Q = sx.Plot(X0, 175, W, 190, (-np.pi, np.pi), (0.35, 1.0))
    for v in (0.4, 0.6, 0.8, 1.0):
        sx.line(Q.x0, Q.Y(v), Q.x0 + Q.w, Q.Y(v), stroke=FAINT, width=0.6)
        sx.text(f"{v:.1f}", Q.x0 - 8, Q.Y(v), 11, DIM, anchor="right", valign="middle")
    xs = np.linspace(-np.pi, np.pi, 512, endpoint=False)
    for name, col in NAMES:
        t = table(name)
        k = ((xs % (2 * np.pi)) / (2 * np.pi) * 256).astype(int) % 256
        L = oklab(t[k])[:, 0]
        sx.poly(list(zip(Q.X(xs), Q.Y(L))), stroke=col, width=1.8, fill=None)
        sx.text(name, Q.x0 + Q.w + 8, Q.Y(L[-1]), 11, col, valign="middle")
    for a, lab in ((-np.pi, "−π"), (-np.pi / 2, "−π/2"), (0, "0"), (np.pi / 2, "π/2"), (np.pi, "π")):
        sx.line(Q.X(a), Q.y0 + Q.h, Q.X(a), Q.y0 + Q.h + 4, stroke=INK, width=0.8)
        sx.text(lab, Q.X(a), Q.y0 + Q.h + 16, 11, DIM, anchor="center")
    sx.text("arg f", Q.x0 + Q.w + 8, Q.y0 + Q.h + 12, 12, INK)
    sx.text("L", Q.x0, Q.y0 - 14, 12, INK)
