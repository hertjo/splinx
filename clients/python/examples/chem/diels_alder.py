"""Diels–Alder: s-cis butadiene and ethylene close a six-membered ring. Three curly arrows run round the forming
ring (ethylene's π bond to C1, C1=C2's π bond into C2–C3, C3=C4's π bond to the far ethylene carbon); then the
two new σ bonds grow, the double bonds move, and cyclohexene glides past the arrow.

Run from the app's Script panel to watch it on the timeline, or: python examples/chem/diels_alder.py (writes
figs/*.mp4).
"""
from splinx import chem
from splinx import draw as sx

da = chem.textbook("diels-alder").place(30, 40, 540, ink="#ECE9FF")

sx.background("#08072A")
da.play(arrows=0.7, hold=1.2, react=5.0, end=1.0)      # about nine seconds
sx.Anim("diels_alder", 600, 260, fps=30).mp4()          # from the app's Script panel: also its timeline
