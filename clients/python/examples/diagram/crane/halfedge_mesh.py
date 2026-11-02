"""The halfedge mesh (Discrete Differential Geometry: An Applied Introduction, §2.5, Figure on p. 19), redrawn and
animated. A polygon mesh; every edge {i, j} is two halfedges ij and ji. The figure's three: ij, the next halfedge
round its face ρ(ij), and its twin η(ij). Then the three orbits: following ρ goes round a face, η swaps the two
halves of an edge, and ρ∘η turns round a vertex. The geometry is the page's, vertex for vertex.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/crane/halfedge_mesh.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx

W, H = 1200, 680
INK, FILL, DARK, ACCENT = "#151515", "#D2D4EA", "#A6AAD8", "#3B3FA8"

# the vertices, as on the page (points of a 110 dpi rendering), then placed on the canvas
PAGE = {"A": (424, 112), "B": (466, 139), "C": (530, 165), "D": (576, 228), "E": (511, 229), "j": (468, 196),
        "i": (424, 229), "H": (363, 148), "I": (363, 229), "J": (355, 300), "K": (421, 335), "L": (441, 282),
        "M": (491, 282), "N": (511, 335)}
S, X0, Y0 = 2.5, 585, 55
V = {k: np.array([X0 + (x - 355) * S, Y0 + (y - 112) * S]) for k, (x, y) in PAGE.items()}
FACES = [list("ijBAHI"), list("jEDCB"), list("iLMEj"), list("IJKLi"), list("LKNM"), list("MNDE")]


def ccw(f):
    """The face's vertices turning anticlockwise on the page (its halfedges then have the face on their left)."""
    P = np.array([V[v] for v in f])
    area = np.sum(P[:, 0] * np.roll(P[:, 1], -1) - P[:, 1] * np.roll(P[:, 0], -1))
    return f if area < 0 else f[::-1]


FACES = [ccw(f) for f in FACES]
# halfedges: (a, b) → its face; next ρ and twin η
FACE_OF = {(f[k], f[(k + 1) % len(f)]): n for n, f in enumerate(FACES) for k in range(len(f))}
NEXT = {(f[k], f[(k + 1) % len(f)]): (f[(k + 1) % len(f)], f[(k + 2) % len(f)]) for f in FACES for k in range(len(f))}
TWIN = {h: (h[1], h[0]) for h in FACE_OF}
EDGES = sorted({tuple(sorted(h)) for h in FACE_OF})

grow, half, trio, rho, eta, rhoeta = (sx.Value(0.0) for _ in range(6))


def harpoon(h, col=INK, w=1.6, inset=7.0, trim=0.2, alpha=1.0):
    """Halfedge h = (a, b): a half-arrow just inside its face, shortened at both ends (as the book draws them)."""
    a, b = V[h[0]], V[h[1]]
    u = (b - a) / np.linalg.norm(b - a)
    n = np.array([u[1], -u[0]])            # towards the face: to the left of travel on the page
    L = np.linalg.norm(b - a)
    p, q = a + u * L * trim + n * inset, b - u * L * trim + n * inset
    if alpha <= 0:
        return
    sx.line(p[0], p[1], q[0], q[1], stroke=col, width=w, opacity=100 * alpha)
    barb = q - u * 11 + n * 6
    sx.poly(np.array([q, barb]), stroke=col, width=w, opacity=100 * alpha)


def label(s, at, size=21, col=INK):
    sx.tex(s, at[0], at[1], size, col, anchor="center", valign="middle")


def mesh():
    g = grow()
    for n, f in enumerate(FACES):
        P = np.array([V[v] for v in f])
        on_face = rho() > 0 and eta() <= 0 and n == FACE_OF[("i", "j")]
        fill = DARK if on_face and rho() > 0.05 else FILL
        sx.poly(P, closed=True, fill=fill, stroke=None, opacity=100 * min(1.0, g * 1.4))
    k = int(len(EDGES) * min(1.0, g))
    for a, b in EDGES[:max(k, 0)]:
        sx.line(*V[a], *V[b], stroke=INK, width=1.6)
    if g >= 1:
        for v in V.values():
            sx.circle(v[0], v[1], 3.6, fill=INK, stroke=None)


def figure_halfedges():
    t = half()
    if t <= 0:
        return
    harpoon(("i", "j"), alpha=min(1, t * 2))
    label("$i$", V["i"] + [-14, 20])
    label("$j$", V["j"] + [18, 6])
    label("$ij$", (V["i"] + V["j"]) / 2 + [-34, -12])
    u = trio()
    if u > 0:
        harpoon(NEXT[("i", "j")], alpha=min(1, u * 2))
        harpoon(TWIN[("i", "j")], alpha=min(1, u * 2))
        label(r"$\rho(ij)$", (V["j"] + V["B"]) / 2 + [-46, -6])
        label(r"$\eta(ij)$", (V["i"] + V["j"]) / 2 + [46, 26])


def orbit_rho():
    """Following ρ from ij: round its face."""
    t = rho()
    if t <= 0 or eta() > 0:
        return
    f = FACES[FACE_OF[("i", "j")]]
    hs, h = [], ("i", "j")
    for _ in range(len(f)):
        hs.append(h)
        h = NEXT[h]
    k = t * len(hs)
    for n, h in enumerate(hs):
        if n < k:
            harpoon(h, col=ACCENT, w=2.6, alpha=min(1.0, k - n))


def orbit_eta():
    """η: the two halves of the edge, back and forth."""
    t = eta()
    if t <= 0 or rhoeta() > 0:
        return
    on = int(t * 4) % 2 == 0
    harpoon(("i", "j") if on else ("j", "i"), col=ACCENT, w=2.8)


def orbit_rhoeta():
    """ρ∘η from ij: every halfedge leaving i, turning round it."""
    t = rhoeta()
    if t <= 0:
        return
    hs, h = [], ("i", "j")
    while True:
        hs.append(h)
        h = NEXT[TWIN[h]]
        if h == ("i", "j"):
            break
    k = t * len(hs)
    sx.circle(V["i"][0], V["i"][1], 13, fill=None, stroke=ACCENT, width=2.2, opacity=100 * min(1, t * 3))
    for n, h in enumerate(hs):
        if n < k:
            harpoon(h, col=ACCENT, w=2.6, alpha=min(1.0, k - n))


def text():
    sx.text("2.5  Halfedge Mesh", 60, 90, 26, INK)
    lines = [(rho, r"the \textbf{faces} are orbits of $\rho$"), (eta, r"the \textbf{edges} are orbits of $\eta$"),
             (rhoeta, r"the \textbf{vertices} are orbits of $\rho\circ\eta$")]
    for n, (v, s) in enumerate(lines):
        if v() > 0:
            sx.tex(r"$\bullet$ " + s, 70, 300 + 52 * n, 22, INK)
    if half() > 0:
        sx.tex(r"$\eta(ij) = ji, \qquad \rho(ij) = jk \quad \forall ijk \in \mathcal{K}$", 60, 190, 22, INK)


sx.background("#FFFFFF")
sx.add(mesh, figure_halfedges, orbit_rho, orbit_eta, orbit_rhoeta, text)
sx.play(grow.to(1.0), duration=2.0, ease="in_out_sine", label="the mesh")
sx.play(half.to(1.0), duration=0.8, ease="out_cubic", label="the halfedge ij")
sx.play(trio.to(1.0), duration=0.8, ease="out_cubic", label="its next and its twin (the figure)")
sx.wait(1.5)
sx.play(rho.to(1.0), duration=3.0, ease="linear", label="faces: orbits of ρ")
sx.wait(0.6)
sx.play(eta.to(1.0), duration=2.0, ease="linear", label="edges: orbits of η")
sx.play(rhoeta.to(1.0), duration=3.0, ease="linear", label="vertices: orbits of ρ∘η")
sx.wait(1.5)
sx.Anim("crane_halfedge_mesh", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
