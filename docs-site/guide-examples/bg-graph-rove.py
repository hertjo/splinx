import numpy as np

from splinx import draw as sx
from splinx.anim import keys

# Rove, on two keyed paths: a dot keyed at four points one second apart, and one keyed at fourteen points half a
# second apart along a curved motion path of long sweeps, tight wiggles and straight runs. Every position below is
# read from the engine at 24 frames a second, as keyed and after anim.rove re-timed the keys by curve length.
INK, DIM, FAINT = "#16143C", "#62667E", "#C9CCDA"
BLUE, ORANGE, WHITE = "#3B5BDB", "#E8590C", "#FFFFFF"
FPS, SUB = 24, 8
SIMPLE = dict(dt=1.0, corners=None, pts=[(0, 40), (160, 40), (160, 0), (280, 0)])
WILD = dict(dt=0.5, corners=(9, 10), pts=[
    (0, 120), (110, 14), (240, 112), (262, 80), (284, 114), (306, 80), (328, 114), (470, 26), (570, 70),
    (605, 136), (695, 136), (722, 110), (698, 90), (724, 66)])


def journey(s, spec, rove):
    """Key a dot along spec's points at even times (optionally roved); return its key points and times, its
    position at every frame, and its path sampled finely, all from the engine."""
    dot = s.ex("shape.ellipse", x=-1, y=-1, width=2, height=2, appearance={"fill": None, "stroke": None})["id"]
    for k, (x, y) in enumerate(spec["pts"]):
        keys.key(dot, "x", k * spec["dt"], x, ease="linear")
        keys.key(dot, "y", k * spec["dt"], y, ease="linear")
    for k in spec["corners"] or ():
        keys.motion_path(dot, t=k * spec["dt"], mode="corner")
    if rove:
        s.ex("anim.rove", ids=[dot])
    path = keys.motion_path(dot)[0]
    end = (len(spec["pts"]) - 1) * spec["dt"]
    at = lambda t: s.ex("anim.boundsAt", id=dot, t=t)["center"]
    n = int(round(end * FPS))
    fine = np.array([at(j / (SUB * FPS)) for j in range(n * SUB + 1)])
    # speed along the path: the length travelled between frames, measured on the sub-frame samples
    s_along = np.r_[0, np.cumsum(np.linalg.norm(np.diff(fine, axis=0), axis=1))][::SUB]
    return dict(keys=[(k["x"], k["y"]) for k in path["keys"]], times=[k["t"] for k in path["keys"]],
                frames=fine[::SUB], fine=fine, speed=np.diff(s_along) * FPS, end=end)


s = sx.session()
scratch = s.ex("file.new", name="rove-journeys", width=800, height=400, units="Points")["index"]
J = {(name, rove): journey(s, spec, rove) for name, spec in (("simple", SIMPLE), ("wild", WILD)) for rove in (0, 1)}
s.ex("file.close", index=scratch)

W, H = 1180, 690
LIGHT = "#A9B8EE"
END = J["wild", 0]["end"]
HOLD = 1.0                    # the clip rests a second on the finished journeys, then loops
N = int(round((END + HOLD) * FPS))


def label(text, x, y, col=DIM):
    sx.text(text.upper(), x, y + 4, 9.5, col, anchor="right", weight="bold", tracking=1.1)


def lay(j, ox, oy, k):
    """Page coordinates of journey j's points, placed at (ox, oy) at scale k."""
    return lambda P: np.c_[ox + k * np.asarray(P)[:, 0], oy + k * np.asarray(P)[:, 1]]


def still(j, ox, oy, k):
    """A journey's path, a dot per frame and a ring per key."""
    m = lay(j, ox, oy, k)
    sx.poly([tuple(p) for p in m(j["fine"])], stroke=FAINT, width=2)
    sx.dots([tuple(p) for p in m(j["frames"])], r=2.2, col=BLUE)
    for p in m(j["keys"]):
        sx.circle(p[0], p[1], 4.2, fill=None, stroke=ORANGE, width=1.5)


def moving(j, ox, oy, k, f):
    """The journey at frame f: the frames passed so far laid down as dots, the dot where it is now."""
    m = lay(j, ox, oy, k)
    f = min(f, len(j["frames"]) - 1)
    sx.poly([tuple(p) for p in m(j["fine"])], stroke=FAINT, width=2)
    if f > 0:
        sx.dots([tuple(p) for p in m(j["frames"][:f])], r=2.4, col=LIGHT)
    for p in m(j["keys"]):
        sx.circle(p[0], p[1], 4.6, fill=WHITE, stroke=ORANGE, width=1.6)
    p = m(j["frames"][f:f + 1])[0]
    sx.circle(p[0], p[1], 7.5, fill=BLUE, stroke=WHITE, width=2)


def strip(j, x0, y0, w, h, f, unit, top=420):
    """Speed over time, 0 to `top` pt/s, the part travelled so far drawn strong, a cursor at frame f."""
    t = (np.arange(len(j["speed"])) + 0.5) / FPS
    X = lambda tt: x0 + np.asarray(tt) / END * w
    Y = lambda v: y0 + h - np.asarray(v) / top * h
    sx.line(x0, y0 + h, x0 + w, y0 + h, stroke=FAINT, width=1)
    for v in (0, 400):
        sx.text(f"{v}{unit}" if v else "0", x0 - 8, float(Y(v)) + 3.5, 9.5, DIM, anchor="right")
    for k, tk in enumerate(j["times"]):
        sx.line(float(X(tk)), y0 + h, float(X(tk)), y0 + h + 4, stroke=ORANGE, width=1.2)
    P = [(float(a), float(b)) for a, b in zip(X(t), Y(j["speed"]))]
    sx.poly(P, stroke=FAINT, width=2)
    c = min(f, len(P))
    if c > 1:
        sx.poly(P[:c], stroke=BLUE, width=2.4)
    if f <= len(P):
        a = P[max(c - 1, 0)]
        sx.line(a[0], y0, a[0], y0 + h, stroke=FAINT, width=1, dash=[3, 3])
        sx.circle(a[0], a[1], 4.5, fill=BLUE, stroke=WHITE, width=1.6)
    for s_ in range(int(END) + 1):
        sx.text(f"{s_} s", float(X(s_)), y0 + h + 17, 9.5, DIM, anchor="center")


def picture(f):
    # a, b: the frames as dots, the simple journey on the left, the complex one on the right
    sx.text("4 keys", 120, 26, 11, INK, weight="bold")
    sx.text("14 keys", 450, 26, 11, INK, weight="bold")
    for r, (tag, word) in enumerate((("a", "keyed"), ("b", "roved"))):
        y = 48 + 170 * r
        sx.text(tag, 14, y + 78, 16, INK, weight="bold")
        label(word, 100, y + 74)
        still(J["simple", r], 120, y + 52, 1.0)
        still(J["wild", r], 450, y, 0.95)
    # c: the complex journey played, keyed and roved side by side, with its speed under it
    sx.line(14, 392, W - 14, 392, stroke="#E6E8EF", width=1)
    yc = 420
    sx.text("c", 14, yc + 64, 16, INK, weight="bold")
    for r, word in enumerate(("keyed", "roved")):
        x = 120 + 540 * r
        sx.text(word, x, yc + 8, 11, INK, weight="bold")
        moving(J["wild", r], x, yc + 22, 0.69, f)
        strip(J["wild", r], x, yc + 152, 504, 70, f, " pt/s" if r == 0 else "")
    label("path", 100, yc + 74)
    label("speed", 100, yc + 190)


sx.Anim("bg-graph-rove", W, H, scene=lambda t: picture(int(round(t * N))), duration=N / FPS, fps=FPS).mp4()
