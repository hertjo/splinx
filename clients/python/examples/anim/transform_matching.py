"""Matching transforms (TransformMatchingTex and TransformMatchingShapes): Pythagoras solved for a in
LaTeX, glyphs that stay flying on arcs that grow with the distance, the rest fading; a formula in a plain font
where a key map turns the word "area" into the letter A; and a row of shapes that finds its partners by outline.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/transform_matching.py
(writes figs/*.mp4).
"""
from splinx import draw as sx

W, H = 480, 270
BG, INK, SOFT, SKY, VIOLET, LILAC = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#C9C6FF"
TINTS = {"a": SKY, "b": VIOLET, "c": LILAC}


def eq(latex):
    return lambda: sx.tex(latex, W / 2, 92, 30, INK, anchor="center", colors=TINTS)


steps = [eq(r"$a^2+b^2=c^2$"), eq(r"$a^2=c^2-b^2$"), eq(r"$a=\sqrt{c^2-b^2}$")]
words = lambda: sx.text("area = width × height", W / 2, 166, 22, SOFT, anchor="center",  # noqa: E731
                        colors={"width": SKY, "height": VIOLET})
short = lambda: sx.text("A = w × h", W / 2, 166, 22, SOFT, anchor="center", colors={"w": SKY, "h": VIOLET})  # noqa: E731


def shapes(order, y):
    def draw():
        for k, name in enumerate(order):
            x = W / 2 + (k - (len(order) - 1) / 2) * 52
            if name == "circle":
                sx.circle(x, y, 13, fill=SKY, stroke=None)
            elif name == "square":
                sx.rect(x - 12, y - 12, 24, 24, radius=3, fill=VIOLET, stroke=None)
            elif name == "star":
                sx.star(x, y, 15, fill=LILAC, stroke=None)
            else:
                sx.polygon(x, y, 14, n=6, fill=SOFT, stroke=None)
    return draw


row = shapes(["circle", "square", "star", "hexagon"], 226)
mixed = shapes(["star", "hexagon", "circle", "square", "circle"], 226)

sx.background(BG)
sx.play(sx.Write(steps[0]), duration=1.4)
sx.wait(0.5)
sx.play(sx.TransformMatchingTex(steps[0], steps[1]), duration=1.6)
sx.wait(0.5)
sx.play(sx.TransformMatchingTex(steps[1], steps[2]), duration=1.4)
sx.wait(0.4)
sx.play(sx.FadeIn(words, lag=0.04), duration=1.0)
sx.wait(0.4)
sx.play(sx.TransformMatchingTex(words, short, key_map={"area": "A", "width": "w", "height": "h"}), duration=1.6)
sx.wait(0.4)
sx.play(sx.FadeIn(row, lag=0.2), duration=0.8)
sx.play(sx.TransformMatchingShapes(row, mixed), duration=1.6)
sx.wait(1.0)
sx.Anim("transform_matching", W, H, fps=30).mp4(bg=BG)   # from the app's Script panel: also its timeline
