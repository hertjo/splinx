# Examples for splinx.anim.timeline. Each cell starts with "# %% <name>" and runs on its own; the figure or video it
# writes is shown. Animations are built with sx.play / sx.wait and written as a short MP4 by sx.Anim(...).mp4().

# %% play
from splinx import draw as sx

dot = lambda: sx.circle(50, 80, 18, fill="#3B5BDB", stroke=None)
sx.play(sx.FadeIn(dot), duration=0.6)                       # each play runs its animations together
sx.play(sx.MoveTo(dot, (250, 80)), duration=1.2, ease="smooth")
sx.wait(0.4)
sx.Anim("play", 300, 160, fps=12).mp4()

# %% wait
from splinx import draw as sx

a = lambda: sx.rect(40, 50, 60, 60, radius=8, fill="#DDEFFA", stroke="#3B5BDB", width=1.5)
b = lambda: sx.rect(200, 50, 60, 60, radius=8, fill="#3B5BDB", stroke=None)
sx.play(sx.FadeIn(a), duration=0.5)
sx.wait(0.8)                                                # hold the picture for 0.8 s
sx.play(sx.FadeIn(b), duration=0.5)
sx.wait(0.8)
sx.Anim("wait", 300, 160, fps=12).mp4()

# %% add
from splinx import draw as sx

title = lambda: sx.text("added at once", 150, 40, 14, "#16143C", anchor="center")
box = lambda: sx.rect(110, 70, 80, 60, radius=8, fill="#DDEFFA", stroke="#3B5BDB", width=1.5)
sx.add(title)                                               # on screen from now on, no transition
sx.play(sx.Create(box), duration=1.2)
sx.wait(0.5)
sx.add(lambda: sx.circle(150, 100, 14, fill="#E8862A", stroke=None))
sx.wait(0.8)
sx.Anim("add", 300, 160, fps=12).mp4()

# %% remove
from splinx import draw as sx

dots = [lambda i=i: sx.circle(60 + 60 * i, 80, 16, fill="#3B5BDB", stroke=None) for i in range(4)]
sx.add(*dots)
for d in dots[::-1]:
    sx.wait(0.5)
    sx.remove(d)                                            # off the screen at once
sx.wait(0.5)
sx.Anim("remove", 300, 160, fps=12).mp4()

# %% sequence
from splinx import draw as sx

sx.play(sx.FadeIn(lambda: sx.text("discarded", 150, 80, 16, anchor="center")))
seq = sx.sequence(reset=True)                               # start a fresh default sequence
ring = lambda: sx.circle(150, 80, 40, fill=None, stroke="#3B5BDB", width=3)
sx.play(sx.Create(ring), duration=1.2)
sx.play(sx.Indicate(ring, color="#E8862A"), duration=0.8)
print(f"{seq.duration:.1f} s in {len(seq.segments)} segments")
sx.Anim("sequence", 300, 160, fps=12).mp4()

# %% Sequence
from splinx import draw as sx

seq = sx.Sequence()                                         # a sequence of its own, not the default one
sq = lambda: sx.rect(40, 50, 60, 60, radius=6, fill="#3B5BDB", stroke=None)
seq.add(sq)
seq.play(sx.MoveTo(sq, (230, 80)), duration=1.2)
seq.play(sx.Rotate(sq, 90), duration=0.8)
seq.wait(0.3)
sx.Anim("own-sequence", 300, 160, scene=seq, fps=12).mp4()  # scene=seq: this one is exported

# %% background
from splinx import draw as sx

sx.background("#16143C")                                    # under everything in the sequence
star = lambda: sx.star(150, 80, 40, fill="#F6D58A", stroke=None)
sx.play(sx.SpinIn(star), duration=1.2)
sx.wait(0.6)
sx.Anim("background", 300, 160, fps=12).mp4(bg="#16143C")

# %% FadeIn
from splinx import draw as sx

eq = lambda: sx.tex(r"$a^2 + b^2 = c^2$", 150, 70, 24, anchor="center")
note = lambda: sx.text("one glyph after another", 150, 120, 12, "#6C6A8E", anchor="center")
sx.play(sx.FadeIn(eq, shift=(0, 16)), duration=1.0)         # rises 16 pt into place while it appears
sx.play(sx.FadeIn(note, lag=0.08), duration=1.2)            # shape after shape
sx.wait(0.4)
sx.Anim("fadein", 300, 160, fps=12).mp4()

# %% FadeOut
from splinx import draw as sx

left = lambda: sx.circle(90, 80, 30, fill="#3B5BDB", stroke=None)
right = lambda: sx.circle(210, 80, 30, fill="#E8862A", stroke=None)
sx.add(left, right)
sx.wait(0.4)
sx.play(sx.FadeOut(left, shift=(0, 30)), sx.FadeOut(right, scale=0.2), duration=1.2)
sx.wait(0.4)
sx.Anim("fadeout", 300, 160, fps=12).mp4()

# %% Write
from splinx import draw as sx

eq = lambda: sx.tex(r"$\displaystyle \int_0^1 x^2\,dx = \frac{1}{3}$", 150, 85, 22, anchor="center")
sx.play(sx.Write(eq), duration=2.0)                         # traced by hand, then filled
sx.wait(0.6)
sx.Anim("write", 300, 160, fps=12).mp4()

# %% Unwrite
from splinx import draw as sx

eq = lambda: sx.tex(r"$e^{i\pi} + 1 = 0$", 150, 85, 26, anchor="center")
sx.add(eq)
sx.wait(0.5)
sx.play(sx.Unwrite(eq), duration=1.6)                       # the last glyph goes first
sx.wait(0.3)
sx.Anim("unwrite", 300, 160, fps=12).mp4()

# %% Create
import numpy as np
from splinx import draw as sx

t = np.linspace(0, 2 * np.pi, 300)
rose = lambda: sx.poly(np.c_[90 + 50 * np.cos(3 * t) * np.cos(t), 80 + 50 * np.cos(3 * t) * np.sin(t)],
                       stroke="#3B5BDB", width=2)
box = lambda: sx.rect(180, 40, 80, 80, radius=10, fill="#F6D58A", stroke="#E8862A", width=2)
sx.play(sx.Create(rose), sx.Create(box), duration=2.0)      # every outline grows from its start
sx.wait(0.5)
sx.Anim("create", 300, 160, fps=12).mp4()

# %% Uncreate
import numpy as np
from splinx import draw as sx

t = np.linspace(0, 2 * np.pi, 300)
spiral = lambda: sx.poly(np.c_[150 + 4 * t * 4 * np.cos(2 * t), 80 + 4 * t * 4 * np.sin(2 * t) * 0.8],
                         stroke="#3B5BDB", width=2)
sx.add(spiral)
sx.wait(0.4)
sx.play(sx.Uncreate(spiral), duration=1.8)                  # shrinks back to where it began
sx.wait(0.3)
sx.Anim("uncreate", 300, 160, fps=12).mp4()

# %% Grow
from splinx import draw as sx

dot = lambda: sx.circle(70, 80, 32, fill="#3B5BDB", stroke=None)
bar = lambda: sx.rect(140, 50, 120, 60, radius=6, fill="#E8862A", stroke=None)
sx.play(sx.Grow(dot), sx.Grow(bar, about="left"), duration=1.4)   # out of the centre / the left edge
sx.wait(0.6)
sx.Anim("grow", 300, 160, fps=12).mp4()

# %% GrowArrow
from splinx import draw as sx

arrow = lambda: sx.arrow((40, 120), (260, 40), col="#16143C", w=2, head=10)
sx.add(lambda: sx.circle(40, 120, 4, fill="#E8862A", stroke=None))
sx.play(sx.GrowArrow(arrow), duration=1.4)                  # grows out of its tail
sx.wait(0.6)
sx.Anim("growarrow", 300, 160, fps=12).mp4()

# %% SpinIn
from splinx import draw as sx

star = lambda: sx.star(150, 80, 50, fill="#3B5BDB", stroke=None)
sx.play(sx.SpinIn(star, angle=270), duration=1.5)
sx.wait(0.6)
sx.Anim("spinin", 300, 160, fps=12).mp4()

# %% Shrink
from splinx import draw as sx

sq = lambda: sx.rect(40, 40, 80, 80, radius=8, fill="#3B5BDB", stroke=None)
star = lambda: sx.star(220, 80, 42, fill="#E8862A", stroke=None)
sx.add(sq, star)
sx.wait(0.4)
sx.play(sx.Shrink(sq, about="bottom right"), sx.Shrink(star, angle=180), duration=1.4)
sx.wait(0.4)
sx.Anim("shrink", 300, 160, fps=12).mp4()

# %% Rotate
import numpy as np
from splinx import draw as sx


def wheel():
    sx.circle(90, 80, 50, fill=None, stroke="#16143C", width=2.5)
    for a in np.linspace(0, 2 * np.pi, 9)[:-1]:
        sx.line(90, 80, 90 + 50 * np.cos(a), 80 + 50 * np.sin(a), stroke="#16143C", width=1.2)
    sx.circle(140, 80, 6, fill="#E8862A", stroke=None)


sq = lambda: sx.rect(190, 50, 60, 60, fill="#DDEFFA", stroke="#3B5BDB", width=2)
sx.add(wheel, sq)
sx.play(sx.Rotate(wheel, 360, ease="linear"), sx.Rotate(sq, 90, about="bottom right"), duration=2.4)
sx.Anim("rotate", 300, 160, fps=12).mp4()

# %% Scale
from splinx import draw as sx

disc = lambda: sx.circle(100, 80, 24, fill="#3B5BDB", stroke=None)
sq = lambda: sx.rect(180, 50, 60, 60, fill="#DDEFFA", stroke="#E8862A", width=2)
sx.add(disc, sq)
sx.play(sx.Scale(disc, 2.0), sx.Scale(sq, 0.5, about="top left"), duration=1.4)
sx.play(sx.Scale(disc, 0.5), sx.Scale(sq, 2.0, about="top left"), duration=1.0)
sx.Anim("scale", 300, 160, fps=12).mp4()

# %% MoveTo
from splinx import draw as sx

a = lambda: sx.circle(50, 110, 16, fill="#3B5BDB", stroke=None)
b = lambda: sx.circle(50, 50, 16, fill="#E8862A", stroke=None)
sx.add(a, b)
sx.play(sx.MoveTo(a, (250, 110)), sx.MoveTo(b, (250, 50), arc=90), duration=1.6)   # straight / on an arc
sx.wait(0.4)
sx.Anim("moveto", 300, 160, fps=12).mp4()

# %% MoveAlongPath
import numpy as np
from splinx import draw as sx

t = np.linspace(0, 2 * np.pi, 200)
track = np.c_[150 + 110 * np.sin(t), 80 + 50 * np.sin(2 * t)]           # a figure of eight
sx.add(lambda: sx.poly(track, stroke="#C9CCDA", width=1.5))
car = lambda: sx.poly([(150 + 12, 80), (150 - 8, 80 - 7), (150 - 8, 80 + 7)], closed=True, fill="#3B5BDB",
                      stroke=None)
sx.add(car)
sx.play(sx.MoveAlongPath(car, track, rotate=True), duration=2.8, ease="linear")
sx.Anim("movealongpath", 300, 160, fps=12).mp4()

# %% Indicate
from splinx import draw as sx

eq = lambda: sx.tex(r"$F = m a$", 150, 85, 30, anchor="center")
sx.add(eq)
sx.wait(0.3)
sx.play(sx.Indicate(eq, scale=1.3, color="#E8862A"), duration=1.2)   # swells and tints, then goes back
sx.wait(0.4)
sx.Anim("indicate", 300, 160, fps=12).mp4()

# %% Circumscribe
from splinx import draw as sx

eq = lambda: sx.tex(r"$\nabla \cdot E = \rho / \varepsilon_0$", 150, 85, 22, anchor="center")
sx.add(eq)
sx.play(sx.Circumscribe(eq, color="#E8862A", pad=8), duration=1.2)
sx.play(sx.Circumscribe(eq, shape="circle", color="#3B5BDB", pad=6), duration=1.2)
sx.Anim("circumscribe", 300, 160, fps=12).mp4()

# %% Blink
from splinx import draw as sx

sx.add(lambda: sx.text("warning", 150, 125, 13, "#16143C", anchor="center"))
lamp = lambda: sx.circle(150, 65, 28, fill="#E8862A", stroke=None)
sx.add(lamp)
sx.play(sx.Blink(lamp, n=3), duration=2.0)
sx.wait(0.3)
sx.Anim("blink", 300, 160, fps=12).mp4()

# %% PassingFlash
import numpy as np
from splinx import draw as sx

t = np.linspace(0, 1, 200)
wave = lambda: sx.poly(np.c_[30 + 240 * t, 80 - 40 * np.sin(4 * np.pi * t)], stroke="#3B5BDB", width=2)
sx.add(wave)
sx.play(sx.PassingFlash(wave, color="#E8862A", width=5, length=0.2), duration=1.4)
sx.play(sx.PassingFlash(wave, color="#E8862A", width=5, length=0.2), duration=1.0)
sx.Anim("passingflash", 300, 160, fps=12).mp4()

# %% Wiggle
from splinx import draw as sx

bell = lambda: sx.rect(115, 45, 70, 70, radius=10, fill="#DDEFFA", stroke="#3B5BDB", width=2)
sx.add(bell)
sx.play(sx.Wiggle(bell, angle=12, n=5), duration=1.6)
sx.wait(0.4)
sx.Anim("wiggle", 300, 160, fps=12).mp4()

# %% Flash
from splinx import draw as sx

dot = lambda: sx.circle(150, 80, 10, fill="#E8862A", stroke=None)
sx.add(dot)
sx.play(sx.Flash(dot, n=12, radius=40, color="#3B5BDB"), duration=0.8)
sx.wait(0.3)
sx.play(sx.Flash((60, 80), n=8, radius=25), duration=0.8)   # or at a point
sx.Anim("flash", 300, 160, fps=12).mp4()

# %% Broadcast
from splinx import draw as sx

antenna = lambda: sx.circle(150, 80, 7, fill="#16143C", stroke=None)
sx.add(antenna)
sx.play(sx.Broadcast(antenna, radius=70, n=4), duration=2.4)
sx.Anim("broadcast", 300, 160, fps=12).mp4()

# %% FocusOn
from splinx import draw as sx

for i in range(5):
    sx.add(lambda i=i: sx.circle(50 + 50 * i, 80, 12, fill="#3B5BDB" if i != 3 else "#E8862A", stroke=None))
sx.wait(0.3)
sx.play(sx.FocusOn((200, 80), radius=160, opacity=40), duration=1.4)   # a spotlight closes in
sx.wait(0.4)
sx.Anim("focuson", 300, 160, fps=12).mp4()

# %% Wave
from splinx import draw as sx

word = lambda: sx.text("travelling wave", 150, 90, 26, "#16143C", anchor="center")
sx.add(word)
sx.play(sx.Wave(word, amplitude=10), duration=1.8)
sx.wait(0.3)
sx.Anim("wave", 300, 160, fps=12).mp4()

# %% Type
from splinx import draw as sx

line = lambda: sx.text("print('hello, world')", 30, 90, 16, "#16143C", font="Menlo")
sx.play(sx.Type(line), duration=2.2)                        # one character at a time behind a caret
sx.wait(0.5)
sx.Anim("type", 300, 160, fps=12).mp4()

# %% Swap
from splinx import draw as sx

a = lambda: sx.tex(r"$a$", 90, 85, 34, "#3B5BDB", anchor="center")
plus = lambda: sx.tex(r"$+$", 150, 85, 30, anchor="center")
b = lambda: sx.tex(r"$b$", 210, 85, 34, "#E8862A", anchor="center")
sx.add(a, plus, b)
sx.wait(0.3)
sx.play(sx.Swap(a, b), duration=1.4)                        # a + b = b + a
sx.wait(0.5)
sx.Anim("swap", 300, 160, fps=12).mp4()

# %% Cycle
from splinx import draw as sx

cols = ["#3B5BDB", "#E8862A", "#16143C", "#7A3EB1"]
pos = [(150, 30), (210, 80), (150, 130), (90, 80)]
dots = [lambda k=k: sx.circle(*pos[k], 14, fill=cols[k], stroke=None) for k in range(4)]
sx.add(*dots)
sx.play(sx.Cycle(*dots), duration=1.2)                      # each takes the next one's place
sx.play(sx.Cycle(*dots), duration=1.2)
sx.Anim("cycle", 300, 160, fps=12).mp4()

# %% CrossFade
from splinx import draw as sx

photo = lambda: sx.rect(90, 30, 120, 100, radius=12, fill="#3B5BDB", stroke=None)
word = lambda: sx.text("no morph", 150, 88, 20, "#E8862A", anchor="center", weight="semibold")
sx.add(photo)
sx.wait(0.4)
sx.play(sx.CrossFade(photo, word), duration=1.4)            # one fades out as the other fades in
sx.wait(0.6)
sx.Anim("crossfade", 300, 160, fps=12).mp4()

# %% Transform
from splinx import draw as sx

sq = lambda: sx.rect(110, 40, 80, 80, radius=4, fill="#3B5BDB", stroke=None)
disc = lambda: sx.circle(150, 80, 45, fill="#E8862A", stroke=None)
sx.add(sq)
sx.wait(0.3)
sx.play(sx.Transform(sq, disc), duration=1.4)               # the square's outline bends into the circle
sx.wait(0.6)
sx.Anim("transform", 300, 160, fps=12).mp4()

# %% TransformMatchingTex
from splinx import draw as sx

a = lambda: sx.tex(r"$2x + 3 = 7$", 150, 85, 28, anchor="center")
b = lambda: sx.tex(r"$2x = 7 - 3$", 150, 85, 28, anchor="center")
sx.add(a)
sx.wait(0.4)
sx.play(sx.TransformMatchingTex(a, b), duration=1.6)        # the 3 flies across, the rest glides
sx.wait(0.6)
sx.Anim("transformmatchingtex", 300, 160, fps=12).mp4()

# %% TransformMatchingShapes
from splinx import draw as sx


def row(order):
    def draw():
        for k, s in enumerate(order):
            x = 60 + 60 * k
            if s == "circle":
                sx.circle(x, 80, 16, fill="#3B5BDB", stroke=None)
            elif s == "square":
                sx.rect(x - 15, 65, 30, 30, fill="#E8862A", stroke=None)
            else:
                sx.star(x, 80, 18, fill="#7A3EB1", stroke=None)
    return draw


a, b = row(["circle", "square", "star", "circle"]), row(["star", "circle", "circle", "square"])
sx.add(a)
sx.wait(0.3)
sx.play(sx.TransformMatchingShapes(a, b), duration=1.6)     # each shape finds its twin
sx.wait(0.5)
sx.Anim("transformmatchingshapes", 300, 160, fps=12).mp4()

# %% Value
from splinx import draw as sx

x = sx.Value(40.0)                                          # a number drawings read
sx.add(lambda: sx.line(40, 100, 260, 100, stroke="#C9CCDA", width=2))
sx.add(lambda: sx.circle(x(), 100, 10, fill="#3B5BDB", stroke=None))
sx.add(lambda: sx.decimal(x(), 150, 50, 16, digits=0, prefix=r"$x = $", anchor="center"))
sx.play(x.to(260), duration=1.4)
sx.play(x.by(-120), duration=1.0)
sx.Anim("value", 300, 160, fps=12).mp4()

# %% ValueTracker
from splinx import draw as sx

p = sx.ValueTracker((60.0, 110.0))                          # the same as sx.Value; holds a point here
sx.add(lambda: sx.line(150, 30, *p(), stroke="#16143C", width=1.5))
sx.add(lambda: sx.circle(*p(), 9, fill="#E8862A", stroke=None))
sx.play(p.to((240, 110)), duration=1.2)
sx.play(p.to((150, 140)), duration=1.0)
sx.Anim("valuetracker", 300, 160, fps=12).mp4()

# %% ValueTo
from splinx import draw as sx
from splinx.anim import ValueTo

r = sx.Value(10.0)
sx.add(lambda: sx.circle(150, 80, r(), fill="#DDEFFA", stroke="#3B5BDB", width=2))
sx.play(ValueTo(r, 60, ease="out_bounce"), duration=1.4)   # what r.to(60, ease=...) makes
sx.play(ValueTo(r, -30, relative=True), duration=0.8)     # relative: by -30
sx.Anim("valueto", 300, 160, fps=12).mp4()

# %% decimal
from splinx import draw as sx

v = sx.Value(0.0)
sx.add(lambda: sx.decimal(v(), 150, 70, 26, digits=3, prefix=r"$\pi \approx $", anchor="center"))
sx.add(lambda: sx.rect(50, 100, 200 * v() / 3.14159, 12, fill="#3B5BDB", stroke=None))
sx.play(v.to(3.14159), duration=2.0)
sx.wait(0.5)
sx.Anim("decimal", 300, 160, fps=12).mp4()

# %% Animate
import numpy as np
from splinx import draw as sx


def gauge(u):                                               # any drawing as a function of progress u
    sx.arc(150, 120, 80, 0, 180, stroke="#C9CCDA", width=10, fill=None)
    if u > 0:
        sx.arc(150, 120, 80, 180 - 180 * u, 180, stroke="#3B5BDB", width=10, fill=None)
    sx.text(f"{100 * u:.0f} %", 150, 115, 20, "#16143C", anchor="center")


sx.play(sx.Animate(gauge), duration=2.0)
sx.wait(0.5)
sx.Anim("animate", 300, 160, fps=12).mp4()

# %% Animation
import numpy as np
from splinx import draw as sx
from splinx.anim import Animation


class Sweep(Animation):
    """A custom animation: a radar beam turning once (drawn only while it runs)."""

    def __init__(self, x, y, r):
        self.x, self.y, self.r = x, y, r

    def draw(self, u):
        a = 2 * np.pi * u
        sx.line(self.x, self.y, self.x + self.r * np.cos(a), self.y + self.r * np.sin(a), stroke="#E8862A", width=2)


sx.add(lambda: sx.circle(150, 80, 60, fill="#DDEFFA", stroke="#3B5BDB", width=1.5))
sx.play(Sweep(150, 80, 60), duration=2.4, ease="linear")
sx.Anim("animation", 300, 160, fps=12).mp4()

# %% Together
from splinx import draw as sx

dots = [lambda i=i: sx.circle(50 + 50 * i, 120, 12, fill="#3B5BDB", stroke=None) for i in range(5)]
sx.add(*dots)
sx.play(sx.Together(*[sx.MoveTo(d, by=(0, -70)) for d in dots], lag=0.3), duration=1.6)   # staggered, end together
sx.wait(0.4)
sx.Anim("together", 300, 160, fps=12).mp4()

# %% Lagged
from splinx import draw as sx

bars = [lambda i=i: sx.rect(30 + 42 * i, 130 - 15 * (i + 1), 30, 15 * (i + 1), fill="#3B5BDB", stroke=None)
        for i in range(6)]
sx.play(sx.Lagged(*[sx.Grow(b, about="bottom") for b in bars], lag=0.3), duration=2.0)   # a wave of growth
sx.wait(0.5)
sx.Anim("lagged", 300, 160, fps=12).mp4()

# %% Chain
from splinx import draw as sx

sq = lambda: sx.rect(30, 50, 50, 50, radius=6, fill="#3B5BDB", stroke=None)
sx.add(sq)
sx.play(sx.Chain(sx.MoveTo(sq, by=(170, 0)), sx.Rotate(sq, 90), sx.Scale(sq, 1.4), weights=[2, 1, 1]),
        duration=2.4)                                       # one after another inside one play
sx.Anim("chain", 300, 160, fps=12).mp4()

# %% ChangeSpeed
from splinx import draw as sx

x = sx.Value(30.0)
sx.add(lambda: sx.rect(130, 60, 40, 40, fill="#F6D58A", stroke=None))
sx.add(lambda: sx.text("slow zone", 150, 125, 11, "#6C6A8E", anchor="center"))
sx.add(lambda: sx.circle(x(), 80, 8, fill="#3B5BDB", stroke=None))
sx.play(sx.ChangeSpeed(x.to(270, ease="linear"), {0: 1, 0.4: 0.15, 0.6: 0.15, 1: 1}), duration=2.6, ease="linear")
sx.Anim("changespeed", 300, 160, fps=12).mp4()

# %% PlotLine
import numpy as np
from splinx import draw as sx

P = sx.Plot(40, 20, 240, 120, (0, 2 * np.pi), (-1.2, 1.2))
xs = np.linspace(0, 2 * np.pi, 200)
sx.add(lambda: P.frame(xt=[(0, "$0$"), (np.pi, r"$\pi$"), (2 * np.pi, r"$2\pi$")], yt=[(-1, "$-1$"), (1, "$1$")]))
sx.play(sx.PlotLine(P, xs, np.sin(xs), col="#3B5BDB", w=2), duration=1.4)
sx.play(sx.PlotLine(P, xs, np.cos(xs), col="#E8862A", w=2), duration=1.4)
sx.Anim("plotline", 300, 160, fps=12).mp4()

# %% PlotArea
import numpy as np
from splinx import draw as sx

P = sx.Plot(40, 20, 240, 120, (-3, 3), (0, 0.45))
xs = np.linspace(-3, 3, 200)
f = np.exp(-xs ** 2 / 2) / np.sqrt(2 * np.pi)
sx.add(lambda: P.frame(xt=[(-2, "$-2$"), (0, "$0$"), (2, "$2$")], yt=[]), lambda: P.line(xs, f, "#16143C", 1.6))
m = np.abs(xs) <= 1
sx.play(sx.PlotArea(P, xs[m], 0 * xs[m], f[m], col="#3B5BDB", op=40), duration=1.4)   # sweeps left to right
sx.wait(0.8)
sx.Anim("plotarea", 300, 160, fps=12).mp4()

# %% Riemann
import numpy as np
from splinx import draw as sx

P = sx.Plot(40, 20, 240, 120, (0, 2), (0, 4.4))
f = lambda x: x ** 2
xs = np.linspace(0, 2, 200)
sx.add(lambda: P.frame(xt=[(0, "$0$"), (1, "$1$"), (2, "$2$")], yt=[(4, "$4$")]),
       lambda: P.line(xs, f(xs), "#16143C", 1.6))
sx.play(sx.Riemann(P, f, 0, 2, ns=(2, 4, 8, 16), rule="left"), duration=2.8)   # rectangles split as n doubles
sx.Anim("riemann", 300, 160, fps=12).mp4()

# %% Warp
import numpy as np
from splinx import draw as sx


def grid():
    for x in np.linspace(60, 240, 7):
        sx.line(x, 20, x, 140, stroke="#3B5BDB", width=1)
    for y in np.linspace(20, 140, 5):
        sx.line(60, y, 240, y, stroke="#3B5BDB", width=1)


bend = lambda x, y: (x + 18 * np.sin((y - 20) / 40), y + 12 * np.sin((x - 60) / 30))   # in pt
sx.add(grid)
sx.play(sx.Warp(grid, bend), duration=2.0)
sx.wait(0.5)
sx.Anim("warp", 300, 160, fps=12).mp4()

# %% ApplyMatrix
import numpy as np
from splinx import draw as sx

P = sx.Plot(60, 10, 180, 140, (-3, 3), (-2.3, 2.3))
xs = np.linspace(-1, 1, 5)


def square():
    for v in xs:
        P.line([v, v], [-1, 1], "#3B5BDB", 1)
        P.line([-1, 1], [v, v], "#3B5BDB", 1)
    P.line([0, 1], [0, 0], "#E8862A", 2.5)
    P.line([0, 0], [0, 1], "#16143C", 2.5)


sx.add(lambda: P.line([-3, 3], [0, 0], "#C9CCDA", 0.8), lambda: P.line([0, 0], [-2.3, 2.3], "#C9CCDA", 0.8))
sx.add(square)
sx.play(sx.ApplyMatrix(square, [[1, 1], [0, 1]], P), duration=1.4)   # a shear about the origin
sx.wait(0.8)
sx.Anim("applymatrix", 300, 160, fps=12).mp4()

# %% ApplyComplex
import numpy as np
from splinx import draw as sx

P = sx.Plot(70, 10, 160, 140, (-2, 2), (-1.75, 1.75))
s = np.linspace(-1, 1, 60)


def grid():
    for v in np.linspace(-1, 1, 7):
        P.line(s, 0 * s + v, "#3B5BDB", 1)
        P.line(0 * s + v, s, "#E8862A", 1)


sx.add(grid)
sx.wait(0.3)
sx.play(sx.ApplyComplex(grid, lambda z: z ** 2 / 1.2, P), duration=2.0)   # straight lines become parabolas
sx.wait(0.6)
sx.Anim("applycomplex", 300, 160, fps=12).mp4()

# %% Homotopy
import numpy as np
from splinx import draw as sx

xs = np.linspace(30, 270, 120)
line = lambda: sx.poly(np.c_[xs, 0 * xs + 80], stroke="#3B5BDB", width=2.5)
h = lambda x, y, t: (x, y - 40 * t * np.sin((x - 30) / 240 * 3 * np.pi))   # the identity at t = 0
sx.add(line)
sx.play(sx.Homotopy(line, h), duration=2.0)
sx.wait(0.5)
sx.Anim("homotopy", 300, 160, fps=12).mp4()

# %% TracedPath
import numpy as np
from splinx import draw as sx

a = sx.Value(0.0)
tip = lambda: (150 + 50 * np.cos(a()) + 16 * np.cos(5 * a()), 80 + 50 * np.sin(a()) + 16 * np.sin(5 * a()))
sx.add(lambda: sx.circle(*tip(), 4, fill="#E8862A", stroke=None))
sx.play(a.to(2 * np.pi), sx.TracedPath(tip, color="#3B5BDB", width=1.6), duration=2.8, ease="linear")
sx.Anim("tracedpath", 300, 160, fps=12).mp4()

# %% CameraMove
from splinx import draw as sx

for i in range(5):
    sx.add(lambda i=i: sx.circle(40 + 55 * i, 80, 14, fill="#3B5BDB", stroke=None))
sx.add(lambda: sx.text("detail", 205, 84, 4, "#FFFFFF", anchor="center"))
sx.play(sx.CameraMove(center=(205, 80), zoom=4), duration=1.4)       # zoom in on the fourth dot
sx.play(sx.CameraMove(center="canvas", zoom=1), duration=1.0)
sx.Anim("cameramove", 300, 160, fps=12).mp4()

# %% camera
from splinx import draw as sx

sx.add(lambda: sx.rect(20, 20, 260, 120, radius=10, fill="#DDEFFA", stroke="#3B5BDB", width=1.5))
sx.add(lambda: sx.text("turn and zoom", 150, 86, 18, "#16143C", anchor="center"))
sx.camera(zoom=1.25, rotation=10, duration=1.2)              # a camera move as its own play
sx.camera(zoom=1.0, rotation=0, duration=1.0)
sx.Anim("camera", 300, 160, fps=12).mp4()

# %% view
import numpy as np
from splinx import draw as sx


def scene(t):                                               # a scene written as a function of t in [0, 1]
    with sx.view(center=(150, 80), zoom=1 + 1.5 * t, rotation=90 * t):
        for i in range(-3, 4):
            sx.line(150 + 30 * i, 20, 150 + 30 * i, 140, stroke="#C9CCDA", width=1)
            sx.line(60, 80 + 20 * i, 240, 80 + 20 * i, stroke="#C9CCDA", width=1)
        sx.rect(135, 65, 30, 30, fill="#3B5BDB", stroke=None)


sx.Anim("view", 300, 160, scene=scene, duration=2.4, fps=12).mp4()

# %% camera_matrix
import numpy as np
from splinx import draw as sx
from splinx.anim import camera_matrix

M = np.array(camera_matrix((100, 60), 2.0, 30, 300, 180))        # 2x3 affine: (100, 60) to the middle, 2x, 30 degrees
box = np.array([[80, 45], [120, 45], [120, 75], [80, 75]], float)
moved = box @ M[:, :2].T + M[:, 2]
with sx.doc("camera-matrix", 300, 180):
    sx.rect(0, 0, 300, 180, fill=None, stroke="#C9CCDA", width=1)
    sx.poly(box, closed=True, fill="#DDEFFA", stroke="#3B5BDB", width=1.5)
    sx.poly(moved, closed=True, fill=None, stroke="#E8862A", width=2)
    sx.circle(150, 90, 3, fill="#E8862A", stroke=None)
    sx.text("region", 100, 40, 10, "#3B5BDB", anchor="center")
    sx.text("as the camera shows it", 150, 172, 10, "#E8862A", anchor="center")

# %% Camera3D
from splinx import draw as sx


def figure(cam):
    S = sx.Scene3D(300, 160, camera=cam, box=((-2, 2), (-2, 2), (0, 1.6)), aspect=(1, 1, 0.5), fit="box")
    S.floor()
    S.sphere((-0.9, -0.6, 0.5), 0.5, color="#3B5BDB")
    S.cone((0.9, 0.6, 0.0), 0.5, 1.2, color="#E8862A")
    S.place()


sx.play(sx.Camera3D(figure, lambda u: sx.orbit(u * 0.5, az0=-60, el=28)), duration=2.5, ease="linear")
sx.Anim("camera3d", 300, 160, fps=12).mp4()

# %% inset
import numpy as np
from splinx import draw as sx

t = np.linspace(0, 2 * np.pi, 1200)
X, Y = 80 + 55 * np.cos(t) + 4 * np.cos(19 * t), 85 + 55 * np.sin(t) + 4 * np.sin(19 * t)
s = sx.Value(0.0)
sx.add(lambda: sx.poly(np.c_[X, Y], stroke="#3B5BDB", width=0.8))
k = lambda: int(1100 + s() * 1199) % 1200
sx.add(lambda: sx.circle(X[k()], Y[k()], 2, fill="#E8862A", stroke=None))
sx.inset((122, 72, 148, 98), (180, 25, 110, 110), color="#E8862A", fill="#FFFFFF")   # region -> window, redrawn live
sx.play(s.to(0.17), duration=2.6, ease="linear")
sx.Anim("inset", 300, 170, fps=12).mp4()

# %% slide
from splinx import draw as sx

a = lambda: sx.text("slide one", 150, 85, 22, "#16143C", anchor="center")
b = lambda: sx.text("slide two", 150, 85, 22, "#3B5BDB", anchor="center")
sx.slide("intro")                                           # a presentation stops at each slide's end
sx.play(sx.FadeIn(a, shift=(0, 10)), duration=0.8)
sx.slide("main")
sx.play(sx.FadeOut(a), sx.FadeIn(b, shift=(0, 10)), duration=0.8)
sx.wait(0.4)
anim = sx.Anim("slides", 300, 160, fps=12)
print([(s["label"], round(s["start"], 1), round(s["end"], 1)) for s in anim.slides])
anim.mp4()

# %% next_slide
from splinx import draw as sx

steps = [lambda k=k: sx.circle(60 + 90 * k, 80, 24, fill=["#DDEFFA", "#9FD3F5", "#3B5BDB"][k], stroke=None)
         for k in range(3)]
for k, s in enumerate(steps):
    sx.next_slide(f"step {k + 1}")                           # the same as sx.slide
    sx.play(sx.Grow(s), duration=0.7)
sx.Anim("next-slide", 300, 160, fps=12).mp4()

# %% ease
import numpy as np
from splinx import draw as sx

names = ["linear", "smooth", "out_bounce", "back", "running_start", "there_and_back"]
cols = ["#C9CCDA", "#3B5BDB", "#E8862A", "#7A3EB1", "#2E7D32", "#16143C"]
u = np.linspace(0, 1, 200)
with sx.doc("easings", 420, 210):
    for k, (n, c) in enumerate(zip(names, cols)):
        P = sx.Plot(14 + 136 * (k % 3), 12 + 100 * (k // 3), 112, 70, (0, 1), (-0.25, 1.15))
        P.line([0, 1], [0, 0], "#E5E3EC", 0.6)
        P.line([0, 1], [1, 1], "#E5E3EC", 0.6)
        f = sx.ease(n)                                      # u in [0, 1] -> eased progress
        P.line(u, [f(x) for x in u], c, 1.8)
        sx.text(n, 14 + 136 * (k % 3) + 56, 100 + 100 * (k // 3), 10, "#16143C", anchor="center", font="Menlo")

# %% squish
import numpy as np
from splinx import draw as sx

u = np.linspace(0, 1, 300)
f = sx.squish(sx.ease("smooth"), 0.3, 0.7)                  # runs only between 30 % and 70 % of the play
P = sx.Plot(50, 20, 260, 130, (0, 1), (-0.05, 1.05))
with sx.doc("squish", 340, 180):
    P.frame(xt=[(0, "$0$"), (0.3, "$0.3$"), (0.7, "$0.7$"), (1, "$1$")], yt=[(0, "$0$"), (1, "$1$")], xl="$u$")
    P.line(u, [sx.ease("smooth")(x) for x in u], "#C9CCDA", 1.4, dash=[3, 2])
    P.line(u, [f(x) for x in u], "#3B5BDB", 2)
    sx.text("smooth", 100, 120, 10, "#6C6A8E", bg="#FFFFFF")
    sx.text("squish(smooth, 0.3, 0.7)", 62, 50, 10, "#3B5BDB", bg="#FFFFFF")

# %% audio_duration
import wave
import numpy as np
from splinx import draw as sx

rate = 8000
t = np.arange(int(1.6 * rate)) / rate
sig = np.sin(2 * np.pi * 440 * t) * np.exp(-3 * (t % 0.4) / 0.4) * (t % 0.4 < 0.3)   # four short beeps
with wave.open("beeps.wav", "wb") as w:
    w.setnchannels(1), w.setsampwidth(2), w.setframerate(rate)
    w.writeframes((sig * 20000).astype("<i2").tobytes())
d = sx.audio_duration("beeps.wav")                          # seconds, read with ffprobe
with sx.doc("audio-duration", 320, 140):
    P = sx.Plot(20, 20, 280, 70, (0, d), (-1, 1))
    P.line(t[::4], sig[::4], "#3B5BDB", 0.6)
    sx.line(20, 110, 300, 110, stroke="#16143C", width=1)
    sx.tex(rf"$\mathrm{{audio\_duration}} = {d:.2f}\ \mathrm{{s}}$", 160, 130, 12, anchor="center")

# %% sound
import wave
import numpy as np
from splinx import draw as sx

rate = 22050
t = np.arange(int(0.25 * rate)) / rate
with wave.open("click.wav", "wb") as w:                     # a short tone, made here
    w.setnchannels(1), w.setsampwidth(2), w.setframerate(rate)
    w.writeframes((12000 * np.sin(2 * np.pi * 660 * t) * np.exp(-12 * t)).astype("<i2").tobytes())
balls = [lambda k=k: sx.circle(60 + 90 * k, 80, 22, fill=["#DDEFFA", "#9FD3F5", "#3B5BDB"][k], stroke=None)
         for k in range(3)]
for b in balls:
    sx.sound("click.wav")                                   # plays from this moment, mixed into the MP4
    sx.play(sx.Grow(b), duration=0.7)
sx.wait(0.4)
sx.Anim("sound", 300, 160, fps=12).mp4()

# %% voiceover
from splinx import draw as sx

circle = lambda: sx.circle(150, 70, 40, fill=None, stroke="#3B5BDB", width=3)
with sx.voiceover(text="A circle of radius r.") as d:      # spoken by the computer's voice; d: its length
    sx.play(sx.Create(circle), duration=d)
sx.Anim("voiceover", 300, 160, fps=12, captions=True).mp4()   # sound and the caption it speaks

# %% speak
from splinx import draw as sx

line = "Area is pi r squared."
path = sx.speak(line)                                       # an audio file of the line (cached)
d = sx.audio_duration(path)
words = lambda: sx.text(line, 150, 85, 18, "#16143C", anchor="center")
sx.sound(path)
sx.play(sx.Type(words, cursor=False), duration=d)           # typed in step with the voice
sx.wait(0.4)
sx.Anim("speak", 300, 160, fps=12).mp4()

# %% narrator
from splinx import draw as sx

line = "The derivative is the slope of the tangent."
rates = [120, 180, 260]
lengths = []
for r in rates:
    sx.narrator(rate=r)                                     # words a minute for every draft from now on
    lengths.append(sx.audio_duration(sx.speak(line)))
with sx.doc("narrator", 340, 150):
    sx.text("one line at three speaking rates", 20, 22, 12, "#16143C")
    unit = 230 / max(lengths)                               # the longest bar fills the width
    for k, (r, d) in enumerate(zip(rates, lengths)):
        y = 44 + 32 * k
        sx.text(f"{r} wpm", 70, y + 14, 10, "#6C6A8E", anchor="right")
        sx.rect(80, y, unit * d * 0.82, 20, radius=3, fill=["#9FD3F5", "#3B5BDB", "#16143C"][k], stroke=None)
        sx.text(f"{d:.1f} s", 86 + unit * d * 0.82, y + 14, 10, "#16143C")

# %% pronounce  [no picture]
from splinx import draw as sx

sx.pronounce("SDE", "S D E")                               # said letter by letter; captions keep "SDE"
sx.pronounce(r"v(\d+)", r"version \1", kind="regex")       # v2 → "version 2"
from splinx.anim import speech
from splinx.anim.lexicon import respell

print(respell("The SDE in v2.", speech.lexicon())[0])    # what sx.voiceover(text=…) has the voice say

# %% effect_sound
import subprocess
import numpy as np
from splinx import draw as sx

names = ["whoosh", "impact", "chime", "riser", "click", "tick"]
with sx.doc("effect-sounds", 420, 40 + 34 * len(names)):
    for k, name in enumerate(names):
        path = sx.effect_sound(name)                        # the built-in effect as a WAV (cached)
        raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "s16le", "-ac", "1", "-ar", "4000", "-"],
                             capture_output=True).stdout
        s = np.frombuffer(raw, "<i2") / 32768
        env = np.abs(s[: len(s) // 20 * 20]).reshape(-1, 20).max(1)    # 200 per second
        y = 30 + 34 * k
        sx.text(name, 70, y + 4, 10, "#62667E", anchor="right")
        xs = 80 + 120 * np.arange(len(env)) / 200            # 120 pt a second
        top = env / max(env.max(), 1e-9) * 12
        sx.poly(np.c_[np.r_[xs, xs[::-1]], np.r_[y - top, (y + top)[::-1]]], fill="#3B5BDB", stroke=None, closed=True)
        sx.text(f"{len(s) / 4000:.2f} s", 80 + 120 * len(s) / 4000 + 8, y + 4, 9, "#16143C")

# %% at_word
from splinx import draw as sx

circle = lambda: sx.circle(150, 80, 50, fill=None, stroke="#3B5BDB", width=3)
radius = lambda: sx.line(150, 80, 200, 80, stroke="#E8862A", width=3)
label = lambda: sx.tex("$r$", 175, 72, 16, "#E8862A", anchor="center")
with sx.voiceover(text="Take a circle, and draw its radius.") as d:
    sx.play(sx.Create(circle), duration=1.0)
    sx.at_word("radius")                                    # wait until the voice says "radius"
    sx.play(sx.Create(radius), sx.FadeIn(label), duration=0.6)
sx.wait(0.3)
sx.Anim("at-word", 300, 160, fps=12, captions=True).mp4()

# %% Spoken
from splinx import draw as sx

with sx.voiceover(text="The derivative is the slope of the tangent.") as d:   # d is a Spoken: a length in seconds
    at = d.word("slope")                                    # when "slope" starts, from the start of the line
with sx.doc("spoken", 460, 120):
    P = sx.Plot(20, 20, 420, 40, (0, float(d)), (0, 1))
    for k, w in enumerate(d.words):                         # [{"text", "start", "end"}]
        x0, x1 = float(P.X(w["start"])), float(P.X(w["end"]))
        sx.rect(x0, 30, x1 - x0, 24, fill="#9FD3F5" if w["text"] != "slope" else "#3B5BDB", stroke="#FFFFFF", width=1)
        sx.text(w["text"], (x0 + x1) / 2, 72 + 12 * (k % 2), 9, "#16143C", anchor="center")
    sx.line(float(P.X(at)), 22, float(P.X(at)), 56, stroke="#E8862A", width=1.5)
    sx.text(f'd.word("slope") = {at:.2f} s', float(P.X(at)) + 4, 18, 9, "#E8862A")
    sx.text(f"d = {float(d):.2f} s", 440, 108, 9, "#6C6A8E", anchor="right")
