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

# %% vector_field
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-vector_field", 480, 270):
    P = sx.Plot(0, 0, 480, 270, (-7.5, 7.5), (-4.22, 4.22))
    # the app's Vector Field effect: stream lines by speed, nullclines, fixed points, separatrices, a trajectory
    V = sm.vector_field(P, preset="pendulum", trajectories=[(-6, 2.6)], spacing=13)
    print([p["name"] for p in V.points])

# %% LiveField
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-LiveField", 480, 270):
    P = sx.Plot(0, 0, 480, 270, (-2.4, 2.4), (-1.35, 1.35))
    V = sm.vector_field(P, "[y, x - x^3 - damping*y]", damping=0.2, eigen=True, trajectories=[(0.1, 1.2)])
    V.grow("Trajectory 1", at=0, duration=3)      # the trajectory draws itself over 3 s
    V.key("damping", 0, 0.2)
    V.key("damping", 4, 0.6)
    print(V, sorted(V.parts)[:3])

# %% flow_particles
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-flow_particles", 480, 270):
    P = sx.Plot(0, 0, 480, 270, (-3.2, 3.2), (-1.8, 1.8))
    V = sm.vector_field(P, preset="dipole", nullclines=False, points=False, arrows=False, spacing=18, line_width=0.6)
    sm.flow_particles(over=V, count=2500, trail=0.4, time=2.0, blend="add")   # time given: a still frame

# %% attractor
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-attractor", 480, 270):
    sx.background("#08072A")
    A = sm.attractor("lorenz", pair=1e-3, time=30, unit=4.5, rotate_x=-14)
    print(A)

# %% LiveAttractor
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-LiveAttractor", 480, 270):
    sx.background("#08072A")
    A = sm.attractor("rossler", mode="cloud", count=800, trail=0.6, time=25, unit=8)
    A.orbit(0, 6, 0, 120)          # the camera turns a third of the way round in 6 s
    A.key("c", 0, 5.7)
    print(A.members)

# %% separation_plot
from splinx import draw as sx
import splinx.math as sm

with sx.doc("math-live-separation_plot", 480, 270):
    sx.background("#08072A")
    r = sm.separation_plot((60, 30, 380, 200), time=30)
    print(round(r["lyapunov"], 3))

# %% field_integrate  [no picture]
import splinx.math as sm

t, pts = sm.field_integrate(preset="vanDerPol", start=(0.1, 0.0), t1=20, method="rk45", tol=1e-9)
print(len(t), pts[-1])

# %% field_fixed_points  [no picture]
import splinx.math as sm

r = sm.field_fixed_points("[a*x - b*x*y, c*x*y - d*y]", (-0.2, -0.2, 6, 4), a=1, b=0.5, c=0.5, d=1)
print([(p["name"], p["at"]) for p in r["points"]])

# %% field_streamlines  [no picture]
import splinx.math as sm

lines = sm.field_streamlines("[-y, x]", (-1, -1, 1, 1), spacing=0.2)
print(len(lines), lines[0].shape)

# %% separation  [no picture]
import splinx.math as sm

r = sm.separation("lorenz", t1=25)
print(round(r["lyapunov"], 3), round(r["doubling"], 3))
