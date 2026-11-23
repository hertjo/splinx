from splinx import draw as sx
import splinx.math as sm

# 1,500 particles in the Van der Pol oscillator, x'' - mu (1 - x^2) x' + x = 0: wherever they start, they are drawn
# onto one closed orbit, the limit cycle. Three moments of the same run; trails coloured by speed.
mu = 1.5
f = lambda x, y: (y, mu * (1 - x * x) * y - x)
ramp = ["#C5CEF5", "#748FFC", "#3B5BDB", "#16143C"]          # slow to fast, on white
P0 = sx.Plot(0, 0, 1, 1, (-4.2, 4.2), (-4.4, 4.4))
fl = sm.ODEParticles(P0, f, n=1500, seed=2, dt=0.01, duration=6.0, trail=0.5, pieces=5, width=0.5, dot=0.8,
                     ramp=ramp)

with sx.doc("science-figures-fields-particles", 560, 200):
    for k, time in enumerate((0.0, 0.8, 4.0)):
        x = 10 + k * 185
        fl.P = sx.Plot(x, 10, 170, 160, (-4.2, 4.2), (-4.4, 4.4))
        sx.rect(x, 10, 170, 160, radius=6, fill=None, stroke="#C9CCDA", width=0.8)
        fl.draw(time)
        sx.tex(f"$t = {time:g}$", x + 85, 190, 9, "#62667E", anchor="center")
