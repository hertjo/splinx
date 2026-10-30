"""Number theory: primes and the spirals they make (Ulam's square spiral, Sacks's parabolic one, the polar spiral of
(p, p) in polar coordinates), modular times-table circles, the Riemann zeta function on the critical line and its
zeros, Gaussian primes and Euclid's algorithm as squares.

    p = sm.primes(10_000)                                # the primes up to 10 000 (a sieve)
    xy = sm.ulam(n); xy = sm.sacks(n); xy = sm.polar_spiral(p)   # positions to plot (y up)
    segs = sm.times_table(200, 2.0)                      # chords i → k·i mod N on the unit circle (k may be a float)
    w = sm.zeta(0.5 + 1j * t)                            # ζ(s) for complex arrays (Euler–Maclaurin)
    zs = sm.zeta_zeros(50)                               # the first imaginary parts t of zeros on the critical line
    sq = sm.euclid_squares(21, 13)                       # the squares Euclid's algorithm cuts from a 21 × 13 rectangle
"""
from __future__ import annotations

import math

import numpy as np

__all__ = ["primes", "is_prime", "ulam", "sacks", "polar_spiral", "times_table", "zeta", "riemann_siegel_theta",
           "hardy_z", "zeta_zeros", "gaussian_primes", "euclid_squares"]


# ---------------------------------------------------------------- primes
def primes(n: int) -> np.ndarray:
    """The primes up to ``n`` (inclusive), by a sieve of Eratosthenes on the odd numbers."""
    n = int(n)
    if n < 2:
        return np.zeros(0, int)
    sieve = np.ones(n // 2 + 1, bool)  # sieve[i]: 2i + 1 is prime
    sieve[0] = False
    for i in range(1, int(math.isqrt(n)) // 2 + 1):
        if sieve[i]:
            p = 2 * i + 1
            sieve[p * p // 2::p] = False
    odd = 2 * np.flatnonzero(sieve) + 1
    return np.r_[2, odd[odd <= n]]


def is_prime(n) -> np.ndarray | bool:
    """Whether ``n`` (an int or an array of ints) is prime."""
    a = np.asarray(n, int)
    top = int(a.max()) if a.size else 0
    table = np.zeros(max(top, 1) + 1, bool)
    table[primes(top)] = True
    out = table[np.clip(a, 0, None)] & (a >= 2)
    return bool(out) if np.ndim(n) == 0 else out


# ---------------------------------------------------------------- spirals
def ulam(n) -> np.ndarray:
    """Positions (x, y), y up, of the numbers 1 … n (or of the given numbers) on Ulam's square spiral: 1 at the
    origin, then right, up, left, down in growing rings. Primes gather on diagonals."""
    k = np.arange(1, int(n) + 1) if np.ndim(n) == 0 else np.asarray(n, int)
    m = k - 1
    r = np.ceil((np.sqrt(m + 1) - 1) / 2).astype(int)        # the ring
    side = 2 * r
    first = (2 * r - 1) ** 2                                  # the last number of the ring before, minus one
    off = m - first                                           # 0 … 8r - 1 along the ring
    x, y = np.zeros(k.shape, int), np.zeros(k.shape, int)
    s = np.where(side > 0, off // np.maximum(side, 1), 0)
    t = np.where(side > 0, off % np.maximum(side, 1), 0)
    for q, (xa, ya, dx, dy) in enumerate([(1, 0, 0, 1), (0, 1, -1, 0), (-1, 0, 0, -1), (0, -1, 1, 0)]):
        # side q of ring r starts at corner (r·cx, r·cy) and runs along (dx, dy)
        cx, cy = [(1, -1), (1, 1), (-1, 1), (-1, -1)][q]
        sel = (s == q) & (r > 0)
        x[sel] = r[sel] * cx + (t[sel] + 1) * dx
        y[sel] = r[sel] * cy + (t[sel] + 1) * dy
    return np.c_[x, y].astype(float)


def sacks(n) -> np.ndarray:
    """Positions (x, y) of the numbers 1 … n (or of the given numbers) on Sacks's spiral: k at radius √k and angle
    2π√k, so the squares line up on one ray and primes trace curves."""
    k = np.arange(1, int(n) + 1) if np.ndim(n) == 0 else np.asarray(n, float)
    r = np.sqrt(k)
    return np.c_[r * np.cos(2 * np.pi * r), r * np.sin(2 * np.pi * r)]


def polar_spiral(values) -> np.ndarray:
    """Positions (x, y) of each value v at radius v and angle v radians: for the primes, spiral arms close in and
    straighten into rays as the view widens (44 rays: 2π is close to 44/7)."""
    v = np.asarray(values, float)
    return np.c_[v * np.cos(v), v * np.sin(v)]


def times_table(N: int, k: float) -> np.ndarray:
    """The chords of the times table k modulo N on the unit circle: point i joined to point k·i (k may be a float:
    a continuous morph between tables). Returns (N, 2, 2) segments; k = 2 draws a cardioid, k = 3 a nephroid."""
    i = np.arange(int(N))
    a = 2 * np.pi * i / N + np.pi  # start on the left, as these are usually drawn
    b = 2 * np.pi * (k * i % N) / N + np.pi
    return np.stack([np.c_[np.cos(a), np.sin(a)], np.c_[np.cos(b), np.sin(b)]], 1)


# ---------------------------------------------------------------- the zeta function
_B2K = [1 / 6, -1 / 30, 1 / 42, -1 / 30, 5 / 66, -691 / 2730, 7 / 6, -3617 / 510, 43867 / 798, -174611 / 330,
        854513 / 138, -236364091 / 2730]


def zeta(s, terms: int | None = None) -> np.ndarray:
    """The Riemann zeta function at complex ``s`` (a number or an array), by Euler–Maclaurin summation: the first N
    terms, the integral tail and 12 Bernoulli corrections, N growing with |Im s|; ζ(1−s) by the functional equation
    for Re s < 0. Accurate to about 1e-10 for |Im s| up to a few hundred."""
    s = np.asarray(s, complex)
    scalar = s.ndim == 0
    s = np.atleast_1d(s)
    out = np.empty(s.shape, complex)
    left = s.real < 0
    if left.any():  # the functional equation: ζ(s) = 2^s π^(s−1) sin(πs/2) Γ(1−s) ζ(1−s)
        ss = s[left]
        out[left] = 2 ** ss * np.pi ** (ss - 1) * np.sin(np.pi * ss / 2) * _gamma(1 - ss) * zeta(1 - ss)
    right = ~left
    if right.any():
        ss = s[right]
        N = int(terms or max(20, int(np.abs(ss.imag).max() / (2 * np.pi)) + 20))
        n = np.arange(1, N, dtype=float)
        total = np.exp(-np.outer(ss, np.log(n))).sum(1)
        total += N ** (1 - ss) / (ss - 1) + 0.5 * N ** (-ss)
        rising = ss.copy()  # s (s+1) … (s+2k−2)
        fact = 2.0          # (2k)!
        for k, b in enumerate(_B2K, 1):
            if k > 1:
                rising = rising * (ss + 2 * k - 3) * (ss + 2 * k - 2)
                fact *= (2 * k - 1) * (2 * k)
            total += b / fact * rising * N ** (-ss - 2 * k + 1)
        out[right] = total
    return out[0] if scalar else out.reshape(np.shape(s))


def _gamma(z):
    """Γ(z) for complex arrays (Lanczos, g = 7)."""
    g, c = 7, [0.99999999999980993, 676.5203681218851, -1259.1392167224028, 771.32342877765313,
               -176.61502916214059, 12.507343278686905, -0.13857109526572012, 9.9843695780195716e-6,
               1.5056327351493116e-7]
    z = np.asarray(z, complex)
    small = z.real < 0.5
    zz = np.where(small, 1 - z, z) - 1
    x = c[0] + sum(c[i] / (zz + i) for i in range(1, g + 2))
    t = zz + g + 0.5
    val = np.sqrt(2 * np.pi) * t ** (zz + 0.5) * np.exp(-t) * x
    return np.where(small, np.pi / (np.sin(np.pi * z) * val), val)


def riemann_siegel_theta(t) -> np.ndarray:
    """θ(t) = arg Γ(1/4 + it/2) − (t/2) log π, by its asymptotic series (good for t ≳ 2)."""
    t = np.asarray(t, float)
    return t / 2 * np.log(t / (2 * np.pi)) - t / 2 - np.pi / 8 + 1 / (48 * t) + 7 / (5760 * t ** 3)


def hardy_z(t) -> np.ndarray:
    """Hardy's Z(t) = e^(iθ(t)) ζ(1/2 + it): real, and zero exactly where ζ is zero on the critical line."""
    t = np.asarray(t, float)
    return (np.exp(1j * riemann_siegel_theta(t)) * zeta(0.5 + 1j * t)).real


def zeta_zeros(n: int = 20, t_max: float | None = None) -> np.ndarray:
    """The imaginary parts of the first ``n`` zeros of ζ on the critical line (14.1347…, 21.0220…, …), from the sign
    changes of :func:`hardy_z` refined by bisection (to about 1e-9)."""
    if t_max is None:  # far enough that N(T) ≈ T/2π · log(T/2πe) + 7/8 counts n zeros, with room to spare
        t_max = 30.0
        while t_max / (2 * np.pi) * np.log(t_max / (2 * np.pi * np.e)) + 7 / 8 < n + 2:
            t_max *= 1.15
    t = np.arange(2.0, t_max, 0.02)
    z = hardy_z(t)
    idx = np.flatnonzero(np.sign(z[:-1]) * np.sign(z[1:]) < 0)
    out = []
    for i in idx[:n]:
        a, b = t[i], t[i + 1]
        fa = hardy_z(a)
        for _ in range(40):
            m = 0.5 * (a + b)
            fm = hardy_z(m)
            if np.sign(fm) == np.sign(fa):
                a, fa = m, fm
            else:
                b = m
        out.append(0.5 * (a + b))
    return np.array(out)


# ---------------------------------------------------------------- Gaussian primes, Euclid
def gaussian_primes(radius: float) -> np.ndarray:
    """The Gaussian primes a + bi with |a + bi| ≤ ``radius``, as (a, b) rows: a² + b² prime, or one of a, b zero and
    the other ±p with p a prime ≡ 3 (mod 4)."""
    R = int(np.floor(radius))
    a, b = np.meshgrid(np.arange(-R, R + 1), np.arange(-R, R + 1))
    a, b = a.ravel(), b.ravel()
    norm = a * a + b * b
    keep = norm <= radius * radius
    a, b, norm = a[keep], b[keep], norm[keep]
    axis = (a == 0) | (b == 0)
    m = np.abs(a + b)  # on an axis: the non-zero one
    ok = np.where(axis, is_prime(m) & (m % 4 == 3), is_prime(norm))
    return np.c_[a[ok], b[ok]]


def euclid_squares(a: int, b: int) -> list[tuple[float, float, float]]:
    """The squares (x, y, side) Euclid's algorithm cuts from an a × b rectangle (origin at a corner, y up): the
    largest squares first, then the leftover rectangle the same way, until it divides evenly (the last side is
    gcd(a, b))."""
    x0, y0, w, h = 0.0, 0.0, float(a), float(b)
    out = []
    while w > 1e-12 and h > 1e-12:
        if w >= h:
            n = int(w // h)
            out += [(x0 + i * h, y0, h) for i in range(n)]
            x0 += n * h
            w -= n * h
        else:
            n = int(h // w)
            out += [(x0, y0 + i * w, w) for i in range(n)]
            y0 += n * w
            h -= n * w
    return out
