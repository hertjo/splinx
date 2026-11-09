"""Six simulations side by side: an ideal gas whose speeds settle into the Maxwell–Boltzmann distribution, a chaotic
double pendulum, three bodies under gravity, a flock of boids, cloth in the wind and three dyed liquids pouring off a
ledge and mixing. Each is run once (kept between runs by @sx.cached) and drawn at the moment shown, so the timeline
scrubs freely.

Run from the app's Script panel to watch it on the timeline, or: python examples/physics/simulations.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
th = sm.math_theme()
T = 12.0
PW, PH = 320, 270
panel = lambda i: ((i % 3) * PW, (i // 3) * PH)  # noqa: E731


@sx.cached
def simulate(T):
    gas = sx.Gas(n=220, box=(20, 50, 180, 200), radius=3.2, speed=110, seed=2).run(T)
    pend = sx.DoublePendulum(theta=(2.3, 2.5), lengths=(55, 55), pivot=(PW + 160, 95)).run(T)
    bodies = sx.NBody([[2 * PW + 160, 160], [2 * PW + 160, 95], [2 * PW + 160, 245]],
                      [[0, 0], [4.6, 0], [-4.4, 0.4]], masses=[1400, 4, 6], softening=3).run(T)
    flock = sx.Boids(90, box=(10, PH + 40, PW - 20, PH - 50), speed=90, sight=40).run(T)
    cloth = sx.Cloth(20, 15, size=(200, 150), origin=(PW + 60, PH + 60, 0), pinned="top").run(T, wind=(60, 0, 120))
    water = sx.Liquid2D(rects=[(2 * PW + 30, PH + 50, 60, 70), (2 * PW + 110, PH + 50, 60, 70),
                               (2 * PW + 190, PH + 50, 60, 70)], box=(2 * PW + 20, PH + 40, 280, 215), spacing=4.2,
                        dyes=["#1EAAF3", "#6B67EE", "#2FD3C9"], shelf=(2 * PW + 20, 2 * PW + 200, PH + 140)).run(T)
    return gas, pend, bodies, flock, cloth, water


GAS, PEND, BODIES, FLOCK, CLOTH, WATER = simulate(T)
KT = GAS.temperature(0)
clock = sx.Value(0.0)


def frames():
    for i, title in enumerate(["ideal gas", "double pendulum", "three bodies", "a flock", "cloth in the wind",
                               "three liquids"]):
        x, y = panel(i)
        sx.rect(x + 6, y + 6, PW - 12, PH - 12, radius=10, fill=th.panel, stroke=None, opacity=70)
        sx.text(title, x + 20, y + 30, 14, th.ink)


def sims():
    t = clock()
    GAS.draw(t)
    # the speeds against Maxwell–Boltzmann
    v = GAS.speeds(t)
    hist, edges = np.histogram(v, bins=14, range=(0, 300), density=True)
    bx, by, bw, bh = 214, 110, 96, 120
    for k, hgt in enumerate(hist):
        sx.rect(bx + k * bw / 14, by + bh - hgt * bh / 0.012, bw / 14 - 1, hgt * bh / 0.012, fill=th.violet, stroke=None)
    vs = np.linspace(0, 300, 60)
    sx.poly(np.c_[bx + vs / 300 * bw, by + bh - sx.Gas.maxwell(vs, KT) * bh / 0.012], stroke=th.sky, width=1.6, fill=None)
    sx.text("speeds", bx, by + bh + 14, 10, th.soft)
    PEND.draw(t, trail=3.0)
    BODIES.draw(t, trail=4.0)
    FLOCK.draw(t, size=5)
    X, Y, Z = CLOTH.grid(t)
    S = sx.Scene3D(PW - 20, PH - 50, camera=sx.Camera(-90, 8, 1.0), box=((PW + 20, 2 * PW - 20), (-150, 150), (-PH - 250, -PH)),
                   aspect=(1, 1, 0.75), ox=PW + 10, oy=PH + 40, fit="box", res=1.5)
    S.surface(X, Z, -Y, colors=np.full(X.shape + (3,), [201, 198, 255], float), material="paper")
    S.place("cloth")
    sx.line(2 * PW + 20, PH + 140, 2 * PW + 200, PH + 140, stroke=th.lilac, width=2)   # the ledge
    WATER.draw(t, scale=1.0)


sx.background(th.bg)
sx.add(frames, sims)
sx.play(clock.to(T), duration=T, ease="linear", label="simulate")
sx.Anim("simulations", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
