# Examples for splinx.three.gaussians. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% splats
import numpy as np
from splinx import draw as sx

rng = np.random.default_rng(4)
n = 40
means = np.c_[rng.uniform(30, 290, n), rng.uniform(30, 170, n)]
covs = np.c_[rng.uniform(6, 22, n), rng.uniform(4, 14, n), rng.uniform(-0.8, 0.8, n)]   # (sx, sy, rho)
colors = rng.choice(["#3B5BDB", "#6B67EE", "#1EAAF3", "#E8862A"], n)

with sx.doc("three-gaussians-splats", 320, 200):
    sx.splats(means, covs, colors, opacity=0.8)          # vector: nested ellipses per splat

# %% levels
import numpy as np
from splinx import draw as sx
from splinx.three.gaussians import levels

table = levels(opacity=0.8, levels=7)                    # [(radius in σ, layer opacity)], outside in
with sx.doc("three-gaussians-levels", 340, 180):
    for r, o in table:
        sx.circle(90, 90, 25 * r, fill="#3B5BDB", stroke=None, opacity=100 * o)
    for i, (r, o) in enumerate(table):
        sx.text(f"r = {r:.2f}σ   opacity {o:.3f}", 190, 40 + 17 * i, 9, "#16143C")

# %% rasterize
import numpy as np
from splinx import draw as sx
from splinx.three.gaussians import rasterize

rng = np.random.default_rng(1)
n = 60
t = np.linspace(0, 2 * np.pi, n, endpoint=False)
means = np.c_[160 + 110 * np.cos(t), 90 + 60 * np.sin(2 * t)]
rgba, (x0, y0, x1, y1) = rasterize(means, 10.0, ["#3B5BDB", "#E8862A"] * (n // 2), opacity=0.7, res=2)
img = np.empty(rgba.shape, np.uint8)                     # straight alpha floats -> 8-bit RGBA
img[..., :3] = rgba[..., :3].clip(0, 255)
img[..., 3] = (rgba[..., 3] * 255).clip(0, 255)

with sx.doc("three-gaussians-rasterize", 320, 180):
    sx.image(img, x0, y0, x1 - x0, y1 - y0, smooth=True)

# %% svg_splat
from splinx import draw as sx
from splinx.three.gaussians import svg_splat

snippet = svg_splat(60, 50, (24, 12, 0.5), "#3B5BDB", stops=4)   # a radial gradient mapped to the splat's ellipse
page = f'<svg xmlns="http://www.w3.org/2000/svg" width="120" height="100">{snippet}</svg>'
with open("splat.svg", "w") as f:
    f.write(page)                                        # a file a browser renders exactly

lines = snippet.replace("><", ">\n<").splitlines()
with sx.doc("three-gaussians-svg-splat", 600, 40 + 11 * len(lines)):
    sx.splats([(80, 30 + 4.5 * len(lines))], [(24, 12, 0.5)], "#3B5BDB")   # the same splat, drawn here
    sx.code("\n".join(l if len(l) < 70 else l[:67] + "..." for l in lines), 160, 12, 7.5, language="plain", numbers=False)

# %% covariances
import numpy as np
from splinx import draw as sx
from splinx.three.gaussians import covariances, ellipse_path

C = covariances([(20, 10, 0.0), (20, 10, 0.7), (12, 12, 0.0), (8, 22, -0.6)], 4)   # (n, 2, 2) matrices
with sx.doc("three-gaussians-covariances", 380, 120):
    for i, S in enumerate(C):
        lam, V = np.linalg.eigh(S)
        M = V * np.sqrt(lam)                             # maps the unit circle to the 1σ ellipse
        cx = 50 + 92 * i
        for r in (1, 2):
            sx.session().queue("path.create", d=ellipse_path(cx, 55, M, r), closed=True,
                               appearance={"fill": None, "stroke": "#3B5BDB", "width": 1.0})
        sx.tex(rf"$\rho={S[0, 1] / np.sqrt(S[0, 0] * S[1, 1]):.1f}$", cx, 112, 8, anchor="center")

# %% ellipse_path
import numpy as np
from splinx import draw as sx
from splinx.three.gaussians import ellipse_path

M = np.array([[30, -8], [14, 18]], float)                # columns: where the unit circle's axes go
with sx.doc("three-gaussians-ellipse-path", 260, 160):
    for r, col in [(2, "#DDEFFA"), (1, "#9FD3F5")]:
        sx.session().queue("path.create", d=ellipse_path(130, 80, M, r), closed=True,
                           appearance={"fill": col, "stroke": "#3B5BDB", "width": 1})
    for j in range(2):
        sx.arrow((130, 80), (130 + M[0, j], 80 + M[1, j]), col="#E8862A", w=1.2)
