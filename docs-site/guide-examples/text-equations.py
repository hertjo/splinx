from splinx import draw as sx

with sx.doc("text-equations", 360, 150):
    s = sx.session()
    s.queue("equation.preamble", font="libertinus")       # one equation font for the document
    s.queue("text.create", x=20, y=30, text="Schrödinger equation", size=10, color="#6B7080")
    s.queue("equation.create", x=20, y=66, size=18,
            latex=r"$i\hbar\,\frac{\partial\psi}{\partial t} = \hat H\psi$")
    s.queue("text.create", x=20, y=104, text="Gaussian", size=10, color="#6B7080")
    s.queue("equation.create", x=20, y=134, size=14, color="#1F3A93",
            latex=r"$p(x) = \frac{1}{\sigma\sqrt{2\pi}}\, e^{-(x-\mu)^2 / 2\sigma^2}$")
