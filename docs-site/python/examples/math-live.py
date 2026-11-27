# Examples for splinx.math.live. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% live_domain
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-live_domain", 480, 270):
    P = sx.Plot(0, 0, 480, 270, (-2.4, 2.4), (-1.35, 1.35))
    # the app's own effect: a = 1 + 0.5i, zeros ringed, poles crossed; every number keyable afterwards
    sm.live_domain(P, "(z^2 - a)/(z^2 + 1)", a=1, a_im=0.5, marks=True)

# %% conformal_grid
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-conformal_grid", 480, 270):
    sx.background("#08072A")
    P = sx.Plot(105, 0, 270, 270, (-1.6, 1.6), (-1.6, 1.6))
    # halfway from the identity to z ↦ z²: (1 - t) z + t z² at t = 0.5
    sm.conformal_grid(P, "z^2", t=0.5, step=0.2, minor=1)

# %% conformal_map
import numpy as np
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-conformal_map", 480, 270):
    sx.background("#08072A")
    a = np.linspace(0, 2 * np.pi, 11)[:-1]
    r = np.where(np.arange(10) % 2 == 0, 110, 45)
    star = sx.poly(list(zip(240 + r * np.sin(a), 135 - r * np.cos(a))), fill="#6B67EE", stroke="#C9C6FF", width=2, closed=True)
    # the star's box read as the window [-1.6, 1.6]; each point z goes to (1 - t) z + t z^2
    sm.conformal_map(star, "z^2", t=0.5, span=3.2, clip=False)

# %% LiveEffect
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-LiveEffect", 480, 270):
    d = sm.live_domain((0, 0, 480, 270), "z^3 - a", a=1, span=4.8, marks=True)
    d.key("a", 0, 1.0)
    d.key("a", 2, -1.0)                       # the three roots turn as a passes through 0
    d.expression("a_im", "0.5 * sin(tau * t / 2)")
    d.set(palette="perceptual", phase_lines=6)
    print(d, d.params)

# %% ceval  [no picture]
import numpy as np
import splinx.math as sm

print(sm.ceval("gamma(z)", 0.5))                         # √π
print(sm.ceval("zeta(z)", np.array([2, -1, 0.5 + 14.134725j])))

# %% zeros_poles  [no picture]
import splinx.math as sm

zeros, poles = sm.zeros_poles("(z - 1)^2 * (z + 1) / (z^2 + 1)")
print("zeros", [(complex(round(z.real, 6), round(z.imag, 6)), k) for z, k in zeros])
print("poles", [(complex(round(z.real, 6), round(z.imag, 6)), k) for z, k in poles])
