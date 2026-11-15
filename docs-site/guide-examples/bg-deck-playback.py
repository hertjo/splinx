import numpy as np
from splinx import draw as sx

# The Deck view's playback clock, reproduced from its code: at 20 frames per second from stop 10 to stop 40, with
# a screen refresh every 1/60 s and each step of the clock at most 250 ms. Blue: every frame is ready in time.
# Orange: frames 21 to 26 arrive late; the clock waits at each missing frame instead of skipping it, so the motion
# is shown complete, only later.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
FPS, FROM, TO = 20.0, 10, 40

def play(ready_at):
    clock, shown, now, out = 0.0, FROM, 0.0, [(0.0, FROM)]
    tick = 0.0
    while shown < TO and now < 4000:
        now += 1000 / 60
        dt = min(max(now - tick, 0.0), 250.0)
        tick = now
        clock += dt
        target = min(FROM + int(np.floor(clock / 1000 * FPS)), TO)
        while shown < target and ready_at(shown + 1) <= now:
            shown += 1
        if shown < target:
            clock = min(clock, (shown + 1 - FROM) * 1000 / FPS)
        out.append((now, shown))
    return out

fast = play(lambda f: 0.0)
slow = play(lambda f: 1200.0 + (f - 20) * 160 if 21 <= f <= 26 else 0.0)

X0, X1, Y0, Y1, TM = 80.0, 600.0, 20.0, 200.0, 3000.0
P = lambda t, f: (X0 + t / TM * (X1 - X0), Y1 - (f - FROM) / (TO - FROM) * (Y1 - Y0))

def steps(pts):
    out = []
    for (t0, f0), (t1, _) in zip(pts[:-1], pts[1:]):
        out += [P(t0, f0), P(t1, f0)]
    t, f = pts[-1]
    return out + [P(t, f), P(t + 60, f)]

with sx.doc("bg-deck-playback", 640, 270):
    sx.line(X0, Y1, X1, Y1, stroke=DIM, width=1.0)
    sx.line(X0, Y1, X0, Y0, stroke=DIM, width=1.0)
    sx.poly(steps(slow), fill=None, stroke=ORANGE, width=1.6)
    sx.poly(steps(fast), fill=None, stroke=BLUE, width=1.6)
    for f in (10, 20, 30, 40):
        sx.text(str(f), X0 - 8, P(0, f)[1] + 4.5, 13, DIM, anchor="right")
    for t in (0, 500, 1000, 1500, 2000, 2500, 3000):
        sx.line(P(t, FROM)[0], Y1, P(t, FROM)[0], Y1 + 4, stroke=DIM, width=0.8)
        sx.text(f"{t / 1000:g} s", P(t, FROM)[0], Y1 + 20, 13, DIM, anchor="center")
    sx.text("frame shown", X0 + 10, Y0 + 5, 13, INK)
    sx.text("every frame ready: 1.5 s", P(1500, 40)[0] + 8, P(1500, 40)[1] + 18, 13, BLUE)
    sx.text("frames 21 to 26 late: the clock waits", P(700, 16.6)[0], P(700, 16.6)[1], 13, ORANGE)
    sx.text("time after the press", (X0 + X1) / 2, Y1 + 44, 13, INK, anchor="center")
