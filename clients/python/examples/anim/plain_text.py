"""Plain text in ordinary fonts (Manim's Text): a title written in Inter SemiBold, an anagram whose letters fly to
their new places in Source Serif 4, a line typed in JetBrains Mono and a caption in a light weight. Every label is
glyph outlines, so Write traces them and Transform pairs the same glyphs.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/plain_text.py (writes figs/*.mp4).
"""
from splinx import draw as sx

W, H = 480, 270
INK, SOFT, BLUE = "#ECE9FF", "#9C9AE8", "#1EAAF3"

title = lambda: sx.text("Plain fonts, animated", W / 2, 62, 30, INK, anchor="center", weight="semibold")  # noqa: E731
listen = lambda: sx.text("listen", W / 2, 138, 40, BLUE, anchor="center", font="Source Serif 4")  # noqa: E731
silent = lambda: sx.text("silent", W / 2, 138, 40, BLUE, anchor="center", font="Source Serif 4")  # noqa: E731
code = lambda: sx.text("sx.text(s, x, y, size, font=…)", W / 2, 192, 14, SOFT, anchor="center",  # noqa: E731
                       font="JetBrains Mono")
caption = lambda: sx.text("kerning, ligatures (fi, fl) and fallback fonts from the engine", W / 2, 232, 11, SOFT,  # noqa: E731
                          anchor="center", weight="light")

sx.background("#08072A")
sx.play(sx.Write(title), duration=1.4)
sx.play(sx.FadeIn(listen, lag=0.15), duration=0.8)
sx.wait(0.4)
sx.play(sx.Transform(listen, silent, arc=90), duration=1.4)
sx.play(sx.Type(code), duration=1.2)
sx.play(sx.FadeIn(caption, shift=(0, 6)), duration=0.6)
sx.wait(1.0)
sx.Anim("plain_text", W, H, fps=30).mp4(bg="#08072A")   # from the app's Script panel: also its timeline
