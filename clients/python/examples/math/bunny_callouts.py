"""Labels pinned in 3D, and an equation's terms linked to what they mean. The Stanford bunny turns, coloured by its
Gaussian curvature; callouts stay on its ear tip, nose, tail, neck and haunch, following them round and fading as
they go behind it (Scene3D.callout). Then the terms "K > 0" and "K < 0" light up together with the domes and the
saddles on the bunny (sx.link), one after the other.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/bunny_callouts.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
th = sm.math_theme()
V, F = sm.stanford_bunny()
V = V @ np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float).T   # z up
K = sm.smooth_values(V, F, sm.gaussian_curvature(V, F), 6)
COLORS = sm.curvature_colors(K)
rng = np.random.default_rng(2)
DOMES = V[rng.permutation(np.flatnonzero(K > np.percentile(K, 96)))[:500]]
SADDLES = V[rng.permutation(np.flatnonzero(K < np.percentile(K, 4)))[:500]]
centre = V.mean(0)
PLACES = {   # named points on the scan, by where they lie
    "ear tip": V[np.argmax(V[:, 2])],
    "nose": V[np.argmax(V @ np.array([-1.0, 0.1, 0.2]))],
    "tail": V[np.argmax(V @ np.array([1.0, 0.0, -0.3]))],
    "neck (a saddle)": V[np.argmin(K + 50 * np.linalg.norm(V - (centre + [-0.35, 0, 0.35]), axis=1))],
    "haunch (a dome)": V[np.argmax(K - 60 * np.linalg.norm(V - (centre + [0.35, -0.4, 0.0]), axis=1))],
}
spin = sx.Value(0.0)
domes = sx.Value(0.0)
saddles = sx.Value(0.0)
S_now = {}


def equation():
    sx.tex(r"$K > 0:\ \text{dome}\qquad K < 0:\ \text{saddle}$", W / 2, 500, 24, th.ink, anchor="center",
           colors={"K > 0": th.sky, "K < 0": th.violet})


def scene():
    S = sx.Scene3D(W, 460, camera=sx.orbit(spin(), az0=-100, el=14, zoom=1.25), box=((-1, 1),) * 3,
                   aspect=(1, 1, 1), fit="sphere", res=1.5)
    sm.draw_mesh(S, V, F, colors=COLORS, material="ceramic", place=False)
    S.ambient_occlusion(radius=10, reach=0.1, strength=0.45)
    S.place("bunny")
    for name, p in PLACES.items():
        S.callout(name, p, size=12, col=th.ink, line=th.lilac, glow=True)
    S_now["S"] = S


def links():
    S = S_now.get("S")
    if S is None:
        return
    sx.link(equation, "K > 0", (S, DOMES), amount=domes, color=th.sky, bend=-35)
    sx.link(equation, "K < 0", (S, SADDLES), amount=saddles, color=th.violet, bend=35)


sx.background(th.bg)
sx.add(scene, equation, links)
sx.play(spin.to(0.5), duration=8, ease="smooth", label="labels follow")
sx.play(domes.to(1.0), duration=1.2, label="domes")
sx.wait(1.5)
sx.play(domes.to(0.0), saddles.to(1.0), duration=1.2, label="saddles")
sx.wait(1.5)
sx.play(saddles.to(0.0), spin.to(1.0), duration=6, ease="smooth")
sx.Anim("bunny_callouts", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
