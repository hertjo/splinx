# Examples for splinx.geo.tangents. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% tangent_circles
from splinx import draw as sx

a = lambda: sx.circle(110, 160, 18, fill="#E9EBF2", stroke="#16143C")
b = lambda: sx.circle(205, 150, 24, fill="#E9EBF2", stroke="#16143C")
c = lambda: sx.circle(158, 218, 11, fill="#E9EBF2", stroke="#16143C")

with sx.doc("geo-tangents-tangent_circles", 320, 320):
    for x, y, r in sx.tangent_circles(a, b, c):        # the eight Apollonius circles
        sx.circle(x, y, r, fill=None, stroke="#3B5BDB", width=0.8)
    a(), b(), c()

# %% common_tangents
from splinx import draw as sx

a = lambda: sx.circle(80, 90, 30, fill="#E9EBF2", stroke="#16143C")
b = lambda: sx.ellipse(200, 90, 50, 30, fill="#E9EBF2", stroke="#16143C")

with sx.doc("geo-tangents-common_tangents", 280, 180):
    for t in sx.common_tangents(a, b):                  # BiTangent(kind, start, end)
        sx.line(t.start, t.end, stroke="#3B5BDB" if t.kind == "external" else "#E8590C", width=1.2)
    a(), b()

# %% crossings
from splinx import draw as sx
import numpy as np

t = np.linspace(0, 2 * np.pi, 400, endpoint=False)
figure = lambda: sx.poly(np.c_[140 + 110 * np.sin(3 * t), 90 + 70 * np.sin(2 * t)], closed=True,
                         stroke="#16143C", width=1.2)

with sx.doc("geo-tangents-crossings", 280, 180):
    figure()
    for x, y in sx.crossings(figure):                     # where the curve crosses itself
        sx.dot(x, y, 3, col="#E8590C")

# %% trim_at_crossings
from splinx import draw as sx

a = lambda: sx.circle(110, 90, 50)
b = lambda: sx.circle(170, 90, 50)

with sx.doc("geo-tangents-trim_at_crossings", 280, 180):
    for d in sx.trim_at_crossings(a, b, at=(120, 90)):   # remove the arc of b inside a
        sx.path_data(d, fill=None, stroke="#16143C", width=1.4)

# %% path_data
from splinx import draw as sx

with sx.doc("geo-tangents-path_data", 280, 120):
    sx.path_data("M40,90 C80,10 200,10 240,90", fill=None, stroke="#3B5BDB", width=2)

# %% BiTangent
from splinx import draw as sx

a = lambda: sx.circle(70, 60, 30)
b = lambda: sx.circle(200, 60, 20)
outer = [t for t in sx.common_tangents(a, b) if t.kind == "external"]
print(outer[0].start, outer[0].end)
