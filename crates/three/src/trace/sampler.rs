//! Deterministic sample points: the R2 low-discrepancy sequence (Roberts, 2018), shifted per pixel and per
//! dimension by a hash so neighbouring pixels don't repeat one another's pattern. Any pixel, sample and
//! dimension gives the same number on every machine, in any order and on any thread.

/// The plastic constant's powers for R2 (golden ratio's generalisation to two dimensions).
const A1: f64 = 0.754_877_666_246_692_7;
const A2: f64 = 0.569_840_290_998_053_3;

/// A well-mixed 64-bit hash (SplitMix64's finaliser).
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn unit(h: u64) -> f64 {
    (h >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
}

/// The samples of one pixel: `pair(d)` is the `d`-th pair of numbers in [0, 1) of sample `index`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sampler {
    pixel: u64,
    index: u64,
}

impl Sampler {
    pub fn new(x: u32, y: u32, index: u32, seed: u64) -> Sampler {
        Sampler { pixel: mix(seed ^ mix((u64::from(y) << 32) | u64::from(x))), index: u64::from(index) }
    }

    /// The `dim`-th pair of this sample: R2 at the sample's index, shifted by the pixel's and the dimension's
    /// hash (Cranley–Patterson rotation).
    pub fn pair(&self, dim: u32) -> (f64, f64) {
        let h = mix(self.pixel ^ mix(u64::from(dim).wrapping_add(0x9e37_79b9_7f4a_7c15)));
        let (s1, s2) = (unit(h), unit(mix(h)));
        let n = self.index as f64;
        ((s1 + A1 * n).fract(), (s2 + A2 * n).fract())
    }

    /// A pair evenly spread over the samples of this pixel yet independent of the R2 pairs (whose dimensions are one
    /// lattice shifted): the Halton sequence in bases 2 and 3 (radical inverses of the sample's index), shifted per
    /// pixel by a hash of `salt`. For the lens of a depth-of-field camera: its point spread evenly, so blur comes out
    /// smooth, and not tied to where in the pixel the ray starts.
    pub fn halton(&self, salt: u32) -> (f64, f64) {
        let radical = |mut n: u64, base: u64| {
            let (mut inv, mut f) = (0.0, 1.0 / base as f64);
            while n > 0 {
                inv += (n % base) as f64 * f;
                n /= base;
                f /= base as f64;
            }
            inv
        };
        let h = mix(self.pixel ^ mix(u64::from(salt).wrapping_add(0x2545_f491_4f6c_dd1d)));
        let n = self.index + 1;
        ((radical(n, 2) + unit(h)).fract(), (radical(n, 3) + unit(mix(h))).fract())
    }

    /// The `dim`-th pair of independent random numbers of this sample (a hash of the pixel, sample and dimension).
    /// For long chains of choices (a walk inside a translucent body), where R2's dimensions, all the same lattice
    /// shifted, would move together from sample to sample and the chain would not average out.
    pub fn random(&self, dim: u32) -> (f64, f64) {
        let h = mix(self.pixel ^ mix(self.index.wrapping_mul(0xd1b5_4a32_d192_ed03) ^ u64::from(dim).wrapping_add(0x632b_e59b_d9b4_e019)));
        (unit(h), unit(mix(h)))
    }
}
