import numpy as np
from splinx import draw as sx

# (a) the far-field pattern of a linear array, elements half a wavelength apart, steered to 20°
th = np.linspace(-np.pi, np.pi, 2001)
def pattern_db(N, steer):
    psi = np.pi * (np.sin(th) - np.sin(np.radians(steer)))
    with np.errstate(divide="ignore", invalid="ignore"):
        af = np.abs(np.sin(N * psi / 2) / (N * np.sin(psi / 2)))
    af = np.nan_to_num(af, nan=1.0) * (1 + np.cos(th)) / 2        # each element radiates forwards (a cardioid)
    return np.clip(20 * np.log10(np.maximum(af, 1e-6)), -40, 0)

# (b) direction tuning of a visual neuron: mean firing rate in 12 directions of motion
dirs = np.radians(np.arange(0, 360, 30))
rate = 4 + 22 * np.exp(2.2 * (np.cos(dirs - np.radians(60)) - 1)) + 9 * np.exp(2.2 * (np.cos(dirs - np.radians(240)) - 1))

with sx.doc("science-figures-plots-polar", 440, 240):
    a = sx.Plot(30, 30, 170, 170, xlim=(-44, 44), ylim=(-44, 44))
    a.polar(rings=4, spokes=12, rmax=40, labels=True)
    for N, col, dash in [(8, "#3B5BDB", None), (4, "#E8590C", [3, 1.5])]:
        r = pattern_db(N, 20) + 40                                   # 0 dB on the outer ring, −40 dB at the centre
        a.line(r * np.cos(th), r * np.sin(th), col=col, w=1.2, dash=dash, decimate=False)
    c, s = np.cos(np.radians(195)), np.sin(np.radians(195))         # ring values in the gap where both patterns are low
    for r in (10, 20, 30):
        a.text(f"${r - 40}$", r * c, r * s, size=6, col="#868E96", anchor="center", dy=2, bg="#FFFFFF")
    sx.legend([("$N = 8$ elements", "#3B5BDB", "line"), ("$N = 4$ elements", "#E8590C", "dash")], 30, 222, row=True)
    sx.tex("gain in dB, 0 on the outer ring", 115, 233, 6.5, "#868E96", anchor="center")

    b = sx.Plot(260, 30, 170, 170, xlim=(-35, 35), ylim=(-35, 35))
    b.polar(rings=3, spokes=12, rmax=30, labels=True)
    pt = b.w / 70                                                    # pt per spike s⁻¹
    for d, rr in zip(dirs, rate):
        sx.sector(float(b.X(0)), float(b.Y(0)), rr * pt, np.degrees(d) - 13, np.degrees(d) + 13,
                  fill="#7048E8", stroke="#FFFFFF", width=0.5, opacity=75)
    c, s = np.cos(np.radians(285)), np.sin(np.radians(285))
    for r in (10, 20, 30):   # lint-ok: in the gap between two sectors; the check sees only the sectors' boxes
        b.text(f"${r}$", r * c, r * s, size=5.5, col="#868E96", anchor="center", dy=2, bg="#FFFFFF")
    sx.tex(r"Firing rate (spikes s$^{-1}$) by direction of motion", 345, 226, 6.5, anchor="center")
    sx.tex(r"\textbf{a}", 8, 18, 10)
    sx.tex(r"\textbf{b}", 248, 18, 10)
