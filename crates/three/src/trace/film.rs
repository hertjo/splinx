//! The film: the light gathered at each pixel so far (linear, premultiplied by coverage), and how many samples
//! each pixel holds. More samples are added to it over time; it can be shown at any point.

/// The pixels to render: `w` × `h` pixels whose top-left pixel's corner lies at (`x0`, `y0`) of the art plane,
/// each `px` art units wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub x0: f64,
    pub y0: f64,
    pub px: f64,
    pub w: u32,
    pub h: u32,
}

/// What a pixel has gathered: the summed light (linear RGB, premultiplied) and coverage, and for the denoiser,
/// summed over the samples that hit something: the surface's colour, its normal, its distance, and how many.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Px {
    pub light: [f32; 4],
    pub albedo: [f32; 3],
    pub normal: [f32; 3],
    pub depth: f32,
    pub hits: f32,
}

/// What has been rendered of a region.
#[derive(Clone, Debug)]
pub struct Film {
    pub region: Region,
    pub(crate) sum: Vec<Px>,
    /// How many samples every pixel holds.
    pub samples: u32,
    /// Smooth the noise away while the samples are few (on by default; fades out as they add up).
    pub denoise: bool,
}

impl Film {
    pub fn new(region: Region) -> Film {
        Film { region, sum: vec![Px::default(); region.w as usize * region.h as usize], samples: 0, denoise: true }
    }

    /// Add sums rendered elsewhere (the GPU), `samples` per pixel: per pixel, light and coverage (4), the surface's
    /// colour (3), its distance, its normal (3) and the samples that hit something, as [`crate::trace::flat`] lays
    /// them out. False (and nothing added) when the size doesn't match.
    pub fn add_sums(&mut self, sums: &[[f32; 12]], samples: u32) -> bool {
        if sums.len() != self.sum.len() {
            return false;
        }
        for (p, s) in self.sum.iter_mut().zip(sums) {
            let ok = s.iter().all(|v| v.is_finite());
            if !ok {
                continue;
            }
            for (l, v) in p.light.iter_mut().zip(&s[..4]) {
                *l += v;
            }
            for k in 0..3 {
                p.albedo[k] += s[4 + k];
                p.normal[k] += s[8 + k];
            }
            p.depth += s[7];
            p.hits += s[11];
        }
        self.samples += samples;
        true
    }

    /// Every pixel's light and coverage, averaged (linear, premultiplied), denoised when [`Self::denoise`].
    pub(crate) fn averaged(&self) -> Vec<[f32; 4]> {
        if self.denoise {
            return super::denoise::denoised(self);
        }
        let n = self.samples.max(1) as f32;
        self.sum.iter().map(|p| p.light.map(|v| v / n)).collect()
    }

    /// The image as 8-bit RGBA with straight (not premultiplied) alpha, as image files store it.
    pub fn rgba8_straight(&self) -> Vec<u8> {
        let mut px = self.rgba8();
        for p in px.as_chunks_mut::<4>().0 {
            if p[3] > 0 && p[3] < 255 {
                let a = f32::from(p[3]) / 255.0;
                for c in &mut p[..3] {
                    *c = (f32::from(*c) / a + 0.5).min(255.0) as u8;
                }
            }
        }
        px
    }

    /// The image as 8-bit RGBA, premultiplied by coverage (transparent where nothing was hit), in sRGB.
    pub fn rgba8(&self) -> Vec<u8> {
        let avg = self.averaged();
        let mut out = Vec::with_capacity(avg.len() * 4);
        for s in &avg {
            let a = s[3].clamp(0.0, 1.0);
            // the colour the covered part shows, tone mapped and encoded, then premultiplied again
            let colour = |c: f32| if a > 0.0 { encode(tone(c / a)) * a } else { 0.0 };
            out.extend([colour(s[0]), colour(s[1]), colour(s[2]), a].map(|v| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8));
        }
        out
    }
}

/// Averaged light (linear, premultiplied by coverage) as shown: sRGB with straight coverage.
pub(crate) fn shown(s: [f32; 4]) -> [f32; 4] {
    let a = s[3].clamp(0.0, 1.0);
    let colour = |c: f32| if a > 0.0 { encode(tone(c / a)) } else { 0.0 };
    [colour(s[0]), colour(s[1]), colour(s[2]), a]
}

/// A gentle shoulder: linear up to a knee, then highlights roll off towards white instead of clipping.
fn tone(x: f32) -> f32 {
    const KNEE: f32 = 0.8;
    if !x.is_finite() || x <= 0.0 {
        0.0
    } else if x <= KNEE {
        x
    } else {
        let t = x - KNEE;
        KNEE + (1.0 - KNEE) * t / (t + (1.0 - KNEE))
    }
}

/// Linear light as sRGB.
fn encode(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}
