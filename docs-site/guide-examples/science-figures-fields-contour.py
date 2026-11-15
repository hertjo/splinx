import numpy as np
from splinx import draw as sx

# the Müller–Brown potential, a standard test surface for reaction paths
A, a, b, c = [-200, -100, -170, 15], [-1, -1, -6.5, 0.7], [0, 0, 11, 0.6], [-10, -10, -6.5, 0.7]
X0, Y0 = [1, 0, -0.5, -1], [0, 0.5, 1.5, 1]
def V(x, y):
    return sum(Ak * np.exp(ak * (x - xk) ** 2 + bk * (x - xk) * (y - yk) + ck * (y - yk) ** 2)
               for Ak, ak, bk, ck, xk, yk in zip(A, a, b, c, X0, Y0))
def grad(p, h=1e-5):
    return np.c_[(V(p[:, 0] + h, p[:, 1]) - V(p[:, 0] - h, p[:, 1])) / (2 * h),
                 (V(p[:, 0], p[:, 1] + h) - V(p[:, 0], p[:, 1] - h)) / (2 * h)]

# the minimum energy path by the string method: descend, then re-space the images evenly along the string
path = np.linspace([-0.558, 1.442], [0.623, 0.028], 40)
for _ in range(3000):
    path[1:-1] -= 2e-4 * grad(path[1:-1])
    s = np.r_[0, np.cumsum(np.hypot(*np.diff(path, axis=0).T))]
    path = np.c_[np.interp(np.linspace(0, s[-1], 40), s, path[:, 0]), np.interp(np.linspace(0, s[-1], 40), s, path[:, 1])]
E = V(path[:, 0], path[:, 1])

STOPS = [(0, "#1B1F5E"), (0.3, "#3B5BDB"), (0.6, "#74C0FC"), (0.85, "#E7F5FF"), (1, "#FFFFFF")]
levels = np.arange(-150, 101, 12.5)
fills = ["#%02X%02X%02X" % tuple(cv) for cv in sx.cmap(levels, -150, 100, STOPS)]

with sx.doc("science-figures-fields-contour", 480, 220):
    p = sx.Plot(40, 24, 230, 168, xlim=(-1.5, 1.2), ylim=(-0.3, 2.0))
    sx.iso_bands(p, lambda x, y: np.minimum(V(x, y), 100), levels, fills, n=220)   # filled, seam-free bands
    for lv in levels[::2]:
        p.implicit(lambda x, y: V(x, y), level=lv, col="#FFFFFF", w=0.35, n=220)    # every other band's edge
    p.frame(xt="auto", yt="auto", grid=False, box=True, xl="$x$", yl="$y$")
    p.line(path[:, 0], path[:, 1], col="#E8590C", w=1.4)
    k = int(np.argmax(E))
    for (x, y), name in [(path[0], "A"), (path[-1], "B")]:               # minima: filled dots
        p.dots([x], [y], r=2.6, col="#E8590C")
        p.text(name, x, y, size=8, col="#212529", dx=5, dy=-4, bg="#FFFFFF")
    sx.polygon(float(p.X(path[k, 0])), float(p.Y(path[k, 1])), 4.2, n=4, fill="#FFFFFF", stroke="#E8590C",
               width=1.2)                                                 # the saddle: an open diamond
    p.text(r"saddle $\ddagger$", *path[k], size=8, col="#212529", dx=-7, dy=-5, anchor="right", bg="#FFFFFF")
    sx.colorbar(278, 40, 7, 150, -150, 100, STOPS, label=r"$V$")

    # the energy along the path: two barriers, the higher one the rate-limiting step
    q = sx.Plot(340, 40, 125, 130, xlim=(0, 1), ylim=(-160, -20))
    q.frame(xt="auto", yt="auto", grid="y")
    u = np.linspace(0, 1, len(E))
    q.line(u, E, col="#E8590C", w=1.4)
    q.dots(u[[0, -1]], E[[0, -1]], r=2.2, col="#E8590C")
    sx.polygon(float(q.X(u[k])), float(q.Y(E[k])), 4, n=4, fill="#FFFFFF", stroke="#E8590C", width=1.2)
    q.line([0, u[k]], [E[0], E[0]], col="#868E96", w=0.6, dash=[2, 1.5])
    sx.arrow(q.P([u[k] - 0.05], [E[0]])[0], q.P([u[k] - 0.05], [E[k]])[0], "#212529", w=0.7, head=3.2, both=True)
    q.text(rf"$\Delta V^\ddagger = {E[k] - E[0]:.0f}$", u[k] - 0.05, (E[0] + E[k]) / 2, size=7.5, dx=-6,
           anchor="right", bg="#FFFFFF")
    sx.tex("Reaction coordinate", 402, 196, 7, anchor="center")
    sx.rotate(lambda: sx.tex(r"$V$ along the path", 314, 105, 7, anchor="center", valign="middle"), -90)()
