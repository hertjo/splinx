"""SN2: hydroxide attacks bromomethane from the back of the carbon. The two curly arrows (the lone pair onto carbon,
the C–Br bond's pair onto bromine) hold, the transition state stands in brackets with its partial bonds and
charges, and the three C–H bonds flip like an umbrella (the Walden inversion) as methanol and bromide form.

Run from the app's Script panel to watch it on the timeline, or: python examples/chem/sn2.py (writes figs/*.mp4).
"""
from splinx import chem
from splinx import draw as sx

sn2 = chem.textbook("sn2").place(20, 40, 560, ink="#ECE9FF")

sx.background("#08072A")
sn2.play(arrows=0.8, hold=1.4, react=5.5, end=1.0)     # about nine seconds
sx.Anim("sn2", 600, 330, fps=30).mp4()                  # from the app's Script panel: also its timeline
