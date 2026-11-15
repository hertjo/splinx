# Examples for splinx.math.number. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% primes
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
p = sm.primes(10_000)                  # a sieve
with sx.doc("math-number-primes", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(40, 20, 420, 210, (0, 10_000), (0, 1300))
    n = np.arange(2, 10_001)
    P.line(p, np.arange(1, len(p) + 1), col=t.sky, w=1.6)             # π(x)
    P.line(n, n / np.log(n), col=t.violet, w=1.0, dash=[4, 3])         # x / ln x
    sx.tex(r"$\pi(x)$", P.X(7600), P.Y(1080), 11, t.sky)
    sx.tex(r"$x/\ln x$", P.X(8200), P.Y(780), 11, t.violet)
    sx.text(f"{len(p)} primes up to 10 000", 40, 254, 10, t.soft)

# %% is_prime
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
n = np.arange(1, 201)
mask = sm.is_prime(n)
with sx.doc("math-number-is_prime", 480, 270):
    sx.background(t.bg)
    for k, (v, pr) in enumerate(zip(n, mask)):      # 1 … 200, primes lit
        x, y = 30 + 21 * (k % 20), 26 + 23 * (k // 20)
        sx.rect(x, y, 19, 19, radius=3, fill=t.sky if pr else t.panel)
        sx.text(str(v), x + 9.5, y + 13, 7.5, t.bg if pr else t.soft, anchor="center")

# %% ulam
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
N = 101 ** 2
xy = sm.ulam(N)
pr = sm.is_prime(np.arange(1, N + 1))
with sx.doc("math-number-ulam", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(110, 5, 260, 260, (-51, 51), (-51, 51))
    P.dots(xy[pr, 0], xy[pr, 1], r=0.9, col=t.sky)     # primes gather on diagonals
    sx.text(f"1 … {N:,}", 20, 30, 11, t.soft)

# %% sacks
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
N = 8000
xy = sm.sacks(N)
pr = sm.is_prime(np.arange(1, N + 1))
with sx.doc("math-number-sacks", 480, 270):
    sx.background(t.bg)
    r = np.sqrt(N)
    P = sx.Plot(110, 5, 260, 260, (-r, r), (-r, r))
    P.dots(xy[:, 0], xy[:, 1], r=0.5, col=t.ghost)
    P.dots(xy[pr, 0], xy[pr, 1], r=0.9, col=t.sky)      # the primes trace curves

# %% polar_spiral
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-number-polar_spiral", 480, 270):
    sx.background(t.bg)
    for k, n in enumerate((1000, 60_000)):
        xy = sm.polar_spiral(sm.primes(n))      # each prime p at radius p, angle p
        P = sx.Plot(20 + 240 * k, 15, 200, 200, (-n, n), (-n, n))
        P.dots(xy[:, 0], xy[:, 1], r=0.7 if k else 1.2, col=t.sky)
        sx.text(f"primes up to {n:,}", P.x0 + 100, 250, 10, t.soft, anchor="center")

# %% times_table
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-number-times_table", 480, 270):
    sx.background(t.bg)
    for k, mult in enumerate((2, 3, 34)):
        segs = sm.times_table(200, mult)       # chords i → k·i mod 200 on the unit circle
        P = sx.Plot(15 + 155 * k, 30, 140, 140, (-1.05, 1.05), (-1.05, 1.05))
        sx.multi([[(P.X(a[0]), P.Y(a[1])), (P.X(b[0]), P.Y(b[1]))] for a, b in segs], stroke=t.sky, width=0.3)
        sx.text(f"× {mult} mod 200", P.x0 + 70, 200, 10, t.soft, anchor="center")

# %% zeta
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
tt = np.linspace(0, 40, 1600)
w = sm.zeta(0.5 + 1j * tt)                 # ζ on the critical line: it loops through 0 at each zero
with sx.doc("math-number-zeta", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(110, 10, 260, 250, (-1.6, 3.6), (-2.5, 2.5))
    sx.multi([[(P.X(-1.6), P.Y(0)), (P.X(3.6), P.Y(0))], [(P.X(0), P.Y(-2.5)), (P.X(0), P.Y(2.5))]], stroke=t.major, width=0.8)
    P.line(w.real, w.imag, col=t.sky, w=1.0)
    sx.dot(P.X(0), P.Y(0), 2.5, col=t.lilac)
    sx.tex(r"$\zeta(\tfrac12 + it),\ 0 \le t \le 40$", 14, 30, 11, t.ink)

# %% riemann_siegel_theta
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
tt = np.linspace(2, 60, 500)
th = sm.riemann_siegel_theta(tt)
with sx.doc("math-number-riemann_siegel_theta", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(40, 20, 420, 210, (0, 60), (-4, 40))
    sx.line(P.X(0), P.Y(0), P.X(60), P.Y(0), stroke=t.major, width=0.8)
    P.line(tt, th, col=t.sky, w=1.6)
    sx.tex(r"$\theta(t) = \arg\Gamma(\tfrac14 + \tfrac{it}{2}) - \tfrac{t}{2}\log\pi$", 50, 40, 11, t.ink)
    sx.text("θ(60) = %.4f" % th[-1], 400, 250, 10, t.soft, anchor="right")

# %% hardy_z
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
tt = np.linspace(3, 50, 1500)    # the θ series behind it is asymptotic: start past t ≈ 2
Z = sm.hardy_z(tt)                        # real; zero exactly at the zeros of ζ on the critical line
with sx.doc("math-number-hardy_z", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(30, 20, 430, 210, (0, 50), (-4, 4))
    sx.line(P.X(0), P.Y(0), P.X(50), P.Y(0), stroke=t.major, width=0.8)
    P.line(tt, np.clip(Z, -4, 4), col=t.sky, w=1.4)
    sx.tex(r"$Z(t)$", 40, 40, 12, t.ink)

# %% zeta_zeros
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
z = sm.zeta_zeros(10)                      # 14.1347…, 21.0220…, …
with sx.doc("math-number-zeta_zeros", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(30, 30, 430, 140, (0, 52), (-4, 4))
    tt = np.linspace(3, 52, 1200)
    sx.line(P.X(0), P.Y(0), P.X(52), P.Y(0), stroke=t.major, width=0.8)
    P.line(tt, np.clip(sm.hardy_z(tt), -4, 4), col=t.violet, w=1.0)
    for k, g in enumerate(z):
        sx.dot(P.X(g), P.Y(0), 3, col=t.sky)
        sx.text(f"{g:.4f}", 30 + 86 * (k % 5), 205 + 20 * (k // 5), 10, t.lilac)
    sx.text("the first ten zeros on the critical line", 30, 20, 10, t.soft)

# %% gaussian_primes
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
g = sm.gaussian_primes(30)                # (a, b) with a + bi prime in Z[i]
with sx.doc("math-number-gaussian_primes", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(110, 5, 260, 260, (-31, 31), (-31, 31))
    sx.multi([[(P.X(-31), P.Y(0)), (P.X(31), P.Y(0))], [(P.X(0), P.Y(-31)), (P.X(0), P.Y(31))]], stroke=t.major, width=0.6)
    for a, b in g:
        s = 260 / 62 * 0.8
        sx.rect(P.X(a) - s / 2, P.Y(b) - s / 2, s, s, fill=t.sky)
    sx.text(f"{len(g)} Gaussian primes, |z| ≤ 30", 20, 30, 10, t.soft)

# %% euclid_squares
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
a, b = 34, 21
sq = sm.euclid_squares(a, b)              # gcd(34, 21) = 1: the Fibonacci squares
with sx.doc("math-number-euclid_squares", 480, 270):
    sx.background(t.bg)
    s = 7.0
    x0, y0 = 120, 20 + b * s                  # y up: flip to page coordinates
    cols = [t.sky, t.violet, t.lilac, t.deep]
    for k, (x, y, side) in enumerate(sq):
        sx.rect(x0 + x * s, y0 - (y + side) * s, side * s, side * s, fill=cols[k % 4], stroke=t.bg, width=1)
        if side * s > 14:
            sx.text(f"{side:g}", x0 + (x + side / 2) * s, y0 - (y + side / 2) * s + 4, 10, t.bg, anchor="center")
    sx.text(f"{a} × {b}: squares of side " + ", ".join(f"{q[2]:g}" for q in sq), 240, 190, 10, t.soft, anchor="center")
