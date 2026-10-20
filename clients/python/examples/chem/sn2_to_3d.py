"""SN2, then into 3D: the textbook reaction plays (curly arrows, the transition state, the Walden inversion), and
the scheme it ends on unfolds where it stands: methanol's letters, lone pairs and lines turn into balls and sticks,
its written-out hydrogens move to their places in 3D, bromide becomes one ball keeping its charge, while the
reactants and the arrow fade. Then the products turn.

Run from the app's Script panel to watch it on the timeline, or: python examples/chem/sn2_to_3d.py (writes figs/*.mp4).
"""
from splinx import chem
from splinx import draw as sx

sn2 = chem.textbook("sn2").place(20, 40, 560, ink="#ECE9FF")

sx.background("#08072A")
sn2.play(arrows=0.8, hold=1.4, react=5.5, end=0.8)     # the reaction, ending on the whole scheme
U = sn2.unfold(size=130, camera=sx.Camera(-90, 60))     # starts from exactly that scheme: no jump
sx.play(U, duration=3.0)
sx.play(U.orbit(turns=1), duration=6.0, ease="linear")
sx.wait(0.5)
sx.Anim("sn2_to_3d", 600, 330, fps=30).mp4()            # from the app's Script panel: also its timeline
