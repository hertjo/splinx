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

/// What has been rendered of a region.
#[derive(Clone, Debug)]
pub struct Film {
    pub region: Region,
    /// Per pixel: the summed light (linear RGB) and coverage.
    pub(crate) sum: Vec<[f32; 4]>,
    /// How many samples every pixel holds.
    pub samples: u32,
}

impl Film {
    pub fn new(region: Region) -> Film {
        Film { region, sum: vec![[0.0; 4]; region.w as usize * region.h as usize], samples: 0 }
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
        let n = self.samples.max(1) as f32;
        let mut out = Vec::with_capacity(self.sum.len() * 4);
        for s in &self.sum {
            let a = (s[3] / n).clamp(0.0, 1.0);
            // the colour the covered part shows, tone mapped and encoded, then premultiplied again
            let colour = |c: f32| if a > 0.0 { encode(tone(c / n / a)) * a } else { 0.0 };
            out.extend([colour(s[0]), colour(s[1]), colour(s[2]), a].map(|v| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8));
        }
        out
    }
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
