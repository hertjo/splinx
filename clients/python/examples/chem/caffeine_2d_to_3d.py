"""Caffeine's skeletal formula unfolds into the 3D molecule, which then turns once.

Run from the app's Script panel to watch it on the timeline, or: python examples/chem/caffeine_2d_to_3d.py (writes
figs/*.mp4).
"""
from splinx import chem
from splinx import draw as sx

caffeine = chem.molecule("caffeine")
U = chem.Unfold(caffeine, 10, 10, 280, ink="#ECE9FF", camera=sx.Camera(-90, 55))

sx.background("#08072A")
sx.add(U.flat)                                    # the skeletal formula holds
sx.wait(1.2)
sx.play(U, duration=2.8)                          # ... unfolds into 3D
sx.play(U.orbit(turns=1), duration=4, ease="linear")
sx.Anim("caffeine_2d_to_3d", 300, 300, fps=30).mp4()   # from the app's Script panel: also its timeline
