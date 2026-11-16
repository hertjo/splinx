import wave

import numpy as np
from splinx import draw as sx

# Half-life, a narrated explainer of about seventy seconds: seven scenes on one timeline, a 3D opening, the
# derivation morphed step by step, a log-scale morph, burnt-in captions, a music bed and a Geiger counter.
W, H = 960, 540
BG, INK, MUTED, HAIR = "#0B0D14", "#ECE7DF", "#9298A8", "#2A2F3D"
NUC, AMBER = "#A9C7FF", "#FFB454"            # what survives, and the one accent: decay, λ
SPENT = "#3A4050"
SERIF = "Source Serif 4"
HUE = {r"\lambda": AMBER, r"T_{1/2}": NUC}   # the same symbol in the same colour in every equation

rng = np.random.default_rng(39)
LIFE = rng.exponential(1 / np.log(2), 1000)  # 1000 lifetimes, in half-lives (a chance of ln 2 per half-life)
N0 = 1500
CLOUD = rng.normal(0, 0.42, (N0, 3))         # the opening's nuclei, in 3D
CLOUD_LIFE = rng.exponential(1 / np.log(2), N0)
HL = 3.2                                     # seconds of the opening per half-life
near = np.flatnonzero((np.linalg.norm(CLOUD, axis=1) < 0.25) & (CLOUD_LIFE > 6))
HERO = near[np.argmin(np.linalg.norm(CLOUD[near], axis=1))]   # the nucleus the camera follows in
span = {}                                    # when each scene starts, read by the drawings as they render


def here():
    """The timeline's length so far: where the next beat starts."""
    return sx.sequence().duration


def ramp(name, length):
    """0 → 1 over `length` seconds from the moment `span[name]`, for motion on a clock of its own."""
    return float(np.clip((sx.now() - span.get(name, 1e9)) / length, 0, 1))


# ---------------------------------------------------------------- the opening: a cloud of nuclei in 3D
OPEN = [(0.0, sx.Camera(-30, 10, 1.9)), (0.55, sx.Camera(15, 22, 1.3)), (1.0, sx.Camera(55, 28, 1.05))]
cloud_in, pick, push = sx.Value(0.0), sx.Value(0.0), sx.Value(0.0)


def project(cam, P):
    """Screen points, depth and perspective scale of 3D points seen by `cam` (azimuth, elevation, zoom, shift)."""
    a, e = np.radians(cam.az), np.radians(cam.el)
    D = np.array([np.cos(e) * np.cos(a), np.cos(e) * np.sin(a), np.sin(e)])     # towards the viewer
    R = np.cross([0, 0, 1.0], D)
    R /= np.linalg.norm(R)
    U = np.cross(D, R)
    d = P @ D
    f = 3.0 / (3.0 - d)
    s = 250 * cam.zoom * f
    return W / 2 + cam.shift[0] + s * (P @ R), H / 2 + cam.shift[1] - s * (P @ U), d


def camera():
    """The opening's camera on its keyed path, then pushed in until the followed nucleus sits at (150, 270)."""
    a, b = span["open"]
    c = sx.camera_path(OPEN, (sx.now() - a) / (b - a))
    p = push()
    cam = sx.Camera(c.az, c.el, c.zoom * (1 + 6 * p))
    hx, hy, _ = project(cam, CLOUD[HERO:HERO + 1])
    return sx.Camera(cam.az, cam.el, cam.zoom, (p * (150 - hx[0]), p * (270 - hy[0])))


def nuclei(cam, clock, fade=1.0):
    """Alive nuclei by depth (far ones smaller and fainter), a flash and a ring as one decays, then a dim ember."""
    x, y, d = project(cam, CLOUD)
    k = cam.zoom ** 0.5
    gone = CLOUD_LIFE <= clock
    flash = gone & (CLOUD_LIFE > clock - 0.12)
    if (gone & ~flash).any():
        sx.dots(np.c_[x, y][gone & ~flash], 0.6 * k, SPENT, opacity=80 * fade)
    for b, (lo, hi) in enumerate([(-9, -0.3), (-0.3, 0.0), (0.0, 0.3), (0.3, 9)]):
        m = ~gone & (d >= lo) & (d < hi)
        m[HERO] = False
        if m.any():
            sx.dots(np.c_[x, y][m], (0.8 + 0.35 * b) * k, NUC, opacity=(38 + 20 * b) * fade)
    for i in np.flatnonzero(flash):
        u = (clock - CLOUD_LIFE[i]) / 0.12
        sx.circle(x[i], y[i], (2 + 10 * u) * k, fill=None, stroke=AMBER, width=0.8, opacity=80 * (1 - u) * fade)
        sx.circle(x[i], y[i], (2.4 - 1.6 * u) * k, fill=AMBER, stroke=None, opacity=100 * (1 - u) * fade)


def opening_clock():
    return min(4.5, max(0.0, sx.now() - span.get("decay", 1e9)) / HL)


def opening():
    cam = camera()
    nuclei(cam, opening_clock(), cloud_in() * (1 - push()))
    x, y, _ = project(cam, CLOUD[HERO:HERO + 1])
    r = 1.5 + 3.5 * push()
    sx.circle(x[0], y[0], 1.8 * r, fill=NUC, stroke=None, opacity=18)
    sx.circle(x[0], y[0], r, fill=NUC, stroke=None, opacity=100 * max(cloud_in(), push()))
    if pick() > 0:
        sx.circle(x[0], y[0], 9 + 5 * (1 - pick()), fill=None, stroke=NUC, width=1, opacity=90 * pick() * (1 - push()))


def counter():
    n = int((CLOUD_LIFE > opening_clock()).sum())
    sx.text("NUCLEI REMAINING", 64, 66, 9.5, MUTED, weight="medium", tracking=160)
    sx.decimal(n, 64, 104, 30, digits=0, color=INK)
    sx.rect(64, 118, 150, 2, fill=HAIR, stroke=None)
    sx.rect(64, 118, 150 * n / N0, 2, fill=NUC, stroke=None)
    for k in (1, 2, 3):
        sx.line(64 + 150 / 2 ** k, 114, 64 + 150 / 2 ** k, 124, stroke=MUTED, width=0.6)


title = lambda: sx.text("Half-life", W / 2, 278, 76, INK, anchor="center", font=SERIF)
rule = lambda: sx.rect(W / 2 - 22, 302, 44, 1.6, fill=AMBER, stroke=None)
subtitle = lambda: sx.text("HOW CHANCE BECOMES A LAW", W / 2, 330, 11, MUTED, anchor="center", weight="medium",
                           tracking=240)

# ---------------------------------------------------------------- one nucleus, then a thousand
FULL, LEFT = np.array([150, 120, 680, 300.0]), np.array([70, 150, 380, 230.0])
shrink, logv = sx.Value(0.0), sx.Value(0.0)
TICK, DEMO = 0.1, [498, 499, 500, 501, 502]       # a tick; the five lifelines shown first (500: the one followed)
h1, h2, others, zoom, order = sx.Value(0.0), sx.Value(0.0), sx.Value(0.0), sx.Value(0.0), sx.Value(0.0)
stack_op = sx.Value(1.0)
RANK = np.argsort(np.argsort(LIFE))                # sorted: the shortest on top, the longest at the bottom
STAGGER = rng.random(1000)


def plot():
    b = FULL + (LEFT - FULL) * shrink()
    return sx.Plot(*b, (0, 5), (0, 1000))


def Y(P, v):
    """The height of count `v`, on a scale morphing from linear (logv = 0) to logarithmic (logv = 1)."""
    lin = np.asarray(v, float) / 1000
    log = np.clip((np.log2(np.maximum(lin, 1e-9)) + 5) / 5, 0, 1)
    return P.y0 + P.h * (1 - ((1 - logv()) * lin + logv() * log))


def row_y(P, slot, z):
    return P.y0 + P.h / 2 + (slot - 500) * 35 * (0.3 / 35) ** z * P.h / 300


def lifelines():
    """The five lifelines, big: a dot per tick survived, the nucleus at its head, an amber flash when it decays."""
    P = plot()
    for j in DEMO:
        L, hp = LIFE[j], (h1() if j == 500 else h2())
        fade = float(np.clip(1 - 3 * zoom(), 0, 1)) * (1.0 if j == 500 else others())
        y = row_y(P, j, zoom())
        ticks = np.arange(0, min(hp, L), TICK)
        if len(ticks):
            sx.dots(np.c_[P.X(ticks), np.full(len(ticks), y)], 1.4, NUC, opacity=55 * fade)
        x = P.X(min(hp, L))
        if hp < L:
            sx.circle(x, y, 9, fill=NUC, stroke=None, opacity=18 * fade)
            sx.circle(x, y, 5, fill=NUC, stroke=None, opacity=100 * fade)
        else:
            u = min(1.0, (hp - L) / 0.3)
            sx.circle(x, y, 4, fill=SPENT, stroke=None, opacity=100 * fade)
            sx.circle(x, y, 5 + 16 * u, fill=None, stroke=AMBER, width=1.2, opacity=90 * (1 - u) * fade)
            sx.circle(x, y, 5 * (1 - u), fill=AMBER, stroke=None, opacity=100 * fade)


def stack():
    """A thousand lifelines, one per row, pulled out from the five, then sorted by length."""
    P = plot()
    z = zoom()
    u = np.clip((order() - 0.4 * STAGGER) / 0.6, 0, 1)
    slot = np.arange(1000) + (RANK - np.arange(1000)) * u * u * (3 - 2 * u)
    y = row_y(P, slot, z)
    sp = 35 * (0.3 / 35) ** z * P.h / 300
    seen = (y > -5) & (y < H + 5)
    seen[DEMO] &= z > 0
    show = float(np.clip(3 * z, 0, 1)) * stack_op()
    if not seen.any() or show <= 0:
        return
    x1 = P.X(np.minimum(LIFE[seen], 5.0))
    sx.multi([np.array([[P.x0, a], [b, a]]) for a, b in zip(y[seen], x1)], stroke=NUC,
             width=float(np.clip(0.8 * sp, 0.35, 2.0)), opacity=42 * show)
    ends = LIFE[seen] < 5.0
    sx.dots(np.c_[x1, y[seen]][ends], float(np.clip(0.35 * sp, 0.7, 2.5)), AMBER, opacity=90 * show)


chance = lambda: sx.tex(r"$P(\text{decay in } \Delta t) = \lambda\, \Delta t$", W / 2, 140, 22, INK,
                        anchor="center", colors=HUE)
arrow_t = lambda: (sx.line(150, 372, 830, 372, stroke=HAIR, width=0.8),
                   sx.text("time", 830, 392, 11, MUTED, anchor="right"))


def axes():
    P = plot()
    base = P.y0 + P.h
    sx.line(P.x0, base, P.x0 + P.w + 8, base, stroke=MUTED, width=0.8)
    sx.line(P.x0, base, P.x0, P.y0 - 8, stroke=MUTED, width=0.8)
    for k in range(6):
        sx.line(P.X(k), base, P.X(k), base + 4, stroke=MUTED, width=0.8)
        sx.tex(f"${k}$", P.X(k), base + 19, 12, MUTED, anchor="center")
    for v in (0, 500, 1000):
        sx.tex(f"${v}$", P.x0 - 9, Y(P, v), 12, MUTED, anchor="right", valign="middle", opacity=100 * (1 - logv()))
    for k in range(6):
        lab = "$N_0$" if k == 0 else f"$N_0/{2 ** k}$"
        sx.tex(lab, P.x0 - 9, Y(P, 1000 / 2 ** k), 12, MUTED, anchor="right", valign="middle", opacity=100 * logv())
    sx.text("nuclei left", P.x0, P.y0 - 18, 12, MUTED)


name_time = lambda: sx.text("time", plot().x0 + plot().w, plot().y0 + plot().h + 40, 12, MUTED, anchor="right")
name_hl = lambda: sx.text("time, in half-lives", plot().x0 + plot().w, plot().y0 + plot().h + 40, 12, MUTED,
                          anchor="right")
reveal = sx.Value(0.0)
TT = np.linspace(0, 5, 400)


def law():
    P = plot()
    n = max(2, int(len(TT) * reveal()))
    sx.polyline(np.c_[P.X(TT[:n]), Y(P, 1000 * 2.0 ** -TT[:n])], stroke=INK, width=2.2)


# ---------------------------------------------------------------- the law, morphed step by step
EX, EY = 700, 226
eq = lambda s, y=EY, size=30: (lambda: sx.tex(s, EX, y, size, INK, anchor="center", colors=HUE))
rate = eq(r"$\dfrac{dN}{dt} = -\lambda N$")
expo = eq(r"$N(t) = N_0\, e^{-\lambda t}$")
half = [eq(r"$N_0\, e^{-\lambda T_{1/2}} = \tfrac{1}{2} N_0$", 316, 24),
        eq(r"$\lambda\, T_{1/2} = \ln 2$", 316, 24),
        eq(r"$T_{1/2} = \dfrac{\ln 2}{\lambda}$", 320, 24)]
lx, ly, ls = sx.Value(EX), sx.Value(EY), sx.Value(30.0)
halving = lambda: sx.tex(r"$N(t) = N_0\, 2^{-t/T_{1/2}}$", lx(), ly(), ls(), INK, anchor="center", colors=HUE)

# ---------------------------------------------------------------- halvings, and the log scale
marks = [sx.Value(0.0) for _ in range(4)]


def halvings():
    P = plot()
    for k in range(4):
        m = marks[k]()
        if m <= 0:
            continue
        v = 1000 / 2 ** k
        x, y, base = P.X(k), Y(P, v), P.y0 + P.h
        sx.rect(x + 1.5, base - (base - y) * m, 0.2 * P.w / 5, (base - y) * m, fill=NUC, stroke=None, opacity=20)
        if k == 0:
            continue
        sx.line(P.x0, y, x, y, stroke=AMBER, width=0.9, dash=[3, 3], opacity=90 * m)
        sx.line(x, base, x, y, stroke=AMBER, width=0.9, dash=[3, 3], opacity=90 * m)
        sx.circle(x, y, 3.6, fill=AMBER, stroke=None, opacity=100 * m)
        sx.tex(f"$N_0/{2 ** k}$", x + 8, y - 8, 13, INK, opacity=100 * m * (1 - logv()))


COUNT_T = np.arange(0, 5, 0.25)
COUNTS = (LIFE[:, None] > COUNT_T).sum(axis=0)
counts = lambda: sx.dots(np.c_[plot().X(COUNT_T), Y(plot(), COUNTS)], 2.6, NUC)
log_law = lambda: sx.tex(r"$\ln N = \ln N_0 - \lambda t$", 820, 170, 24, INK, anchor="right", colors=HUE)
slope = lambda: sx.tex(r"slope $-\lambda$", plot().X(2.5) + 8, Y(plot(), 1000 / 2 ** 2.5) - 14, 16, INK,
                       colors=HUE)

# ---------------------------------------------------------------- carbon-14
C = sx.Plot(84, 200, 410, 210, (0, 30000), (0, 100))
c14 = lambda: (sx.text("Carbon-14", 84, 98, 36, INK, font=SERIF),
               sx.tex(r"$T_{1/2} = 5730$ years", 84, 134, 20, INK, colors=HUE))


def c14_axes():
    base = C.y0 + C.h
    sx.line(C.x0, base, C.x0 + C.w + 8, base, stroke=MUTED, width=0.8)
    sx.line(C.x0, base, C.x0, C.y0 - 8, stroke=MUTED, width=0.8)
    for v in range(0, 30001, 10000):
        sx.tex(f"${v // 1000}$" + (r"\,000" if v else ""), C.X(v), base + 19, 12, MUTED, anchor="center")
    for p in (0, 50, 100):
        sx.tex(rf"${p}\%$", C.x0 - 9, C.Y(p), 12, MUTED, anchor="right", valign="middle")
    sx.text("years", C.x0 + C.w, base + 40, 12, MUTED, anchor="right")
    sx.text("carbon-14 left", C.x0, C.y0 - 18, 12, MUTED)


YEARS = np.linspace(0, 30000, 300)
drawn = sx.Value(0.0)


def c14_curve():
    yr = YEARS[:max(2, int(len(YEARS) * drawn()))]
    sx.polyline(C.P(yr, 100 * 2 ** (-yr / 5730)), stroke=INK, width=2.2)


AGE = 5730 * np.log2(1 / 0.30)
across, down = sx.Value(0.0), sx.Value(0.0)


def reading():
    """30 % left: across to the curve, then down to the age."""
    y, x = C.Y(30), C.X(AGE)
    sx.line(C.x0, y, C.x0 + (x - C.x0) * across(), y, stroke=AMBER, width=1, dash=[3, 3])
    if down() > 0:
        sx.line(x, y, x, y + (C.y0 + C.h - y) * down(), stroke=AMBER, width=1, dash=[3, 3])
        sx.circle(x, y, 3.6, fill=AMBER, stroke=None)
        sx.tex(r"$\approx 9950$", x, C.y0 + C.h + 19, 12, AMBER, anchor="center", opacity=100 * down(), bg=BG)


CX = 735
dating = [lambda: sx.tex(r"$\dfrac{N}{N_0} = 2^{-t/T_{1/2}}$", CX, 230, 26, INK, anchor="center", colors=HUE),
          lambda: sx.tex(r"$t = T_{1/2}\, \log_2 \dfrac{N_0}{N}$", CX, 230, 26, INK, anchor="center", colors=HUE),
          lambda: sx.tex(r"$t = 5730 \times \log_2 \dfrac{1}{0.30}$", CX, 230, 26, INK, anchor="center")]
age = lambda: sx.tex(r"$t \approx 9950$ years", CX, 310, 30, INK, anchor="center")

# ---------------------------------------------------------------- the close
close_cam = lambda: sx.orbit((sx.now() - span["close"]) / 60, az0=-20, el=24, zoom=1.15)
again = lambda: nuclei(close_cam(), (sx.now() - span["close"]) / 8, 0.38)
card = lambda: (sx.text("Half-life", W / 2, 196, 54, INK, anchor="center", font=SERIF),
                sx.rect(W / 2 - 22, 216, 44, 1.6, fill=AMBER, stroke=None))
card_eqs = lambda: (sx.tex(r"$N(t) = N_0\, 2^{-t/T_{1/2}}$", W / 2 - 40, 292, 26, INK, anchor="right", colors=HUE),
                    sx.line(W / 2, 262, W / 2, 312, stroke=HAIR, width=1),
                    sx.tex(r"$T_{1/2} = \dfrac{\ln 2}{\lambda}$", W / 2 + 40, 292, 26, INK, colors=HUE))


# ---------------------------------------------------------------- sound: a Geiger counter and a music bed
def write_wav(path, x, sr=48000):
    x = np.clip(np.asarray(x, float), -1, 1)
    x = np.repeat(x[:, None], 2, 1) if x.ndim == 1 else x
    with wave.open(path, "wb") as f:
        f.setnchannels(2), f.setsampwidth(2), f.setframerate(sr)
        f.writeframes((x * 32767).astype("<i2").tobytes())
    return path


def geiger(path, sr=48000):
    """A click for each decay a counter would hear (6 % of them), at the moments the cloud's nuclei decay."""
    r = np.random.default_rng(1)
    heard = np.sort(CLOUD_LIFE[(r.random(N0) < 0.06) & (CLOUD_LIFE < 4.5)]) * HL
    x = np.zeros(int((heard[-1] + 0.5) * sr))
    click = np.exp(-np.arange(240) / 28) * r.uniform(-1, 1, 240)
    for s in heard:
        i = int(s * sr)
        x[i:i + 240] += click * r.uniform(0.4, 1.0)
    return write_wav(path, 0.6 * x)


def music(path, seconds, sr=48000):
    """A slow pad: two chords (D, B minor) crossfading every 8 s, each note detuned left and right."""
    t = np.arange(int(seconds * sr)) / sr
    out = np.zeros((len(t), 2))
    for i, chord in enumerate([(73.42, 110.0, 146.83, 220.0, 277.18), (61.74, 92.5, 123.47, 185.0, 246.94)]):
        w = 0.5 - 0.5 * np.cos(2 * np.pi * (t / 16 - i / 2))
        for n, f in enumerate(chord):
            swell = (1 + 0.3 * np.sin(2 * np.pi * t / 7 + n)) / (1 + 0.4 * n)
            for ch, detune in enumerate((0.998, 1.002)):
                out[:, ch] += w * swell * np.sin(2 * np.pi * f * detune * t)
    out *= (np.minimum(1, t / 4) * np.minimum(1, (seconds - t) / 4))[:, None]
    return write_wav(path, 0.5 * out / np.abs(out).max())


# ================================================================ the timeline
sx.background(BG)
sx.finish("film", bloom=0.45, bloom_threshold=0.8, bloom_radius=12, grain=0.04, vignette=0.32)
sx.narrator(voice="af_heart", rate=150)    # the neural voice (splinx[voice]), at a calm pace
vo = sx.voiceover

sx.slide("opening")
span["open"] = (0.0, 30.0)                 # set to the scene's real length below, once it is laid out
sx.add(opening)
with vo(text="Every one of these points is an unstable nucleus.") as d:
    sx.play(cloud_in.to(1), duration=d, label="cloud")
span["decay"] = here()
sx.sound(geiger("geiger.wav"), volume=0.35)
with vo(text="Any one of them might decay in the next instant, or hold on for thousands of years."):
    sx.play(sx.FadeIn(counter, shift=(0, 6)), duration=1.0, label="decays begin")
with vo(text="There's no way to know which. And yet, taken together, they keep perfect time."):
    sx.wait(0.1)
sx.play(sx.FadeIn(title, shift=(0, 10)), sx.Grow(rule), sx.FadeIn(subtitle), cloud_in.to(0.55),
        duration=1.6, label="title")
sx.wait(1.0, label="title hold")
span["open"] = (0.0, here() + 1.2)
sx.play(sx.FadeOut(title), sx.FadeOut(rule), sx.FadeOut(subtitle), sx.FadeOut(counter), duration=0.8, label="clear")

sx.slide("one nucleus")
with vo(text="Let's follow just one.") as d:
    sx.play(pick.to(1), duration=0.6, label="pick one")
    sx.play(push.to(1), duration=max(d - 0.6, 1.8), label="push in")
sx.remove(opening)
sx.add(stack, lifelines)
with vo(text="In any short moment, it has the same small chance of decaying, however long it has already lasted.") as d:
    sx.play(sx.FadeIn(chance), sx.FadeIn(arrow_t), duration=1.0, label="the chance")
    sx.play(h1.to(LIFE[500] + 0.4), duration=max(2.5, d - 1.0), ease="linear", label="one lifetime")
with vo(text="Run it again, and it goes at a completely different time.") as d:
    sx.play(others.to(1), duration=0.5, label="four more")
    sx.play(h2.to(5), duration=max(d - 0.5, 2.6), ease="linear", label="their lifetimes")
with vo(text="Now take a thousand of them, and stack their lifetimes, longest to shortest.") as d:
    sx.play(zoom.to(1), sx.FadeOut(chance), sx.FadeOut(arrow_t), duration=2.4, label="pull out")
    sx.play(order.to(1), duration=max(2.4, d - 2.4), label="sort")
with vo(text="The edge of that stack is how many are still left. And it's a smooth, predictable curve."):
    sx.play(sx.FadeIn(axes), sx.FadeIn(name_time), duration=0.8, label="axes")
    sx.add(law)
    sx.play(reveal.to(1), duration=2.2, label="the curve")

sx.slide("the law")
with vo(text="Because each nucleus has a fixed chance, the rate of decay is proportional to how many are left."):
    sx.play(shrink.to(1), stack_op.to(0.3), sx.Write(rate), duration=1.8, label="rate")
with vo(text="Solve that, and you get an exponential."):
    sx.play(sx.TransformMatchingTex(rate, expo), duration=1.4, label="exponential")
with vo(text="Half of them remain when lambda times t equals the natural log of two. We call that time the half-life."):
    sx.play(sx.Write(half[0]), duration=1.2, label="half remain")
    sx.play(sx.TransformMatchingTex(half[0], half[1]), duration=1.2, label="take logs")
    sx.play(sx.TransformMatchingTex(half[1], half[2]), duration=1.2, label="half-life")
with vo(text="Which means we can write the same law in halvings."):
    sx.play(sx.TransformMatchingTex(expo, halving), duration=1.5, label="halvings")

sx.slide("halving")
sx.play(shrink.to(0), stack_op.to(0), sx.FadeOut(half[2]), lx.to(745), ly.to(176), ls.to(24),
        sx.FadeOut(name_time), sx.FadeIn(name_hl), duration=1.4, label="the curve again")
sx.remove(stack)
sx.add(halvings)
halves = ["After one half-life, half are left.", "After two, a quarter.", "After three, an eighth."]
for k, line in enumerate(halves, 1):
    P = sx.Plot(*FULL, (0, 5), (0, 1000))
    with vo(text=line) as d:
        first = [marks[0].to(1)] if k == 1 else []    # the camera glides to each halving
        sx.play(*first, sx.CameraMove(center=(P.X(k), P.Y(1000 / 2 ** k)), zoom=1.7), marks[k].to(1),
                duration=max(d, 1.4), label=f"{k} half-lives")
sx.play(sx.CameraMove(center="canvas", zoom=1), duration=1.2, label="back")

sx.slide("log scale")
with vo(text="Put it on a log scale, and the curve straightens into a line, with a slope of minus lambda."):
    sx.play(sx.FadeIn(counts), sx.FadeOut(halving), duration=0.8, label="the counts")
    sx.play(logv.to(1), duration=2.6, label="log scale")
    sx.play(sx.Write(log_law), sx.FadeIn(slope), duration=1.2, label="slope")
sx.wait(0.6, label="look")

sx.slide("carbon-14")
sx.play(*[sx.FadeOut(f) for f in (lifelines, halvings, axes, name_hl, law, counts, log_law, slope)],
        duration=0.7, label="clear")
with vo(text="Carbon-14, for example, has a half-life of 5,730 years."):
    sx.play(sx.FadeIn(c14, shift=(0, 6)), sx.FadeIn(c14_axes), duration=1.0, label="carbon-14")
    sx.add(c14_curve, reading)
    sx.play(drawn.to(1), duration=1.6, label="its curve")
with vo(text="So if a bone still holds 30 percent of its carbon-14,"):
    sx.play(sx.Write(dating[0]), across.to(1), duration=1.6, label="30 percent")
    sx.play(sx.TransformMatchingTex(dating[0], dating[1]), duration=1.2, label="solve for t")
with vo(text="it died about ten thousand years ago."):
    sx.play(sx.TransformMatchingTex(dating[1], dating[2]), down.to(1), duration=1.4, label="the numbers")
    sx.play(sx.FadeIn(age, shift=(0, 6)), duration=0.8, label="the age")
sx.wait(0.5, label="read")

sx.slide("close")
sx.play(*[sx.FadeOut(f) for f in (c14, c14_axes, c14_curve, reading, dating[2], age)], duration=0.7, label="clear")
span["close"] = here()
with vo(text="Random for a single nucleus. A law for many."):
    sx.play(sx.FadeIn(again), sx.FadeIn(card, shift=(0, 8)), duration=1.4, label="card")
    sx.play(sx.FadeIn(card_eqs), duration=1.0, label="the two equations")
sx.wait(1.6, label="hold")
sx.play(sx.FadeOut(again), sx.FadeOut(card), sx.FadeOut(card_eqs), duration=1.2, label="to black")

anim = sx.Anim("half-life", W, H, fps=30, motion_blur=0.5, blur_samples=8,   # a film camera's shutter
               captions={"size": 15, "color": INK, "plate": BG, "margin": 22},
               audio={"path": music("music.wav", here() + 1), "volume": 0.2})
print(f"{anim.duration:.1f} s, {len(anim.slides)} scenes, {len(anim.captions)} caption cues")
anim.srt()
anim.mp4(workers=8, bg=BG)                              # 1920 × 1080: twice the size in pt
