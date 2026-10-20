"""Hexahelicene: six rings fused into a helix, which no flat drawing shows without overlaps. Drawn the textbook
way (redrawn from its 3D shape, the rings further back thinner and dimmer), it unfolds into the helix, which then
turns once.

Run from the app's Script panel to watch it on the timeline, or: python examples/chem/helicene.py (writes
figs/*.mp4).
"""
from splinx import chem
from splinx import draw as sx

helicene = chem.molecule("hexahelicene")          # from PubChem once, then from the cache
U = chem.Unfold(helicene, 10, 10, 280, ink="#ECE9FF", camera=sx.Camera(-90, 45))

sx.background("#08072A")
sx.add(U.flat)                                    # the textbook drawing holds
sx.wait(1.5)
sx.play(U, duration=3.5)                          # ... rises into the helix
sx.play(U.orbit(turns=1), duration=6, ease="linear")
sx.Anim("helicene", 300, 300, fps=30).mp4()       # from the app's Script panel: also its timeline
