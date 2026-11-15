import numpy as np
from splinx import draw as sx

# The opening scene, silent: 1500 unstable nuclei in 3D, seen by an orbiting camera, decaying at random.
W, H = 960, 540
BG, INK, MUTED, HAIR = "#0B0D14", "#ECE7DF", "#9298A8", "#2A2F3D"
NUC, AMBER, SPENT = "#A9C7FF", "#FFB454", "#3A4050"   # alive, the moment of decay, a spent nucleus
SERIF = "Source Serif 4"

rng = np.random.default_rng(39)
N0 = 1500
CLOUD = rng.normal(0, 0.42, (N0, 3))                  # positions in 3D
CLOUD_LIFE = rng.exponential(1 / np.log(2), N0)      # lifetimes, in half-lives (a chance of ln 2 per half-life)
HL = 3.2                                             # seconds of video per half-life
OPEN = [(0.0, sx.Camera(-30, 10, 1.9)), (0.55, sx.Camera(15, 22, 1.3)), (1.0, sx.Camera(55, 28, 1.05))]
span = {}                                            # when things start: read by the drawings as they render
cloud_in = sx.Value(0.0)


def here():
    """The timeline's length so far: where the next beat starts."""
    return sx.sequence().duration


def project(cam, P):
    """Screen points and depth of 3D points seen by `cam`, in perspective: nearer points spread wider."""
    a, e = np.radians(cam.az), np.radians(cam.el)
    D = np.array([np.cos(e) * np.cos(a), np.cos(e) * np.sin(a), np.sin(e)])     # towards the viewer
    R = np.cross([0, 0, 1.0], D)
    R /= np.linalg.norm(R)
    U = np.cross(D, R)
    d = P @ D
    s = 250 * cam.zoom * 3.0 / (3.0 - d)
    return W / 2 + cam.shift[0] + s * (P @ R), H / 2 + cam.shift[1] - s * (P @ U), d


def clock():
    """The decay clock, in half-lives: it starts at span["decay"] and stops after 4.5 half-lives."""
    return min(4.5, max(0.0, sx.now() - span.get("decay", 1e9)) / HL)


def nuclei():
    a, b = span["open"]
    cam = sx.camera_path(OPEN, (sx.now() - a) / (b - a))   # a smooth, eased path through the key cameras
    x, y, d = project(cam, CLOUD)
    k, c, fade = cam.zoom ** 0.5, clock(), cloud_in()
    gone = CLOUD_LIFE <= c
    flash = gone & (CLOUD_LIFE > c - 0.12)
    if (gone & ~flash).any():
        sx.dots(np.c_[x, y][gone & ~flash], 0.6 * k, SPENT, opacity=80 * fade)
    for i, (lo, hi) in enumerate([(-9, -0.3), (-0.3, 0.0), (0.0, 0.3), (0.3, 9)]):   # far to near
        m = ~gone & (d >= lo) & (d < hi)
        sx.dots(np.c_[x, y][m], (0.8 + 0.35 * i) * k, NUC, opacity=(38 + 20 * i) * fade)
    for j in np.flatnonzero(flash):                                                  # a flash and a ring
        u = (c - CLOUD_LIFE[j]) / 0.12
        sx.circle(x[j], y[j], (2 + 10 * u) * k, fill=None, stroke=AMBER, width=0.8, opacity=80 * (1 - u) * fade)
        sx.circle(x[j], y[j], (2.4 - 1.6 * u) * k, fill=AMBER, stroke=None, opacity=100 * (1 - u) * fade)


def counter():
    n = int((CLOUD_LIFE > clock()).sum())
    sx.text("NUCLEI REMAINING", 64, 66, 9.5, MUTED, weight="medium", tracking=160)
    sx.decimal(n, 64, 104, 30, digits=0, color=INK)
    sx.rect(64, 118, 150, 2, fill=HAIR, stroke=None)
    sx.rect(64, 118, 150 * n / N0, 2, fill=NUC, stroke=None)
    for k in (1, 2, 3):                                                              # ticks at ½, ¼, ⅛
        sx.line(64 + 150 / 2 ** k, 114, 64 + 150 / 2 ** k, 124, stroke=MUTED, width=0.6)


title = lambda: sx.text("Half-life", W / 2, 278, 76, INK, anchor="center", font=SERIF)
rule = lambda: sx.rect(W / 2 - 22, 302, 44, 1.6, fill=AMBER, stroke=None)
subtitle = lambda: sx.text("HOW CHANCE BECOMES A LAW", W / 2, 330, 11, MUTED, anchor="center", weight="medium",
                           tracking=240)

sx.background(BG)
sx.finish("film", bloom=0.45, bloom_threshold=0.8, bloom_radius=12, grain=0.04, vignette=0.32)
sx.slide("opening")
sx.add(nuclei)
sx.play(cloud_in.to(1), duration=2.4, label="cloud")
span["decay"] = here()
sx.play(sx.FadeIn(counter, shift=(0, 6)), duration=1.0, label="decays begin")
sx.wait(6.0, label="decay")
sx.play(sx.FadeIn(title, shift=(0, 10)), sx.Grow(rule), sx.FadeIn(subtitle), cloud_in.to(0.55), duration=1.6,
        label="title")
sx.wait(1.4, label="hold")
span["open"] = (0.0, here())                          # the camera path spans the whole scene

anim = sx.Anim("opening", W, H, fps=30)
for s in anim.scene.segments:                         # the labelled spans of the Script panel's strip
    print(f"{s['start']:5.2f}–{s['end']:5.2f} s  {s['label']}")
anim.mp4(workers=8, bg=BG)
