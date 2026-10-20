"""Caffeine, ball and stick, turning once in six seconds (a seamless loop); its nitrogens haloed.

Run from the app's Script panel to watch it on the timeline, or: python examples/chem/caffeine.py (writes figs/*.mp4).
"""
from splinx import chem
from splinx import draw as sx

caffeine = chem.molecule("caffeine")
nitrogens = caffeine.select("N")


def figure(cam):
    caffeine.draw(10, 10, 280, camera=cam, highlight=nitrogens)


sx.background("#08072A")
sx.play(sx.Camera3D(figure, lambda u: sx.orbit(u, az0=-70, el=30, bob=12)), duration=6, ease="linear")
sx.Anim("caffeine", 300, 300, fps=30).mp4()   # from the app's Script panel: also its timeline
