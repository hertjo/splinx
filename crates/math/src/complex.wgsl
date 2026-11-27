// Complex numbers as vec2<f32> (x real, y imaginary): the functions of splinx_math::complex in single precision,
// on the same principal branches (log and sqrt cut on the negative reals).

const C_PI: f32 = 3.14159265358979;
// "infinite": WGSL constants can't be inf, so the largest float stands for it (|w| above 1e37 counts as gone)
const C_INF: f32 = 3.0e38;

fn c_mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

fn c_div(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    if (b.x == 0.0 && b.y == 0.0) {
        if (a.x == 0.0 && a.y == 0.0) {
            return vec2<f32>(C_INF, C_INF);
        }
        return vec2<f32>(C_INF, 0.0);
    }
    if (abs(b.x) >= abs(b.y)) {
        let r = b.y / b.x;
        let d = b.x + b.y * r;
        return vec2<f32>((a.x + a.y * r) / d, (a.y - a.x * r) / d);
    }
    let r = b.x / b.y;
    let d = b.x * r + b.y;
    return vec2<f32>((a.x * r + a.y) / d, (a.y * r - a.x) / d);
}

fn c_exp(z: vec2<f32>) -> vec2<f32> {
    let r = exp(z.x);
    if (z.y == 0.0) {
        return vec2<f32>(r, 0.0);
    }
    return vec2<f32>(r * cos(z.y), r * sin(z.y));
}

fn c_ln(z: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(log(length(z)), atan2(z.y, z.x));
}

fn c_sqrt(z: vec2<f32>) -> vec2<f32> {
    if (z.x == 0.0 && z.y == 0.0) {
        return vec2<f32>(0.0, z.y);
    }
    let t = sqrt((abs(z.x) + length(z)) * 0.5);
    if (z.x >= 0.0) {
        return vec2<f32>(t, z.y / (2.0 * t));
    }
    return vec2<f32>(abs(z.y) / (2.0 * t), select(-t, t, z.y >= 0.0));
}

fn c_powi(z: vec2<f32>, n: i32) -> vec2<f32> {
    var base = z;
    if (n < 0) {
        base = c_div(vec2<f32>(1.0, 0.0), z);
    }
    var k = u32(abs(n));
    var acc = vec2<f32>(1.0, 0.0);
    loop {
        if (k == 0u) {
            break;
        }
        if ((k & 1u) == 1u) {
            acc = c_mul(acc, base);
        }
        k = k >> 1u;
        if (k > 0u) {
            base = c_mul(base, base);
        }
    }
    return acc;
}

fn c_pow(a: vec2<f32>, w: vec2<f32>) -> vec2<f32> {
    if (w.y == 0.0 && fract(w.x) == 0.0 && abs(w.x) <= 64.0) {
        return c_powi(a, i32(w.x));
    }
    if (a.x == 0.0 && a.y == 0.0) {
        return select(vec2<f32>(C_INF, 0.0), vec2<f32>(0.0, 0.0), w.x > 0.0);
    }
    return c_exp(c_mul(w, c_ln(a)));
}

fn c_sin(z: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(sin(z.x) * cosh(z.y), cos(z.x) * sinh(z.y));
}

fn c_cos(z: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(cos(z.x) * cosh(z.y), -sin(z.x) * sinh(z.y));
}

fn c_tan(z: vec2<f32>) -> vec2<f32> {
    let x2 = 2.0 * z.x;
    let y2 = 2.0 * z.y;
    if (abs(y2) > 80.0) {
        return vec2<f32>(0.0, sign(y2));
    }
    let d = cos(x2) + cosh(y2);
    return vec2<f32>(sin(x2) / d, sinh(y2) / d);
}

fn c_sinh(z: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(sinh(z.x) * cos(z.y), cosh(z.x) * sin(z.y));
}

fn c_cosh(z: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(cosh(z.x) * cos(z.y), sinh(z.x) * sin(z.y));
}

fn c_tanh(z: vec2<f32>) -> vec2<f32> {
    let t = c_tan(vec2<f32>(-z.y, z.x));
    return vec2<f32>(t.y, -t.x);
}

fn c_asin(z: vec2<f32>) -> vec2<f32> {
    let w = c_ln(vec2<f32>(-z.y, z.x) + c_sqrt(vec2<f32>(1.0, 0.0) - c_mul(z, z)));
    return vec2<f32>(w.y, -w.x);
}

fn c_acos(z: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(C_PI * 0.5, 0.0) - c_asin(z);
}

fn c_atan(z: vec2<f32>) -> vec2<f32> {
    let i = vec2<f32>(0.0, 1.0);
    let w = c_ln(c_div(i + z, i - z));
    return vec2<f32>(-0.5 * w.y, 0.5 * w.x);
}

fn c_gamma(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0 && z.x <= 0.0 && fract(z.x) == 0.0) {
        return vec2<f32>(C_INF, 0.0);
    }
    var k = array<f32, 9>(0.99999999999980993, 676.5203681218851, -1259.1392167224028, 771.32342877765313,
        -176.61502916214059, 12.507343278686905, -0.13857109526572012, 9.9843695780195716e-6, 1.5056327351493116e-7);
    let small = z.x < 0.5;
    var zz = z - vec2<f32>(1.0, 0.0);
    if (small) {
        zz = vec2<f32>(1.0, 0.0) - z - vec2<f32>(1.0, 0.0);
    }
    var x = vec2<f32>(k[0], 0.0);
    for (var i = 1; i < 9; i++) {
        x = x + c_div(vec2<f32>(k[i], 0.0), zz + vec2<f32>(f32(i), 0.0));
    }
    let t = zz + vec2<f32>(7.5, 0.0);
    let val = c_mul(c_mul(vec2<f32>(sqrt(2.0 * C_PI), 0.0), c_pow(t, zz + vec2<f32>(0.5, 0.0))), c_mul(c_exp(-t), x));
    if (small) {
        return c_div(vec2<f32>(C_PI, 0.0), c_mul(c_sin(C_PI * z), val));
    }
    return val;
}

fn c_zeta_right(s: vec2<f32>) -> vec2<f32> {
    if (s.x == 1.0 && s.y == 0.0) {
        return vec2<f32>(C_INF, 0.0);
    }
    var b2k = array<f32, 12>(1.0 / 6.0, -1.0 / 30.0, 1.0 / 42.0, -1.0 / 30.0, 5.0 / 66.0, -691.0 / 2730.0, 7.0 / 6.0,
        -3617.0 / 510.0, 43867.0 / 798.0, -174611.0 / 330.0, 854513.0 / 138.0, -236364091.0 / 2730.0);
    let n = clamp(i32(min(abs(s.y) / (2.0 * C_PI), 1.0e6)) + 20, 20, 2000);
    var total = vec2<f32>(0.0, 0.0);
    for (var k = 1; k < n; k++) {
        total = total + c_exp(-s * log(f32(k)));
    }
    let ln_n = log(f32(n));
    total = total + c_div(c_exp((vec2<f32>(1.0, 0.0) - s) * ln_n), s - vec2<f32>(1.0, 0.0)) + 0.5 * c_exp(-s * ln_n);
    var rising = s;
    var fact = 2.0;
    for (var j = 0; j < 12; j++) {
        let kk = f32(j) + 1.0;
        if (kk > 1.0) {
            rising = c_mul(c_mul(rising, s + vec2<f32>(2.0 * kk - 3.0, 0.0)), s + vec2<f32>(2.0 * kk - 2.0, 0.0));
            fact = fact * (2.0 * kk - 1.0) * (2.0 * kk);
        }
        total = total + c_mul(rising * (b2k[j] / fact), c_exp((-s - vec2<f32>(2.0 * kk - 1.0, 0.0)) * ln_n));
    }
    return total;
}

fn c_zeta(s: vec2<f32>) -> vec2<f32> {
    if (s.x < 0.0) {
        let om = vec2<f32>(1.0, 0.0) - s;
        let f = c_mul(c_mul(c_pow(vec2<f32>(2.0, 0.0), s), c_pow(vec2<f32>(C_PI, 0.0), s - vec2<f32>(1.0, 0.0))),
            c_mul(c_sin(C_PI * 0.5 * s), c_gamma(om)));
        return c_mul(f, c_zeta_right(om));
    }
    return c_zeta_right(s);
}
