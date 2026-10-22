"""Eigenvectors, seen: a ring of unit vectors and their images. Under a shear only the arrows along the x axis stay on
their line (one eigenline, area stays 1); under [[2, 1], [1, 2]] two orthogonal lines survive, stretched 3 and 1;
a rotation leaves no line at all (eigenvalues e^{±iθ}).

Run from the app's Script panel to watch it on the timeline, or: python examples/math/eigen_probe.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))
L = sm.LinearMap(P, cell=False, basis=False, det=False, readout=True)
probe = sm.EigenProbe(L, n=32, r=1.2)
th = np.radians(50)

sx.background(t.bg)
sx.add(L, probe)
sx.wait(0.5)
sx.play(L.to([[1, 1], [0, 1]]), L.show_eigen(), duration=2.5)
sx.wait(1.0)
sx.play(L.reset(), L.hide_eigen(), duration=1.2)
sx.play(L.to([[2, 1], [1, 2]]), L.show_eigen(), duration=2.5)
sx.wait(1.0)
sx.play(L.reset(), duration=1.2)
sx.play(L.to([[np.cos(th), -np.sin(th)], [np.sin(th), np.cos(th)]], mode="exp"), duration=2.5)
sx.wait(1.0)
sx.play(L.reset(mode="exp"), L.hide_eigen(), duration=1.2)
sx.Anim("eigen_probe", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
