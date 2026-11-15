# Examples for splinx.diagram.ad. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.
# Every operation records how to pass a gradient back, so one backward() call gives exact derivatives: the
# plots draw a function (blue) and the derivative read from x.grad (orange, dashed).

# %% sin
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

x = ad.Var(np.linspace(-6.3, 6.3, 241))
y = ad.sin(x)
y.sum().backward()                      # x.grad: the derivative at every sample
P = sx.Plot(40, 16, 300, 170, (-6.3, 6.3), (-1.4, 1.4))
with sx.doc("diagram-ad-sin", 360, 240):
    P.frame(xt="auto", yt="auto")
    ok = (x.grad > -1.4) & (x.grad < 1.4)
    sx.poly(P.P(x.value[ok], x.grad[ok]), stroke="#E8590C", width=1.4, dash=[5, 3])
    sx.poly(P.P(x.value, y.value), stroke="#3B5BDB", width=2)
    sx.tex(r"$\sin x$", 60, 228, 11, "#3B5BDB")
    sx.tex(r"$\cos x$", 210, 228, 11, "#E8590C")

# %% cos
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

x = ad.Var(np.linspace(-6.3, 6.3, 241))
y = ad.cos(x)
y.sum().backward()                      # x.grad: the derivative at every sample
P = sx.Plot(40, 16, 300, 170, (-6.3, 6.3), (-1.4, 1.4))
with sx.doc("diagram-ad-cos", 360, 240):
    P.frame(xt="auto", yt="auto")
    ok = (x.grad > -1.4) & (x.grad < 1.4)
    sx.poly(P.P(x.value[ok], x.grad[ok]), stroke="#E8590C", width=1.4, dash=[5, 3])
    sx.poly(P.P(x.value, y.value), stroke="#3B5BDB", width=2)
    sx.tex(r"$\cos x$", 60, 228, 11, "#3B5BDB")
    sx.tex(r"$-\sin x$", 210, 228, 11, "#E8590C")

# %% exp
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

x = ad.Var(np.linspace(-3, 1.6, 241))
y = ad.exp(x)
y.sum().backward()                      # x.grad: the derivative at every sample
P = sx.Plot(40, 16, 300, 170, (-3, 1.6), (-0.5, 5))
with sx.doc("diagram-ad-exp", 360, 240):
    P.frame(xt="auto", yt="auto")
    ok = (x.grad > -0.5) & (x.grad < 5)
    sx.poly(P.P(x.value[ok], x.grad[ok]), stroke="#E8590C", width=1.4, dash=[5, 3])
    sx.poly(P.P(x.value, y.value), stroke="#3B5BDB", width=2)
    sx.tex(r"$e^x$", 60, 228, 11, "#3B5BDB")
    sx.tex(r"$\frac{d}{dx}e^x = e^x$", 210, 228, 11, "#E8590C")

# %% log
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

x = ad.Var(np.linspace(0.15, 4, 241))
y = ad.log(x)
y.sum().backward()                      # x.grad: the derivative at every sample
P = sx.Plot(40, 16, 300, 170, (0.15, 4), (-2, 4))
with sx.doc("diagram-ad-log", 360, 240):
    P.frame(xt="auto", yt="auto")
    ok = (x.grad > -2) & (x.grad < 4)
    sx.poly(P.P(x.value[ok], x.grad[ok]), stroke="#E8590C", width=1.4, dash=[5, 3])
    sx.poly(P.P(x.value, y.value), stroke="#3B5BDB", width=2)
    sx.tex(r"$\log x$", 60, 228, 11, "#3B5BDB")
    sx.tex(r"$1/x$", 210, 228, 11, "#E8590C")

# %% sqrt
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

x = ad.Var(np.linspace(0.05, 4, 241))
y = ad.sqrt(x)
y.sum().backward()                      # x.grad: the derivative at every sample
P = sx.Plot(40, 16, 300, 170, (0.05, 4), (0, 3))
with sx.doc("diagram-ad-sqrt", 360, 240):
    P.frame(xt="auto", yt="auto")
    ok = (x.grad > 0) & (x.grad < 3)
    sx.poly(P.P(x.value[ok], x.grad[ok]), stroke="#E8590C", width=1.4, dash=[5, 3])
    sx.poly(P.P(x.value, y.value), stroke="#3B5BDB", width=2)
    sx.tex(r"$\sqrt{x}$", 60, 228, 11, "#3B5BDB")
    sx.tex(r"$\frac{1}{2\sqrt{x}}$", 210, 228, 11, "#E8590C")

# %% relu
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

x = ad.Var(np.linspace(-2, 2, 241))
y = ad.relu(x)
y.sum().backward()                      # x.grad: the derivative at every sample
P = sx.Plot(40, 16, 300, 170, (-2, 2), (-0.5, 2))
with sx.doc("diagram-ad-relu", 360, 240):
    P.frame(xt="auto", yt="auto")
    ok = (x.grad > -0.5) & (x.grad < 2)
    sx.poly(P.P(x.value[ok], x.grad[ok]), stroke="#E8590C", width=1.4, dash=[5, 3])
    sx.poly(P.P(x.value, y.value), stroke="#3B5BDB", width=2)
    sx.tex(r"$\max(x, 0)$", 60, 228, 11, "#3B5BDB")
    sx.tex(r"$\mathbf{1}[x>0]$", 210, 228, 11, "#E8590C")

# %% Var
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# Three free points; the energy pulls each towards the next (a triangle shrinking). One backward pass gives every
# point's gradient; the arrows show the descent direction -grad.
x = ad.Var(np.array([[70.0, 160.0], [290.0, 140.0], [170.0, 40.0]]))
e = ((x - x[[1, 2, 0]]) ** 2).sum() * 0.5
e.backward()
with sx.doc("diagram-ad-Var", 360, 210):
    P = x.value
    sx.poly(P, closed=True, fill="#EEF2FF", stroke="#9AA8E8", width=1)
    for p, g in zip(P, x.grad):
        sx.arrow(p, p - 0.25 * g, col="#E8590C", w=1.4)
        sx.circle(p[0], p[1], 4.5, fill="#3B5BDB")
    sx.tex(r"$E = \tfrac12\sum_i |p_i - p_{i+1}|^2$", 180, 196, 11, "#16143C", anchor="center")

# %% const
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# A free point p tied by a spring to a fixed anchor: the anchor enters as a constant (a value, not a parameter),
# so only p is moved by the gradient.
p = ad.Var(np.array([250.0, 70.0]))
anchor = ad.const(np.array([90.0, 140.0]))
e = ad.norm(p - anchor) ** 2
e.backward()
with sx.doc("diagram-ad-const", 340, 200):
    a, q = anchor.value, p.value
    sx.line(*a, *q, stroke="#9AA8E8", width=1, dash=[4, 3])
    sx.rect(a[0] - 6, a[1] - 6, 12, 12, fill="#6C6A8E")
    sx.circle(q[0], q[1], 5, fill="#3B5BDB")
    sx.arrow(q, q - 0.2 * p.grad, col="#E8590C", w=1.4)
    sx.text("anchor: a constant, never moved", a[0] + 20, a[1] + 26, 10, "#6C6A8E", anchor="center")
    sx.text("p: free, moves along -grad", q[0] - 20, q[1] - 14, 10, "#3B5BDB", anchor="center")

# %% lift
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# A pentagon's corners lifted into the graph; the shoelace area is an ordinary formula of them, and its gradient
# at each corner (arrows) is the way that corner should move to grow the area fastest.
t = np.linspace(0, 2 * np.pi, 6)[:-1] + 0.3
P = ad.lift(np.c_[170 + 80 * np.cos(t) * (1 + 0.2 * np.sin(3 * t)), 105 + 70 * np.sin(t)])
Q = P[[1, 2, 3, 4, 0]]
area = 0.5 * (P[:, 0] * Q[:, 1] - Q[:, 0] * P[:, 1]).sum()
area.backward()
with sx.doc("diagram-ad-lift", 340, 210):
    sx.poly(P.value, closed=True, fill="#EEF2FF", stroke="#3B5BDB", width=1.5)
    for p, g in zip(P.value, P.grad):
        sx.arrow(p, p + 0.35 * g, col="#E8590C", w=1.3)
        sx.circle(p[0], p[1], 3.5, fill="#3B5BDB")
    sx.text(f"area = {float(area):.0f} pt²", 170, 110, 11, "#16143C", anchor="center")

# %% stack
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# A point on a circle built from one angle: p = c + r (cos t, sin t), stacked from two scalars. The gradient of its
# distance to a target, with respect to t, says which way round the circle to go.
t = ad.Var(0.4)
c, r = np.array([150.0, 105.0]), 75.0
p = c + r * ad.stack([ad.cos(t), ad.sin(t)])
target = np.array([300.0, 40.0])
d = ad.norm(p - target)
d.backward()
with sx.doc("diagram-ad-stack", 340, 210):
    sx.circle(*c, r, stroke="#9AA8E8", width=1)
    q = p.value
    step = -0.7 * np.sign(t.grad)                 # a step down the gradient, along the circle
    arc = c + r * np.c_[np.cos(np.linspace(0.4, 0.4 + step, 20)), np.sin(np.linspace(0.4, 0.4 + step, 20))]
    sx.poly(arc, stroke="#E8590C", width=1.6)
    sx.arrow(arc[-2], arc[-1], col="#E8590C", w=1.6)
    sx.line(*q, *target, stroke="#6C6A8E", width=0.8, dash=[4, 3])
    sx.circle(*q, 5, fill="#3B5BDB")
    sx.circle(*target, 5, fill="#E8590C")
    sx.text(f"dd/dt = {float(t.grad):.1f}", 150, 200, 10, "#16143C", anchor="center")

# %% concat
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# Two polylines joined into one array of points: the total length is one formula, and its gradient (arrows) is how
# every vertex would move to make the joined path shorter.
a = ad.Var(np.array([[30.0, 150.0], [90.0, 60.0], [150.0, 140.0]]))
b = ad.Var(np.array([[210.0, 50.0], [270.0, 150.0], [320.0, 70.0]]))
P = ad.concat([a, b])
length = ad.norm(P[1:] - P[:-1]).sum()
length.backward()
with sx.doc("diagram-ad-concat", 350, 200):
    sx.poly(a.value, stroke="#3B5BDB", width=2)
    sx.poly(P.value[2:4], stroke="#9AA8E8", width=1.2, dash=[4, 3])
    sx.poly(b.value, stroke="#0CA678", width=2)
    for pts, g in ((a.value, a.grad), (b.value, b.grad)):
        for p, d in zip(pts, g):
            sx.arrow(p, p - 25 * d, col="#E8590C", w=1.2)
            sx.circle(*p, 3.5, fill="#16143C")
    sx.text(f"length = {float(length):.0f} pt", 175, 190, 10, "#16143C", anchor="center")

# %% maximum
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# The larger of two curves; the gradient follows whichever is on top.
x = ad.Var(np.linspace(-2, 2, 241))
y = ad.maximum(ad.sin(2 * x), x * x - 1)
y.sum().backward()
P = sx.Plot(40, 16, 300, 170, (-2, 2), (-4.2, 4.2))
with sx.doc("diagram-ad-maximum", 360, 240):
    P.frame(xt="auto", yt="auto")
    xs = x.value
    sx.poly(P.P(xs, np.sin(2 * xs)), stroke="#B8B6CC", width=1, dash=[3, 3])
    sx.poly(P.P(xs, xs * xs - 1), stroke="#B8B6CC", width=1, dash=[3, 3])
    sx.poly(P.P(xs, x.grad), stroke="#E8590C", width=1.4, dash=[5, 3])
    sx.poly(P.P(xs, y.value), stroke="#3B5BDB", width=2)
    sx.tex(r"$\max(\sin 2x,\ x^2-1)$", 60, 228, 11, "#3B5BDB")
    sx.tex(r"its derivative", 210, 228, 10, "#E8590C")

# %% minimum
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# The smaller of two curves: a clamp min(x², 1) and its gradient, zero where the cap holds.
x = ad.Var(np.linspace(-2, 2, 241))
y = ad.minimum(x * x, 1.0)
y.sum().backward()
P = sx.Plot(40, 16, 300, 170, (-2, 2), (-2.5, 2.5))
with sx.doc("diagram-ad-minimum", 360, 240):
    P.frame(xt="auto", yt="auto")
    sx.poly(P.P(x.value, x.grad), stroke="#E8590C", width=1.4, dash=[5, 3])
    sx.poly(P.P(x.value, y.value), stroke="#3B5BDB", width=2)
    sx.tex(r"$\min(x^2, 1)$", 60, 228, 11, "#3B5BDB")
    sx.tex(r"$2x$ below the cap, $0$ above", 210, 228, 10, "#E8590C")

# %% where_less
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# A piecewise formula: a parabola left of 0, a line right of it. The branch is chosen by value; the gradient
# flows through the branch taken.
x = ad.Var(np.linspace(-2, 2, 241))
y = ad.where_less(x, 0.0, x * x, 0.5 * x)
y.sum().backward()
P = sx.Plot(40, 16, 300, 170, (-2, 2), (-2.5, 4.2))
with sx.doc("diagram-ad-where_less", 360, 240):
    P.frame(xt="auto", yt="auto")
    sx.poly(P.P(x.value, x.grad), stroke="#E8590C", width=1.4, dash=[5, 3])
    sx.poly(P.P(x.value, y.value), stroke="#3B5BDB", width=2)
    sx.tex(r"$x^2$ if $x<0$, else $x/2$", 60, 228, 11, "#3B5BDB")
    sx.tex(r"derivative", 210, 228, 10, "#E8590C")

# %% atan2
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# The angle of a point about a centre (y up). Its gradient is tangent to the circle through the point, of length
# 1/r: moving that way turns the angle fastest.
c = np.array([120.0, 140.0])
p = ad.Var(np.array([250.0, 50.0]))
d = p - c
theta = ad.atan2(-d[1], d[0])                     # the page's y points down: flip it for the usual angle
theta.backward()
with sx.doc("diagram-ad-atan2", 340, 200):
    q, a = p.value, float(theta)
    sx.line(*c, c[0] + 190, c[1], stroke="#B8B6CC", width=1)
    sx.line(*c, *q, stroke="#16143C", width=1.2)
    t = np.linspace(0, a, 30)
    sx.poly(c + 40 * np.c_[np.cos(t), -np.sin(t)], stroke="#3B5BDB", width=1.6)
    sx.tex(rf"$\theta = {np.degrees(a):.1f}^\circ$", c[0] + 48, c[1] - 12, 11, "#3B5BDB")
    sx.arrow(q, q + 2500 * p.grad, col="#E8590C", w=1.4)
    sx.circle(*q, 4.5, fill="#16143C")
    sx.circle(*c, 3, fill="#16143C")
    sx.text("grad θ", q[0] + 2500 * p.grad[0] - 6, q[1] + 2500 * p.grad[1] - 6, 10, "#E8590C", anchor="right")

# %% norm
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# Distance to a centre at every point of a grid at once (norm along the last axis); its gradient is the unit vector
# pointing away from the centre.
gx, gy = np.meshgrid(np.linspace(30, 310, 11), np.linspace(25, 175, 6))
P = ad.Var(np.c_[gx.ravel(), gy.ravel()])
c = np.array([170.0, 100.0])
dist = ad.norm(P - c)
dist.sum().backward()
with sx.doc("diagram-ad-norm", 340, 200):
    for r in (40, 80, 120, 160):
        sx.circle(*c, r, stroke="#DDE3F8", width=1)
    for p, g in zip(P.value, P.grad):
        sx.arrow(p - 8 * g, p + 8 * g, col="#3B5BDB", w=1, head=3.5)
    sx.circle(*c, 4, fill="#E8590C")

# %% dot
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# How far a point reaches along a direction u is dot(p - o, u); its gradient with respect to p is u itself.
o = np.array([40.0, 160.0])
u = np.array([np.cos(-0.45), np.sin(-0.45)])
p = ad.Var(np.array([150.0, 50.0]))
s = ad.dot(p - o, u)
s.backward()
with sx.doc("diagram-ad-dot", 340, 200):
    foot = o + float(s) * u
    sx.line(*o, *(o + 300 * u), stroke="#B8B6CC", width=1)
    sx.line(*p.value, *foot, stroke="#6C6A8E", width=0.8, dash=[4, 3])
    sx.line(*o, *foot, stroke="#3B5BDB", width=3)
    sx.arrow(p.value, p.value + 50 * p.grad, col="#E8590C", w=1.4)
    sx.circle(*p.value, 4.5, fill="#16143C")
    sx.text(f"dot(p − o, u) = {float(s):.0f}", 230, 170, 10, "#3B5BDB", anchor="center")
    sx.text("grad = u", p.value[0] + 56, p.value[1] - 2, 10, "#E8590C")

# %% amin
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# Distance to the nearest of three circles: amin over a distances table. At every grid point the gradient
# points away from the nearest circle only.
C = np.array([[80.0, 70.0], [250.0, 60.0], [170.0, 150.0]])
R = np.array([24.0, 30.0, 20.0])
gx, gy = np.meshgrid(np.linspace(20, 320, 13), np.linspace(15, 190, 8))
P = ad.Var(np.c_[gx.ravel(), gy.ravel()])
D = ad.norm(ad.Var(P.value[:, None, :], [(P, lambda g: g[:, 0, :])]) - C) - R      # (points, circles)
near = ad.amin(D, axis=1)
near.sum().backward()
cols = ["#3B5BDB", "#0CA678", "#E8590C"]
with sx.doc("diagram-ad-amin", 340, 205):
    for c, r, col in zip(C, R, cols):
        sx.circle(*c, r, fill=col, opacity=25, stroke=col)
    for p, g, k, d in zip(P.value, P.grad, np.argmin(D.value, axis=1), near.value):
        if d > 4:                                   # outside every circle
            sx.arrow(p - 6 * g, p + 6 * g, col=cols[k], w=0.9, head=3)

# %% matmul
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad

# Points of the unit circle mapped by a matrix A form an ellipse. The gradient of |A x|² with respect to x is
# 2 AᵀA x (arrows): steepest where A stretches most.
A = np.array([[1.6, 0.6], [0.2, 0.8]])
t = np.linspace(0, 2 * np.pi, 16, endpoint=False)
X = ad.Var(np.c_[np.cos(t), np.sin(t)])
Y = ad.matmul(X, ad.const(A.T))
(Y * Y).sum().backward()
s, o = 55.0, np.array([170.0, 105.0])
with sx.doc("diagram-ad-matmul", 340, 210):
    tt = np.linspace(0, 2 * np.pi, 100)
    circ = np.c_[np.cos(tt), np.sin(tt)]
    sx.poly(o + s * circ * [1, -1], closed=True, stroke="#B8B6CC", width=1)
    sx.poly(o + s * (circ @ A.T) * [1, -1], closed=True, stroke="#3B5BDB", width=1.6)
    for x, g in zip(X.value, X.grad):
        p = o + s * x * [1, -1]
        sx.arrow(p, p + 4.5 * g * [1, -1], col="#E8590C", w=1.1, head=3.5)
        sx.circle(*p, 2.5, fill="#16143C")
    sx.text("unit circle", 30, 196, 10, "#6C6A8E")
    sx.text("A · circle", 230, 196, 10, "#3B5BDB")
