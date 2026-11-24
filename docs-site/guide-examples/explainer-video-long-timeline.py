import math

from splinx import draw as sx

primes = [p for p in range(2, 100) if all(p % q for q in range(2, p))]   # the 25 primes below 100
x_of = lambda p: 16 + 3.2 * p + 14 * math.log(p)    # a prime's place on the x axis; 2, 3, 5, 7 get room

title = lambda: sx.text("Counting primes", 200, 100, 26, "#16143C", anchor="center")
dots = [lambda p=p: sx.circle(x_of(p), 176, 3, fill="#3B5BDB", stroke=None) for p in primes]

sx.slide("title")                                   # a scene: a label on the timeline and a stop in Present mode
sx.play(sx.FadeIn(title, shift=(0, 8)), duration=0.8, label="title in")
sx.wait(0.6, label="hold")
sx.slide("staircase")
sx.play(sx.FadeOut(title), duration=0.5, label="title out")
sx.play(*[sx.FadeIn(d) for d in dots], duration=0.6, label="primes")
# each prime p rises to its count pi(p): together the dots draw the prime-counting staircase
sx.play(*[sx.MoveTo(d, (x_of(p), 176 - 6 * k)) for k, (d, p) in enumerate(zip(dots, primes), 1)], duration=1.6,
        label="climb")
sx.wait(0.6, label="hold")

anim = sx.Anim("explainer-video-long-timeline", 400, 200, fps=24)
for s in anim.scene.segments:                       # what the app's timeline shows under its scrubber
    print(f"{s['start']:5.2f}–{s['end']:5.2f} s  {s['label']}")
anim.mp4()
