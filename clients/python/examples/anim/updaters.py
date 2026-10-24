"""Live dependencies: a pendulum integrated step by step (sx.updated), a hanging chain of springs pulled by a dot
the timeline moves (each bead reads the one above it as it was at that step), and a wave running with the scene
clock (sx.now). Every moment comes out the same at any frame rate and in any order, so the timeline scrubs.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/updaters.py
(writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx

W, H = 480, 270
BG, INK, SOFT, SKY, VIOLET, LILAC = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#C9C6FF"

# a damped pendulum: state (angle, angular speed), g / L = π² (a two-second swing)
swing = sx.updated((1.2, 0.0), lambda s, dt: s + dt * np.array([s[1], -np.pi ** 2 * np.sin(s[0]) - 0.15 * s[1]]),
                   dt=0.002)
PIVOT, L = np.array([110.0, 70.0]), 110.0


def pendulum():
    a = swing()[0]
    bob = PIVOT + L * np.array([np.sin(a), np.cos(a)])
    sx.arc(PIVOT[0], PIVOT[1], 34, -90 - 70, -90 + 70, stroke="#2A2766", width=0.8, fill=None)
    sx.line(*PIVOT, *bob, color=SOFT, width=1.2)
    sx.circle(*PIVOT, 2.5, fill=SOFT, stroke=None)
    sx.circle(*bob, 9, fill=SKY, stroke=None)
    w = sx.decimal(np.degrees(a), PIVOT[0] - 40, 236, 14, digits=1, color=LILAC, prefix=r"$\theta = $", sign=True)
    sx.circle(PIVOT[0] - 40 + w + 2.6, 227, 1.6, fill=None, stroke=LILAC, width=0.9)  # the degree sign


# a dot the timeline moves, and a hanging chain of three beads on springs, each pulled by the one above it
target = sx.ValueTracker((330.0, 90.0))
REST, K, DAMP, G = 22.0, 220.0, 6.0, 260.0


def bead(lead, y0):
    def step(s, dt):
        p, v = s[:2], s[2:]
        d = np.asarray(lead(), float) - p
        n = max(float(np.hypot(*d)), 1e-9)
        acc = K * (n - REST) * d / n - DAMP * v + np.array([0.0, G])
        v = v + dt * acc
        return np.r_[p + dt * v, v]
    return sx.updated((330.0, y0, 0.0, 0.0), step, dt=0.002)


s1 = bead(target, 90 + REST)
s2 = bead(lambda: s1()[:2], 90 + 2 * REST)
s3 = bead(lambda: s2()[:2], 90 + 3 * REST)


def chain():
    pts = [np.asarray(target()), s1()[:2], s2()[:2], s3()[:2]]
    sx.poly(np.array(pts), stroke=SOFT, width=0.9, opacity=60)
    for p, r, col in zip(pts[1:][::-1], (5, 6, 7), (LILAC, VIOLET, VIOLET)):
        sx.circle(*p, r, fill=col, stroke=None)
    sx.circle(*pts[0], 4, fill=SKY, stroke=None)


def wave():
    xs = np.linspace(250, 450, 160)
    t = sx.now()
    sx.poly(np.c_[xs, 228 + 9 * np.sin(xs / 14 - 3 * t) * np.exp(-((xs - 350) / 90) ** 2)], stroke=SOFT, width=1.1)


sx.background(BG)
sx.add(lambda: sx.text("updaters", 20, 30, 15, INK, weight="semibold"))
sx.add(sx.always_redraw(pendulum), sx.always_redraw(chain), sx.always_redraw(wave))
sx.wait(0.8)
for p in [(430, 70), (410, 120), (270, 100), (300, 60), (370, 85)]:
    sx.play(target.to(p), duration=0.9)
    sx.wait(0.7)
sx.play(target.set((280, 80)), duration=0)
sx.wait(1.6)
sx.Anim("updaters", W, H, fps=30).mp4(bg=BG)   # from the app's Script panel: also its timeline
