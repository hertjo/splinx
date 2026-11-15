# Examples for splinx.native. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% available
from splinx import draw as sx
from splinx import native

ok = native.available()                     # starts the helper if it can
with sx.doc("native-available", 340, 100):
    sx.circle(40, 50, 14, fill="#2E9E5B" if ok else "#C0392B", stroke=None)
    sx.text(f"native.available() = {ok}", 70, 47, 13)
    sx.text("without it every kernel falls back to numpy: same result, slower", 70, 67, 8, color="#6C6A8E")

# %% rasterize
import numpy as np
from splinx import draw as sx
from splinx import native

h, w = 120, 200
img = np.zeros((h, w, 4), np.uint8)
zb = np.full((h, w), -np.inf)                # depth: larger is nearer
X = np.array([[20, 150, 40], [60, 190, 180]], float)
Y = np.array([[10, 60, 110], [100, 10, 110]], float)
Z = np.array([[0, 10, 0], [10, 0, 5]], float)   # the two triangles cross in depth
C = np.array([[[59, 91, 219]] * 3, [[232, 134, 42]] * 3], float)
ok = native.rasterize(img, zb, X, Y, Z, C, fresh=True)
with sx.doc("native-rasterize", 320, 220):
    sx.image(img, 20, 10, 280, 168)
    sx.text(f"two triangles, the nearer kept per pixel (helper used: {ok})", 160, 205, 9, anchor="center",
            color="#6C6A8E")

# %% depth_of_field
import numpy as np
from splinx import draw as sx
from splinx import native

h, w = 100, 240
img = np.full((h, w, 4), 255, np.uint8)
zb = np.zeros((h, w))
for i, (c, depth) in enumerate((((59, 91, 219), 0.0), ((46, 158, 91), 5.0), ((232, 134, 42), 10.0))):
    img[20:80, 20 + 75 * i:70 + 75 * i, :3] = c
    zb[20:80, 20 + 75 * i:70 + 75 * i] = depth
before = img.copy()
native.depth_of_field(img, zb, focus=5.0, depth_range=5.0, radius=6)   # sharp at depth 5
with sx.doc("native-depth-of-field", 320, 300):
    sx.image(before, 20, 10, 280, 117)
    sx.image(img, 20, 150, 280, 117)
    sx.text("above: the image; below: depths 0, 5, 10 with the focus at 5", 160, 290, 10, anchor="center", color="#6C6A8E")

# %% ambient_occlusion
import numpy as np
from splinx import draw as sx
from splinx import native

h, w = 120, 200
y, x = np.mgrid[0:h, 0:w]
block = (abs(x - 100) < 40) & (abs(y - 60) < 30)
zb = np.where(block, 20.0, 0.0)                                   # a raised block on a floor
img = np.full((h, w, 4), 255, np.uint8)
img[~block, :3] = (214, 222, 240)
before = img.copy()
native.ambient_occlusion(img, zb, radius=16, reach=25, strength=1.0)   # darkens the floor along the block
with sx.doc("native-ambient-occlusion", 320, 140):
    sx.image(before, 10, 10, 145, 87)
    sx.image(img, 165, 10, 145, 87)
    sx.text("flat shading", 82, 118, 9, anchor="center", color="#6C6A8E")
    sx.text("with ambient occlusion", 237, 118, 9, anchor="center", color="#6C6A8E")

# %% sparse_solve
import numpy as np
from splinx import draw as sx
from splinx import native

n = 200                                      # -u'' = 1 on (0, 1), u = 0 at both ends
hstep = 1 / (n + 1)
rows = np.r_[np.arange(n), np.arange(1, n)]
cols = np.r_[np.arange(n), np.arange(n - 1)]
vals = np.r_[np.full(n, 2.0), np.full(n - 1, -1.0)] / hstep ** 2   # the lower triangle only
u = native.sparse_solve(n, rows, cols, vals, np.ones(n))
xs = np.linspace(hstep, 1 - hstep, n)
with sx.doc("native-sparse-solve", 320, 180):
    P = sx.Plot(45, 15, 250, 130, (0, 1), (0, 0.14))
    P.frame(xt="auto", yt="auto", xl="$x$", yl="$u$")
    P.line(xs, xs * (1 - xs) / 2, col="#9AA0B5", w=4)
    P.line(xs, u, col="#3B5BDB", w=1.2)
    sx.text("solve (blue) over the exact x(1 − x)/2 (grey)", 170, 172, 9, anchor="center", color="#6C6A8E")

# %% sparse_eigen
import numpy as np
from splinx import draw as sx
from splinx import native

n = 150                                      # the modes of a string: K φ = λ M φ
hstep = 1 / (n + 1)
rows = np.r_[np.arange(n), np.arange(1, n)]
cols = np.r_[np.arange(n), np.arange(n - 1)]
vals = np.r_[np.full(n, 2.0), np.full(n - 1, -1.0)] / hstep
lam, phi = native.sparse_eigen(n, rows, cols, vals, np.full(n, hstep), sigma=0.0, k=3)
xs = np.linspace(hstep, 1 - hstep, n)
with sx.doc("native-sparse-eigen", 320, 190):
    P = sx.Plot(45, 15, 250, 130, (0, 1), (-1.6, 1.6))
    P.frame(xt="auto", yt="auto", xl="$x$")
    for k, c in zip(range(3), ("#3B5BDB", "#E8862A", "#2E9E5B")):
        P.line(xs, phi[:, k] * np.sign(phi[5, k]), col=c, w=1.3)
    sx.text("λ = " + ", ".join(f"{v:.2f}" for v in lam) + f"  (π² k²: {np.pi ** 2:.2f}, {4 * np.pi ** 2:.2f}, {9 * np.pi ** 2:.2f})",
            170, 180, 8, anchor="center", color="#6C6A8E")

# %% liquid2d
import numpy as np
from splinx import draw as sx
from splinx import native

h = 5.0                                      # a dam break: two dyed blocks of water in a 300 × 150 box
gx, gy = np.meshgrid(np.arange(2.5, 80, h), np.arange(42.5, 150, h))
left = np.c_[gx.ravel(), gy.ravel()]
right = left + [215, 0]
pos = np.r_[left, right]
dye = np.r_[np.tile([0.05, 0.2, 0.9], (len(left), 1)), np.tile([0.9, 0.3, 0.02], (len(right), 1))]
frames = native.liquid2d(pos, dye, h, 0.0, 300.0, 150.0, 900.0, 1 / 60, 0.6, None, 46)
with sx.doc("native-liquid2d", 640, 190):
    for j, k in enumerate((0, 45)):
        P, D = frames[k]
        for c, sel in (("#3B5BDB", D[:, 0] < D[:, 2]), ("#E8862A", D[:, 0] >= D[:, 2])):
            sx.dots(P[sel] + [10 + 320 * j, 10], r=2.4, col=c)
        sx.rect(10 + 320 * j, 10, 300, 150, fill=None, stroke="#9AA0B5")
        sx.text(f"frame {k + 1}", 160 + 320 * j, 180, 10, anchor="center", color="#6C6A8E")
