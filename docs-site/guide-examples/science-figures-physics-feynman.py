import numpy as np
from splinx import draw as sx

# Feynman diagrams drawn from three line types: fermions with arrows, wavy photons and curly gluons
INK, PHOTON, GLUON = "#212529", "#E8590C", "#2B8A3E"

def fermion(a, b, flip=False):
    a, b = np.asarray(a, float), np.asarray(b, float)
    sx.line(*a, *b, color=INK, width=1.0)
    m, u = (a + b) / 2, (b - a) / np.linalg.norm(b - a) * (-1 if flip else 1)
    sx.arrow(m - 3.5 * u, m + 3.5 * u, INK, w=0.01, head=5)              # the arrowhead at the middle

def photon(a, b, waves=6, amp=3.0):
    a, b = np.asarray(a, float), np.asarray(b, float)
    s = np.linspace(0, 1, 240)[:, None]
    d = b - a
    n = np.array([-d[1], d[0]]) / np.linalg.norm(d)
    sx.poly(a + s * d + amp * np.sin(2 * np.pi * waves * s) * n, stroke=PHOTON, width=1.0, fill=None)

def gluon(a, b, loops=8, r=3.4):
    a, b = np.asarray(a, float), np.asarray(b, float)
    s = np.linspace(0, 1, 600)
    d = b - a
    L = np.linalg.norm(d)
    u, n = d / L, np.array([-d[1], d[0]]) / L
    ph = 2 * np.pi * loops * s
    along = s * L + r * 0.9 * -np.sin(ph)                                  # a prolate cycloid: the curls of a gluon
    across = r * (1 - np.cos(ph))
    sx.poly(a + along[:, None] * u + across[:, None] * n, stroke=GLUON, width=0.9, fill=None)

def vertex(p):
    sx.circle(*p, 1.8, fill=INK, stroke=None)

lab = lambda s, x, y, **kw: sx.tex(s, x, y, 8.5, anchor="center", valign="middle", **kw)

with sx.doc("science-figures-physics-feynman", 520, 170):
    # (a) e⁺e⁻ → μ⁺μ⁻ through a virtual photon
    v1, v2 = (60, 80), (130, 80)
    fermion((20, 40), v1); fermion((20, 120), v1, flip=True)
    fermion(v2, (170, 40)); fermion(v2, (170, 120), flip=True)
    photon(v1, v2)
    vertex(v1); vertex(v2)
    lab("$e^-$", 14, 32); lab("$e^+$", 14, 128); lab(r"$\mu^-$", 178, 32); lab(r"$\mu^+$", 178, 128)
    lab(r"$\gamma^*$", 95, 66, color=PHOTON)

    # (b) Compton scattering
    v1, v2 = (240, 100), (300, 100)
    fermion((205, 100), v1); fermion(v1, v2); fermion(v2, (335, 100))
    photon((215, 50), v1, waves=4); photon(v2, (325, 50), waves=4)
    vertex(v1); vertex(v2)
    lab("$e^-$", 205, 112); lab("$e^-$", 335, 112); lab(r"$\gamma$", 210, 42, color=PHOTON)
    lab(r"$\gamma$", 330, 42, color=PHOTON)

    # (c) quark–antiquark scattering by gluon exchange
    v1, v2 = (440, 50), (440, 110)
    fermion((395, 30), v1); fermion(v1, (485, 30))
    fermion((395, 130), v2, flip=True); fermion(v2, (485, 130), flip=True)
    gluon(v1, v2, loops=6)
    vertex(v1); vertex(v2)
    lab("$q$", 389, 24); lab("$q$", 491, 24); lab(r"$\bar q$", 389, 138); lab(r"$\bar q$", 491, 138)
    lab("$g$", 458, 80, color=GLUON)

    for x, name in [(95, r"\textbf{a}\ \ $e^+e^- \to \mu^+\mu^-$"), (270, r"\textbf{b}\ \ Compton scattering"),
                    (440, r"\textbf{c}\ \ $q\bar q \to q\bar q$")]:
        sx.tex(name, x, 162, 7.5, anchor="center")
