//! Complex numbers and the functions of f(z): the elementary functions on their principal branches (as numpy has
//! them), Γ by Lanczos' formula and ζ by Euler–Maclaurin summation (both as `splinx.math.number` computes them, so the
//! native pictures match the Python figures).
//!
//! Branch conventions: `ln z = ln|z| + i arg z` with `-π < arg z ≤ π` (cut on the negative reals, the upper side
//! continuous); `sqrt` and non-integer powers follow from it (`a^b = exp(b ln a)`); integer powers are products.

use std::f64::consts::PI;
use std::ops::{Add, Div, Mul, Neg, Sub};

/// A complex number.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

/// The complex number `re + i im`.
pub const fn c(re: f64, im: f64) -> C {
    C { re, im }
}

impl C {
    pub const ZERO: C = c(0.0, 0.0);
    pub const ONE: C = c(1.0, 0.0);
    pub const I: C = c(0.0, 1.0);

    /// A real number.
    pub const fn real(re: f64) -> C {
        c(re, 0.0)
    }

    /// The modulus |z|.
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    /// The argument, in `(-π, π]`.
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    pub fn conj(self) -> C {
        c(self.re, -self.im)
    }

    /// Both parts finite.
    pub fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    /// `r e^{iθ}`.
    pub fn polar(r: f64, theta: f64) -> C {
        c(r * theta.cos(), r * theta.sin())
    }

    pub fn exp(self) -> C {
        let r = self.re.exp();
        // exp of a real number stays real (no 0 · inf from sin 0 · e^709)
        if self.im == 0.0 {
            return c(r, 0.0);
        }
        c(r * self.im.cos(), r * self.im.sin())
    }

    /// The principal natural logarithm (cut on the negative reals; `ln 0 = -inf`).
    pub fn ln(self) -> C {
        c(self.abs().ln(), self.arg())
    }

    /// The principal square root (cut on the negative reals, as numpy).
    pub fn sqrt(self) -> C {
        if self.re == 0.0 && self.im == 0.0 {
            return c(0.0, self.im);
        }
        if !self.is_finite() {
            return (self.ln() * 0.5).exp();
        }
        let t = ((self.re.abs() + self.abs()) * 0.5).sqrt();
        if self.re >= 0.0 { c(t, self.im / (2.0 * t)) } else { c(self.im.abs() / (2.0 * t), t.copysign(self.im)) }
    }

    /// `self^n` by repeated squaring (exact for small n; `z^0 = 1`, also at 0).
    pub fn powi(self, n: i32) -> C {
        let mut base = if n < 0 { C::ONE / self } else { self };
        let mut k = n.unsigned_abs();
        let mut acc = C::ONE;
        while k > 0 {
            if k & 1 == 1 {
                acc = acc * base;
            }
            k >>= 1;
            if k > 0 {
                base = base * base;
            }
        }
        acc
    }

    /// `self^w` on the principal branch; whole real exponents (up to 64) as products, `0^w` 0 for `Re w > 0`.
    pub fn pow(self, w: C) -> C {
        if w.im == 0.0 && w.re.fract() == 0.0 && w.re.abs() <= 64.0 {
            return self.powi(w.re as i32);
        }
        if self.re == 0.0 && self.im == 0.0 {
            return if w.re > 0.0 { C::ZERO } else { c(f64::INFINITY, 0.0) };
        }
        (w * self.ln()).exp()
    }

    pub fn sin(self) -> C {
        c(self.re.sin() * self.im.cosh(), self.re.cos() * self.im.sinh())
    }

    pub fn cos(self) -> C {
        c(self.re.cos() * self.im.cosh(), -self.re.sin() * self.im.sinh())
    }

    /// tan z, written so a large imaginary part tends to ±i instead of overflowing.
    pub fn tan(self) -> C {
        let (x2, y2) = (2.0 * self.re, 2.0 * self.im);
        if y2.abs() > 700.0 {
            return c(0.0, 1f64.copysign(y2));
        }
        let d = x2.cos() + y2.cosh();
        c(x2.sin() / d, y2.sinh() / d)
    }

    pub fn sinh(self) -> C {
        c(self.re.sinh() * self.im.cos(), self.re.cosh() * self.im.sin())
    }

    pub fn cosh(self) -> C {
        c(self.re.cosh() * self.im.cos(), self.re.sinh() * self.im.sin())
    }

    /// tanh z = −i tan(iz).
    pub fn tanh(self) -> C {
        let t = c(-self.im, self.re).tan();
        c(t.im, -t.re)
    }

    /// The principal arcsine, `−i ln(iz + √(1 − z²))` (cuts on the reals outside [−1, 1]).
    pub fn asin(self) -> C {
        let w = (C::I * self + (C::ONE - self * self).sqrt()).ln();
        c(w.im, -w.re)
    }

    /// The principal arccosine, `π/2 − asin z`.
    pub fn acos(self) -> C {
        C::real(PI / 2.0) - self.asin()
    }

    /// The principal arctangent, `(i/2) ln((i + z)/(i − z))` (cuts on the imaginary axis beyond ±i).
    pub fn atan(self) -> C {
        let w = ((C::I + self) / (C::I - self)).ln();
        c(-0.5 * w.im, 0.5 * w.re)
    }

    /// Γ(z) by Lanczos' formula (g = 7, nine terms; for Re z < 1/2 the reflection Γ(z) Γ(1 − z) = π / sin πz).
    /// Poles at 0, −1, −2, … are infinite.
    pub fn gamma(self) -> C {
        const G: f64 = 7.0;
        const K: [f64; 9] = [
            0.999_999_999_999_809_9,
            676.520_368_121_885_1,
            -1_259.139_216_722_402_8,
            771.323_428_777_653_1,
            -176.615_029_162_140_6,
            12.507_343_278_686_905,
            -0.138_571_095_265_720_12,
            9.984_369_578_019_572e-6,
            1.505_632_735_149_311_6e-7,
        ];
        if self.im == 0.0 && self.re <= 0.0 && self.re.fract() == 0.0 {
            return c(f64::INFINITY, 0.0);
        }
        let small = self.re < 0.5;
        let zz = if small { C::ONE - self } else { self } - C::ONE;
        let mut x = C::real(K[0]);
        for (i, k) in K.iter().enumerate().skip(1) {
            x = x + C::real(*k) / (zz + C::real(i as f64));
        }
        let t = zz + C::real(G + 0.5);
        let val = C::real((2.0 * PI).sqrt()) * t.pow(zz + C::real(0.5)) * (-t).exp() * x;
        if small { C::real(PI) / ((C::real(PI) * self).sin() * val) } else { val }
    }

    /// The Riemann zeta function: Euler–Maclaurin summation (N terms growing with |Im s|, the integral tail and 12
    /// Bernoulli corrections) for Re s ≥ 0, the functional equation ζ(s) = 2^s π^{s−1} sin(πs/2) Γ(1−s) ζ(1−s) for
    /// Re s < 0. About 1e−10 for |Im s| up to a few hundred; the pole at 1 is infinite.
    pub fn zeta(self) -> C {
        if self.re < 0.0 {
            let one_minus = C::ONE - self;
            return C::real(2.0).pow(self) * C::real(PI).pow(self - C::ONE) * (C::real(PI / 2.0) * self).sin() * one_minus.gamma() * one_minus.zeta();
        }
        if self == C::ONE {
            return c(f64::INFINITY, 0.0);
        }
        zeta_right(self)
    }
}

/// B_{2k}, k = 1…12.
const B2K: [f64; 12] = [
    1.0 / 6.0,
    -1.0 / 30.0,
    1.0 / 42.0,
    -1.0 / 30.0,
    5.0 / 66.0,
    -691.0 / 2730.0,
    7.0 / 6.0,
    -3617.0 / 510.0,
    43867.0 / 798.0,
    -174_611.0 / 330.0,
    854_513.0 / 138.0,
    -236_364_091.0 / 2730.0,
];

/// The most terms ζ sums (|Im s| ≈ 12 000); beyond, it is less accurate rather than slower.
pub const ZETA_MAX_TERMS: usize = 2000;

/// The number of terms ζ sums at s (as `number.zeta`).
pub fn zeta_terms(s: C) -> usize {
    let n = (s.im.abs() / (2.0 * PI)).min(1e6) as usize + 20;
    n.clamp(20, ZETA_MAX_TERMS)
}

fn zeta_right(s: C) -> C {
    let n = zeta_terms(s);
    let mut total = C::ZERO;
    for k in 1..n {
        total = total + (-s * (k as f64).ln()).exp();
    }
    let nn = n as f64;
    let ln_n = nn.ln();
    let n_pow = |w: C| (w * ln_n).exp();
    total = total + n_pow(C::ONE - s) / (s - C::ONE) + n_pow(-s) * 0.5;
    let mut rising = s;
    let mut fact = 2.0;
    for (k, b) in B2K.iter().enumerate() {
        let k = k as f64 + 1.0;
        if k > 1.0 {
            rising = rising * (s + C::real(2.0 * k - 3.0)) * (s + C::real(2.0 * k - 2.0));
            fact *= (2.0 * k - 1.0) * (2.0 * k);
        }
        total = total + rising * (b / fact) * n_pow(-s - C::real(2.0 * k - 1.0));
    }
    total
}

/// The Möbius map (a z + b)/(c z + d).
pub fn mobius(z: C, a: C, b: C, cc: C, d: C) -> C {
    (a * z + b) / (cc * z + d)
}

impl Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        c(self.re + o.re, self.im + o.im)
    }
}

impl Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        c(self.re - o.re, self.im - o.im)
    }
}

impl Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        c(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}

impl Mul<f64> for C {
    type Output = C;
    fn mul(self, k: f64) -> C {
        c(self.re * k, self.im * k)
    }
}

impl Div for C {
    type Output = C;
    /// Smith's division (no overflow for large parts); dividing by 0 gives an infinite value (a pole, not NaN)
    /// unless the numerator is 0 too.
    fn div(self, o: C) -> C {
        if o.re == 0.0 && o.im == 0.0 {
            if self.re == 0.0 && self.im == 0.0 {
                return c(f64::NAN, f64::NAN);
            }
            return c(f64::INFINITY, 0.0);
        }
        if o.re.abs() >= o.im.abs() {
            let r = o.im / o.re;
            let d = o.re + o.im * r;
            c((self.re + self.im * r) / d, (self.im - self.re * r) / d)
        } else {
            let r = o.re / o.im;
            let d = o.re * r + o.im;
            c((self.re * r + self.im) / d, (self.im * r - self.re) / d)
        }
    }
}

impl Neg for C {
    type Output = C;
    fn neg(self) -> C {
        c(-self.re, -self.im)
    }
}
