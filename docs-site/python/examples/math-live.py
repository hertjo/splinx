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

# %% linear_plane
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-linear_plane", 480, 270):
    P = sx.Plot(0, 0, 480, 270, (-6, 6), (-3.375, 3.375))
    # the app's own Linear Map effect: a symmetric matrix with its eigenlines, λ labels and det readout
    sm.linear_plane(P, [[2, 1], [1, 2]], eigen=True, label_size=11)

# %% LivePlane
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-LivePlane", 480, 270):
    P = sx.Plot(0, 0, 480, 270, (-6, 6), (-3.375, 3.375))
    L = sm.linear_plane(P, svd=True, label_size=11)
    L.to([[1, 1], [0, 1]], duration=1.5)      # step 0 → 1 from 0 s to 1.5 s: the shear
    L.apply([[0, -1], [1, 0]])                # step 1 → 2: a quarter turn of what is there
    L.inverse()                               # step 2 → 3: back to the shear
    L.set(step=2)                             # shown as it stands after the turn
    print(L, L.matrices[-1].tolist(), sorted(L.parts)[:4])

# %% linear_map
import numpy as np
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-linear_map", 480, 270):
    sx.background("#08072A")
    a = np.linspace(0, 2 * np.pi, 11)[:-1]
    r = np.where(np.arange(10) % 2 == 0, 80, 34)
    star = sx.poly(list(zip(240 + r * np.sin(a), 135 - r * np.cos(a))), fill="#6B67EE", stroke="#C9C6FF", width=2, closed=True)
    # about the star's centre: half way along the shear's path (keyable t)
    sm.linear_map(star, [[1, 1], [0, 1]], t=0.5)

# %% eigen  [no picture]
import splinx.math as sm

e = sm.eigen([[2, 1], [1, 2]])
print(e["kind"], e["values"], [round(x, 4) for x in e["lines"][0]["vector"]], e["det"])
print(sm.eigen([[1, 1], [0, 1]])["kind"], sm.eigen([[0, -1], [1, 0]])["theta"])

# %% matrix_path  [no picture]
import splinx.math as sm

r = sm.matrix_path([[0.5, -1.5], [1.5, 0.5]], t=[0.5])
print(r["path"], "|", r["note"], "|", [[round(x, 3) for x in row] for row in r["matrices"][0]], round(r["det"][0], 3))

# %% construction
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-construction", 480, 270):
    P = sx.Plot(0, 0, 480, 270, (-6, 6), (-3.375, 3.375))
    # the app's own Construction effect: Euclid I.1, the equilateral triangle on AB
    G = sm.construction(P, label_size=13)
    A, B = G.point(-1.6, -1.4, "A"), G.point(1.6, -1.4, "B")
    C = G.intersect(G.circle(A, B, "ca"), G.circle(B, A, "cb"), 0, "C")
    G.polygon(A, B, C, fill="#1EAAF3")

# %% LiveConstruction
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-LiveConstruction", 480, 270):
    P = sx.Plot(0, 0, 480, 270, (-6, 6), (-3.375, 3.375))
    G = sm.Construction(P, live=True)        # the same builders, now returning names
    O, K = G.point(-0.6, 0, "O"), G.point(1.6, 0, "K", show=False)
    c = G.circle(O, K, "c")
    X = G.on(c, 0.0, "P")
    Q = G.point(0.6, 0, "Q")
    F = G.foot(Q, G.tangent(c, X, 0, "tan"), "F")
    G.locus(F, X, 0, 6.283, n=400, label="pedal", col="#1EAAF3", w=2.5)   # the whole limaçon
    G.move("P", t=1.2)
    print(G, sorted(G.parts)[:4])

# %% construction_eval  [no picture]
import splinx.math as sm

v = sm.construction_eval({"A": {"kind": "point", "x": 0, "y": 0}, "B": {"kind": "point", "x": 4, "y": 0},
                          "C": {"kind": "point", "x": 0, "y": 3}, "t": {"kind": "polygon", "of": ["A", "B", "C"]},
                          "area": {"kind": "area", "of": ["t"]}, "h": {"kind": "length", "of": ["B", "C"]}})
print(v["area"], v["h"])

# %% proof_template
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-proof_template", 480, 270):
    sx.background("#08072A")
    r = sm.proof_template("inscribedAngle", x=0, y=0, width=480, height=270, statements=False)
    print(len(r["steps"]), r["readouts"], round(r["end"], 2))
