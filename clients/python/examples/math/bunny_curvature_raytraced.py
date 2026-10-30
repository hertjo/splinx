"""The Stanford bunny's curvatures, ray traced: Gaussian curvature, mean curvature and developability as vertex
colours on three marble bunnies (sx.model with (vertices, faces, colours): the colours replace the material's own,
light still scatters under the surface).

Run from the app's Script panel, or: python examples/math/bunny_curvature_raytraced.py (writes figs/*.pdf).
"""
import splinx.math as sm
from splinx import draw as sx

th = sm.math_theme()
V, F = sm.stanford_bunny()
FIELDS = [("Gaussian curvature", sm.curvature_colors(sm.smooth_values(V, F, sm.gaussian_curvature(V, F), 6))),
          ("mean curvature", sm.curvature_colors(sm.smooth_values(V, F, sm.mean_curvature(V, F), 6))),
          ("developability", sm.curvature_colors(sm.smooth_values(V, F, sm.developability(V, F), 4),
                                                 stops=(th.violet, "#5D59D6", "#9FF0FF")))]

with sx.doc("bunny_curvature_raytraced", 960, 420):
    sx.rect(0, 0, 960, 420, fill=th.bg, stroke=None)
    for i, (name, colors) in enumerate(FIELDS):
        sx.model((V, F, colors), 20 + 315 * i, 40, 290, 320, preset="marble", render="raytraced", turn=(0, -30, 0))
        sx.text(name, 165 + 315 * i, 392, 16, th.ink, anchor="center")
