# Examples for splinx.physics.sim. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Particles
from splinx import draw as sx

fountain = sx.Particles(emit=(150, 170), rate=160, velocity=((0, -230), 25), gravity=(0, 260), life=1.8,
                        floor=172, bounce=0.35, seed=1).run(2.5)
with sx.doc("physics-sim-particles", 300, 190):
    sx.rect(0, 0, 300, 190, fill="#08072A", stroke=None)
    sx.line(20, 172, 280, 172, stroke="#6B67EE", width=1)
    fountain.draw(2.5, r=1.8, trail=0.08)              # the state at t = 2.5 s

# %% Cloth
import numpy as np
from splinx import draw as sx

# a 20 × 15 sheet pinned along its top edge, blown towards the viewer
cloth = sx.Cloth(20, 15, size=(200, 150), origin=(0, 0, 0), pinned="top").run(2.0, wind=(40, 0, 260))
X, Y, Z = cloth.grid(2.0)                              # (X, Y, Z) grids, y down
with sx.doc("physics-sim-cloth", 320, 240):
    S = sx.Scene3D(320, 240, camera=sx.Camera(-35, 18, 1.0), box=((-20, 220), (-60, 220), (-170, 10)),
                   aspect=(1, 1, 0.8), fit="box")
    S.surface(X, Z, -Y, colors=np.full(X.shape + (3,), [201, 198, 255], float), material="paper")
    S.place("cloth")
    S.mesh(X, Z, -Y, every=(2, 2), col="#6B67EE", w=0.4)   # its threads, hidden where the sheet covers them

# %% Gas
import numpy as np
from splinx import draw as sx

gas = sx.Gas(n=160, box=(15, 15, 170, 170), radius=3, speed=100, seed=2).run(3.0)
with sx.doc("physics-sim-gas", 340, 200):
    sx.rect(0, 0, 340, 200, fill="#08072A", stroke=None)
    gas.draw(3.0)                                      # coloured by speed
    v = gas.speeds(3.0)
    hist, _ = np.histogram(v, bins=12, range=(0, 300), density=True)
    bx, by, bw, bh, top = 205, 40, 120, 130, 0.012
    for k, h in enumerate(hist):
        sx.rect(bx + k * bw / 12, by + bh - h * bh / top, bw / 12 - 1, h * bh / top, fill="#6B67EE", stroke=None)
    vs = np.linspace(0, 300, 80)
    sx.poly(np.c_[bx + vs / 300 * bw, by + bh - sx.Gas.maxwell(vs, gas.temperature(3.0)) * bh / top],
            stroke="#1EAAF3", width=1.6)               # the Maxwell–Boltzmann speed density
    sx.text("speeds after 3 s", bx, by + bh + 16, 9, "#C9C6FF")

# %% NBody
from splinx import draw as sx

# a heavy star and two planets on near-circular orbits (G = 1)
bodies = sx.NBody([[150, 110], [150, 60], [150, 185]], [[0, 0], [63, 0], [-51.6, 0]],
                  masses=[200000, 20, 30], softening=2).run(6.0)
with sx.doc("physics-sim-nbody", 300, 220):
    sx.rect(0, 0, 300, 220, fill="#08072A", stroke=None)
    bodies.draw(6.0, trail=6.0)                        # each body with its path behind it
    sx.text(f"energy {bodies.energy(0):.1f} → {bodies.energy(6.0):.1f}", 12, 210, 9, "#C9C6FF")

# %% DoublePendulum
from splinx import draw as sx

pend = sx.DoublePendulum(theta=(2.2, 2.6), lengths=(55, 55), pivot=(150, 120)).run(5.0)
with sx.doc("physics-sim-double-pendulum", 300, 240):
    sx.rect(0, 0, 300, 240, fill="#08072A", stroke=None)
    pend.draw(5.0, trail=5.0)                          # the rods now, the lower bob's last 5 s

# %% Boids
from splinx import draw as sx

flock = sx.Boids(70, box=(0, 0, 320, 200), speed=90, sight=45, cohesion=1.2, seed=3).run(8.0)
with sx.doc("physics-sim-boids", 320, 200):
    sx.rect(0, 0, 320, 200, fill="#08072A", stroke=None)
    flock.draw(8.0, size=5)                            # after 8 s the birds fly in groups

# %% Liquid2D
from splinx import draw as sx

water = sx.Liquid2D(rects=[(20, 20, 50, 60), (80, 20, 50, 60)], box=(10, 10, 260, 170), spacing=5,
                    dyes=["#1EAAF3", "#6B67EE"], shelf=(10, 140, 90)).run(1.5)
with sx.doc("physics-sim-liquid2d", 280, 190):
    sx.rect(0, 0, 280, 190, fill="#08072A", stroke=None)
    sx.line(10, 90, 140, 90, stroke="#C9C6FF", width=2)    # the ledge
    water.draw(1.5)                                    # two dyed liquids poured off the ledge
