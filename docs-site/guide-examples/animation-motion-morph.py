from splinx import draw as sx

square = lambda: sx.rect(150, 50, 100, 100, radius=4, fill="#3B5BDB", stroke=None)
disc = lambda: sx.circle(200, 100, 56, fill="#E8862A", stroke=None)
star = lambda: sx.star(200, 100, 64, n=5, inner=0.45, fill="#2E9E6B", stroke=None)

sx.add(square)
sx.wait(0.4)
sx.play(sx.Transform(square, disc), duration=1.2)      # outline, colour and size move together
sx.wait(0.4)
sx.play(sx.Transform(disc, star), duration=1.2)
sx.wait(0.6)
sx.Anim("animation-motion-morph", 400, 200, fps=24).mp4()
