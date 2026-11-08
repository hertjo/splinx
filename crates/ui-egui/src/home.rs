//! The Home screen (no document open): a side panel; a banner with the assistant's composer, its shortcut strip
//! and a line drawing that morphs into what the hovered shortcut makes; the templates in a chosen Look (the animated
//! ones playing while hovered); recent files as thumbnails; blank paper sizes.

use std::cell::RefCell;
use std::collections::HashMap;

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::json;
use splinx_engine::cmd::templates::{LOOKS, TEMPLATES, Template};

use crate::SplinxApp;
use crate::theme::{self, Tokens};

/// The shortcuts in the composer: their name, icon, and what the prompt then asks for.
const CHIPS: [(&str, &str, &str); 7] = [
    ("Plot", "dt-chart", "Describe a plot"),
    ("Diagram", "dt-layout", "Describe a diagram"),
    ("Equation", "dt-equation", "Describe an equation"),
    ("Slide", "monitor", "Describe a slide"),
    ("Poster", "dt-artboard", "Describe a poster"),
    ("Animation", "dt-timeline", "Describe an animation"),
    ("3D", "dt-cube", "Describe a 3D scene"),
];

/// The blank paper sizes listed (New Document presets).
const BLANK: [(&str, &str, &str); 6] = [
    ("ACM Column", "ACM column", "241 × 180 pt"),
    ("ACM Full Width", "ACM full width", "506 × 200 pt"),
    ("NeurIPS / ICLR Text Width", "NeurIPS", "397 × 200 pt"),
    ("IEEE Column", "IEEE column", "252 × 180 pt"),
    ("Beamer Slide 16:9", "Beamer", "160 × 90 mm"),
    ("Poster A0", "A0 poster", "841 × 1189 mm"),
];

/// Points along the line drawing.
const N: usize = 360;

/// What the Home screen remembers between frames.
#[derive(Clone, Default)]
struct State {
    prompt: String,
    look: usize,
    /// The drawing: where it started morphing from, where to, since when, and which shortcut it shows.
    from: Vec<[f32; 2]>,
    to: Vec<[f32; 2]>,
    since: f64,
    shown: Option<usize>,
    /// The template card hovered, and since when (its animation's clock).
    hovered: Option<(&'static str, f64)>,
    /// Showing every template rather than the featured ones.
    gallery: bool,
}

fn state(ui: &Ui) -> State {
    ui.data(|d| d.get_temp::<State>(egui::Id::new("home-state"))).unwrap_or_default()
}

fn set_state(ui: &Ui, s: State) {
    ui.data_mut(|d| d.insert_temp(egui::Id::new("home-state"), s));
}

// ---------- the line drawing ----------

fn arc(cx: f32, cy: f32, r: f32, a0: f32, a1: f32, n: usize) -> Vec<[f32; 2]> {
    (0..=n).map(|k| a0 + (a1 - a0) * k as f32 / n as f32).map(|a| [cx + r * a.cos(), cy + r * a.sin()]).collect()
}

fn bez(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], n: usize) -> Vec<[f32; 2]> {
    (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let u = 1.0 - t;
            let f = |i: usize| u * u * u * p0[i] + 3.0 * u * u * t * p1[i] + 3.0 * u * t * t * p2[i] + t * t * t * p3[i];
            [f(0), f(1)]
        })
        .collect()
}

/// An arrowhead at `p` pointing along `dir`, drawn out and back so the line goes on from its tip.
fn head(p: [f32; 2], dir: f32, s: f32) -> Vec<[f32; 2]> {
    let w = |d: f32| [p[0] - s * (dir + d).cos(), p[1] - s * (dir + d).sin()];
    vec![p, w(-0.45), p, w(0.45), p]
}

/// A rounded box walked from the middle of its left side once round and on to the middle of its right side
/// (retracing its top), so a line can enter and leave it without crossing it.
fn rbox(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<[f32; 2]> {
    use std::f32::consts::PI;
    let mut v = vec![[x, y + h / 2.0]];
    v.extend(arc(x + r, y + r, r, PI, 1.5 * PI, 10));
    v.extend(arc(x + w - r, y + r, r, 1.5 * PI, 2.0 * PI, 10));
    v.extend(arc(x + w - r, y + h - r, r, 0.0, 0.5 * PI, 10));
    v.extend(arc(x + r, y + h - r, r, 0.5 * PI, PI, 10));
    v.push([x, y + h / 2.0]);
    v.extend(arc(x + r, y + r, r, PI, 1.5 * PI, 10));
    v.extend(arc(x + w - r, y + r, r, 1.5 * PI, 2.0 * PI, 10));
    v.push([x + w, y + h / 2.0]);
    v
}

/// The Splinx sphinx as one line (its haunch with a meridian of the grid, the headdress, the face it frames, the
/// lappet, the chest and the paw), in the drawing's 560 × 190 box: the composer's drawing at rest.
#[rustfmt::skip]
const LOGO: [[f32; 2]; 300] = [
    [175.3, 182.5], [173.2, 179.7], [171.6, 176.6], [170.3, 173.4], [169.2, 170.1], [168.5, 166.7], [167.9, 163.2], [167.7, 159.8],
    [167.6, 156.3], [167.7, 152.8], [168.1, 149.3], [168.7, 145.9], [169.5, 142.5], [170.4, 139.2], [171.6, 135.9], [173.0, 132.7],
    [174.5, 129.6], [176.3, 126.6], [178.2, 123.7], [180.3, 120.9], [182.6, 118.3], [185.0, 115.8], [187.6, 113.4], [190.3, 111.3],
    [193.1, 109.2], [195.2, 111.1], [197.0, 114.1], [198.5, 117.2], [199.9, 120.4], [201.2, 123.7], [202.2, 127.0], [203.2, 130.3],
    [204.0, 133.7], [204.7, 137.1], [205.3, 140.5], [205.8, 144.0], [206.2, 147.4], [206.5, 150.9], [206.7, 154.4], [206.9, 157.8],
    [206.9, 161.3], [206.9, 164.8], [206.7, 168.3], [206.5, 171.8], [206.2, 175.2], [205.9, 178.7], [205.5, 181.8], [205.9, 178.4],
    [206.3, 174.9], [206.6, 171.4], [206.8, 168.0], [206.9, 164.5], [206.9, 161.0], [206.9, 157.5], [206.7, 154.1], [206.5, 150.6],
    [206.2, 147.1], [205.8, 143.7], [205.3, 140.2], [204.7, 136.8], [204.0, 133.4], [203.1, 130.0], [202.2, 126.7], [201.0, 123.4],
    [199.8, 120.1], [198.4, 117.0], [196.8, 113.9], [195.0, 110.9], [194.5, 108.2], [197.5, 106.4], [200.5, 104.7], [203.6, 103.0],
    [206.7, 101.5], [209.9, 100.1], [213.1, 98.8], [216.4, 97.6], [219.7, 96.5], [223.0, 95.4], [226.3, 94.4], [229.7, 93.5],
    [233.0, 92.7], [236.4, 91.9], [239.8, 91.1], [243.2, 90.4], [246.6, 89.7], [250.1, 89.1], [253.5, 88.5], [256.9, 87.9],
    [260.3, 87.4], [258.7, 85.0], [256.4, 82.3], [254.1, 79.7], [251.8, 77.0], [249.6, 74.4], [248.5, 71.7], [250.5, 68.9],
    [252.6, 66.1], [254.6, 63.3], [256.7, 60.5], [258.7, 57.7], [260.8, 54.9], [262.8, 52.1], [264.9, 49.3], [267.0, 46.5],
    [269.1, 43.7], [271.2, 41.0], [273.4, 38.2], [275.5, 35.5], [277.7, 32.8], [280.0, 30.1], [282.2, 27.5], [284.5, 24.9],
    [286.9, 22.4], [289.4, 19.9], [291.9, 17.5], [294.6, 15.3], [297.5, 13.4], [300.6, 11.8], [303.8, 10.4], [307.1, 9.2],
    [310.4, 8.3], [313.8, 7.6], [317.3, 7.2], [320.7, 7.0], [324.2, 7.1], [327.7, 7.5], [331.1, 8.3], [334.3, 9.5],
    [337.3, 11.2], [339.7, 13.8], [341.3, 16.9], [342.1, 20.2], [342.1, 23.7], [341.6, 27.1], [340.1, 30.0], [336.6, 29.5],
    [333.2, 29.2], [329.7, 29.0], [326.2, 28.9], [322.8, 29.0], [319.3, 29.2], [315.8, 29.5], [312.4, 30.1], [309.9, 31.8],
    [309.0, 35.2], [308.5, 38.6], [308.4, 42.1], [308.9, 45.5], [309.7, 48.9], [311.1, 52.1], [312.9, 55.1], [315.0, 57.8],
    [317.6, 60.2], [320.4, 62.2], [323.5, 63.8], [324.7, 64.4], [321.6, 62.8], [318.6, 61.0], [316.0, 58.7], [313.6, 56.2],
    [311.7, 53.3], [310.2, 50.2], [309.1, 46.8], [308.6, 43.4], [308.4, 39.9], [308.7, 36.5], [309.5, 33.1], [311.1, 30.4],
    [314.5, 29.7], [318.0, 29.3], [321.4, 29.0], [324.9, 28.9], [328.4, 29.0], [331.9, 29.1], [335.3, 29.4], [338.8, 29.8],
    [340.2, 31.7], [339.8, 35.2], [339.9, 38.7], [340.0, 42.1], [340.1, 45.6], [341.3, 48.7], [343.3, 51.5], [342.1, 53.3],
    [339.7, 55.0], [339.0, 58.4], [339.5, 61.7], [337.5, 64.5], [334.3, 65.8], [331.6, 66.2], [334.1, 68.6], [337.0, 69.6],
    [340.5, 69.3], [343.9, 69.5], [347.3, 70.4], [350.4, 72.0], [353.2, 74.1], [355.6, 76.6], [357.7, 79.4], [359.3, 82.2],
    [356.0, 83.1], [352.6, 84.0], [349.2, 84.8], [345.9, 86.0], [343.5, 88.1], [343.4, 91.6], [343.4, 95.0], [343.7, 98.5],
    [344.1, 102.0], [344.6, 105.4], [345.2, 108.8], [346.0, 112.2], [346.8, 115.6], [347.7, 119.0], [348.6, 122.3], [349.6, 125.7],
    [350.6, 129.0], [351.6, 132.3], [352.6, 135.7], [353.5, 139.0], [354.6, 142.2], [357.9, 143.3], [361.2, 144.6], [364.4, 146.0],
    [367.5, 147.5], [370.5, 149.1], [373.5, 150.9], [376.4, 152.9], [379.1, 155.1], [381.7, 157.4], [384.1, 159.9], [386.3, 162.6],
    [388.2, 165.5], [389.9, 168.6], [391.2, 171.8], [392.1, 175.1], [392.3, 178.6], [390.7, 181.6], [387.5, 182.9], [384.0, 183.0],
    [380.5, 183.0], [377.1, 183.0], [373.6, 183.0], [370.1, 183.0], [366.6, 183.0], [363.1, 182.9], [359.7, 182.9], [356.2, 182.9],
    [352.7, 182.9], [349.2, 182.9], [345.7, 182.9], [342.3, 182.9], [338.8, 182.9], [335.3, 182.9], [331.8, 182.9], [328.3, 182.9],
    [324.9, 182.9], [321.4, 182.8], [317.9, 182.8], [314.4, 182.8], [310.9, 182.8], [307.5, 182.8], [304.0, 182.8], [300.5, 182.8],
    [297.0, 182.8], [293.6, 182.8], [290.1, 182.8], [286.6, 182.8], [283.1, 182.8], [279.6, 182.7], [276.2, 182.7], [272.7, 182.7],
    [269.2, 182.7], [265.7, 182.7], [262.2, 182.7], [258.8, 182.7], [255.3, 182.7], [251.8, 182.7], [248.3, 182.7], [244.8, 182.7],
    [241.4, 182.6], [237.9, 182.6], [234.4, 182.6], [230.9, 182.6], [227.4, 182.6], [224.0, 182.6], [220.5, 182.6], [217.0, 182.6],
    [213.5, 182.6], [210.0, 182.6], [206.6, 182.6], [203.1, 182.6], [199.6, 182.5], [196.1, 182.5], [192.6, 182.5], [189.2, 182.5],
    [185.7, 182.5], [182.2, 182.5], [178.7, 182.5], [175.3, 182.5],
];

/// The drawing for shortcut `which` (None: the Splinx logo), in a 560 × 190 box, one continuous line that only
/// ever retraces itself to get from one part to the next.
pub(crate) fn shape(which: Option<usize>) -> Vec<[f32; 2]> {
    use std::f32::consts::PI;
    let (cx, cy) = (280.0f32, 95.0f32);
    let lin = |a: f32, b: f32, n: usize, f: &dyn Fn(f32) -> [f32; 2]| (0..=n).map(|k| f(a + (b - a) * k as f32 / n as f32)).collect::<Vec<_>>();
    match which {
        None => LOGO.to_vec(),
        Some(0) => {
            let (x0, y0, w, h) = (150.0, 168.0, 270.0, 148.0);
            let mut v = vec![[x0, y0 - h]];
            for k in (1..=4).rev() {
                let y = y0 - k as f32 * h / 5.0;
                v.extend([[x0, y], [x0 - 5.0, y], [x0, y]]);
            }
            v.push([x0, y0]);
            for k in 1..=5 {
                let x = x0 + k as f32 * w / 5.0;
                v.extend([[x, y0], [x, y0 + 5.0], [x, y0]]);
            }
            v.push([x0, y0]);
            let f = |t: f32| [x0 + t * w, y0 - h * (0.06 + 0.86 / (1.0 + (-9.0 * (t - 0.42)).exp()))];
            let mut t = 0.0;
            for m in [0.18, 0.38, 0.6, 0.82] {
                v.extend(lin(t, m, 30, &f));
                let c = f(m);
                v.extend(arc(c[0], c[1] + 4.5, 4.5, -PI / 2.0, 1.5 * PI, 16));
                t = m;
            }
            v.extend(lin(t, 1.0, 20, &f));
            v
        }
        Some(1) => {
            let mut v = rbox(70.0, 112.0, 110.0, 50.0, 12.0);
            v.extend(bez([180.0, 137.0], [205.0, 137.0], [200.0, 55.0], [225.0, 55.0], 40));
            v.extend(head([225.0, 55.0], 0.0, 7.0));
            v.extend(rbox(225.0, 30.0, 110.0, 50.0, 12.0));
            v.extend(bez([335.0, 55.0], [360.0, 55.0], [355.0, 137.0], [380.0, 137.0], 40));
            v.extend(head([380.0, 137.0], 0.0, 7.0));
            v.extend(rbox(380.0, 112.0, 110.0, 50.0, 12.0));
            v
        }
        Some(2) => {
            // Euler's formula as geometry: axes, the unit circle, the radius at θ with its angle, its projections
            let (r, th, a) = (66.0f32, 0.92f32, 20.0f32);
            let p = [cx + r * th.cos(), cy - r * th.sin()];
            let mut v = vec![[cx - 96.0, cy], [cx + 96.0, cy]];
            v.extend(head([cx + 96.0, cy], 0.0, 6.0));
            v.extend([[cx, cy], [cx, cy + 82.0], [cx, cy - 84.0]]);
            v.extend(head([cx, cy - 84.0], -PI / 2.0, 6.0));
            v.extend([[cx, cy], [cx + r, cy]]);
            v.extend(lin(0.0, 2.0 * PI + th, 160, &|t| [cx + r * t.cos(), cy - r * t.sin()]));
            v.extend([[cx, cy], [cx + a, cy]]);
            v.extend(lin(0.0, th, 16, &|t| [cx + a * t.cos(), cy - a * t.sin()]));
            v.extend([[cx, cy], p, [p[0], cy], p, [cx, p[1]]]);
            v
        }
        Some(3) => {
            let (x, y, w, h, r) = (115.0f32, 18.0f32, 330.0f32, 156.0f32, 12.0f32);
            let mut v = vec![[x, y + h - r]];
            v.extend(arc(x + r, y + r, r, PI, 1.5 * PI, 10));
            v.extend(arc(x + w - r, y + r, r, 1.5 * PI, 2.0 * PI, 10));
            v.extend(arc(x + w - r, y + h - r, r, 0.0, 0.5 * PI, 10));
            v.extend(arc(x + r, y + h - r, r, 0.5 * PI, PI, 10));
            let base = y + h - 22.0;
            v.extend([[x, y + h - r], [x, y + 46.0], [x + 24.0, y + 46.0], [x + 150.0, y + 46.0], [x + 24.0, y + 46.0], [x + 24.0, base]]);
            for (i, b) in [44.0, 70.0, 58.0, 92.0, 76.0].into_iter().enumerate() {
                let bx = x + 40.0 + i as f32 * 52.0;
                v.extend([[bx, base], [bx, base - b], [bx + 26.0, base - b], [bx + 26.0, base]]);
            }
            v.extend([[x + w - 24.0, base], [x + 24.0, base]]);
            v
        }
        Some(4) => {
            let (x, y, w, h, r) = (212.0f32, 6.0f32, 136.0f32, 178.0f32, 8.0f32);
            let mut v = vec![[x, y + 34.0]];
            v.extend(arc(x + r, y + r, r, PI, 1.5 * PI, 10));
            v.extend(arc(x + w - r, y + r, r, 1.5 * PI, 2.0 * PI, 10));
            v.extend(arc(x + w - r, y + h - r, r, 0.0, 0.5 * PI, 10));
            v.extend(arc(x + r, y + h - r, r, 0.5 * PI, PI, 10));
            v.extend([[x, y + 34.0], [x + w, y + 34.0], [x, y + 34.0]]);
            let col = |cx: f32, lines: &[f32]| -> Vec<[f32; 2]> {
                let mut o = vec![];
                for (i, l) in lines.iter().enumerate() {
                    let ly = y + 54.0 + i as f32 * 20.0;
                    o.extend([[cx, ly], [cx + l, ly], [cx, ly]]);
                }
                o
            };
            v.extend([[x + 16.0, y + 34.0], [x + 16.0, y + 54.0]]);
            v.extend(col(x + 16.0, &[44.0, 36.0, 46.0, 28.0, 40.0, 34.0]));
            v.extend([[x + 16.0, y + 54.0], [x + 16.0, y + 34.0], [x + 76.0, y + 34.0], [x + 76.0, y + 54.0]]);
            v.extend(col(x + 76.0, &[44.0, 30.0, 44.0, 38.0, 22.0, 40.0]));
            v
        }
        Some(5) => lin(0.0, 2.0 * PI, 300, &|t| [cx + 150.0 * (3.0 * t + PI / 2.0).sin(), cy + 72.0 * (2.0 * t).sin()]),
        _ => {
            // a sphere: its outline, then a loxodrome from pole to pole, tilted towards the viewer
            let (r, tilt) = (80.0f32, 0.5f32);
            let mut v = arc(cx, cy, r, PI / 2.0, 2.5 * PI, 90);
            let sp = lin(-2.8, 2.8, 420, &|s| {
                let lat = s.sinh().atan();
                let lon = 9.0 * s;
                let (x, y, z) = (r * lat.cos() * lon.cos(), r * lat.sin(), r * lat.cos() * lon.sin());
                [cx + x, cy - (y * tilt.cos() - z * tilt.sin())]
            });
            v.push(sp[0]);
            v.extend(sp);
            v
        }
    }
}

/// `pts` resampled to [`N`] points evenly along its length.
pub(crate) fn resample(pts: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let seg: Vec<f32> = pts.windows(2).map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt()).collect();
    let total: f32 = seg.iter().sum();
    let (mut i, mut acc) = (0usize, 0.0f32);
    (0..N)
        .map(|k| {
            let target = total * k as f32 / (N - 1) as f32;
            while i < seg.len() - 1 && acc + seg[i] < target {
                acc += seg[i];
                i += 1;
            }
            let t = if seg[i] > 0.0 { (target - acc) / seg[i] } else { 0.0 };
            [pts[i][0] + (pts[i + 1][0] - pts[i][0]) * t, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * t]
        })
        .collect()
}

/// The morph's easing (cubic in and out).
fn ease(t: f32) -> f32 {
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

fn morph_to(st: &mut State, which: Option<usize>, now: f64) {
    let cur = current(st, now);
    let mut to = resample(&shape(which));
    // start from whichever end is nearer, so the line glides rather than turns inside out
    let d = |a: &[[f32; 2]], b: &[[f32; 2]]| a.iter().zip(b).map(|(p, q)| (p[0] - q[0]).abs() + (p[1] - q[1]).abs()).sum::<f32>();
    let rev: Vec<[f32; 2]> = to.iter().rev().copied().collect();
    if d(&cur, &rev) < d(&cur, &to) {
        to = rev;
    }
    st.from = cur;
    st.to = to;
    st.since = now;
    st.shown = which;
}

fn current(st: &State, now: f64) -> Vec<[f32; 2]> {
    if st.to.is_empty() {
        return resample(&shape(None));
    }
    let e = ease(((now - st.since) / 0.76).clamp(0.0, 1.0) as f32);
    st.from.iter().zip(&st.to).map(|(a, b)| [a[0] + (b[0] - a[0]) * e, a[1] + (b[1] - a[1]) * e]).collect()
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// The line in `stage`: a sky-to-violet gradient over a soft glow, a point of light travelling along it (at rest,
/// slower, while the glow breathes).
fn paint_line(ui: &Ui, stage: Rect, pts: &[[f32; 2]], now: f64, resting: bool) {
    let k = (stage.width() / 560.0).min(stage.height() / 190.0);
    let off = stage.center() - vec2(280.0 * k, 95.0 * k);
    let p: Vec<Pos2> = pts.iter().map(|q| off + vec2(q[0] * k, q[1] * k)).collect();
    // at rest the logo holds still and only its glow breathes
    let glow = if resting { 0.75 + 0.25 * (now / 1.6).sin() as f32 } else { 1.0 };
    // one path per pass (a sky-to-violet gradient across the stage), so the glow has no seams where segments overlap
    let (l, w) = (stage.left(), stage.width().max(1.0));
    let gradient = move |alpha: f32| {
        move |_: Rect, q: Pos2| {
            let (a, b, c) = (Color32::from_rgb(0x4F, 0xC3, 0xF7), Color32::from_rgb(0x3B, 0x5B, 0xDB), Color32::from_rgb(0x7B, 0x61, 0xFF));
            let x = ((q.x - l) / w).clamp(0.0, 1.0);
            let col = if x < 0.5 { lerp_color(a, b, x * 2.0) } else { lerp_color(b, c, (x - 0.5) * 2.0) };
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), (alpha * 255.0) as u8)
        }
    };
    let painter = ui.painter();
    for (width, alpha) in [(7.0, 0.07 * glow), (4.0, 0.12 * glow), (1.8, 1.0)] {
        painter.add(egui::epaint::PathShape::line(p.clone(), egui::epaint::PathStroke::new_uv(width, gradient(alpha))));
    }
    let s = p[((now / if resting { 6.0 } else { 4.2 }).fract() * (p.len() - 1) as f64) as usize];
    let (halo, core) = if resting { (5.0, 2.0) } else { (8.0, 3.0) };
    painter.circle_filled(s, halo, Color32::from_rgba_unmultiplied(0x4F, 0xC3, 0xF7, 48));
    painter.circle_filled(s, core, Color32::WHITE);
}

// ---------- thumbnails ----------

/// A rendered template frame: the template, the look, the frame (−1: its poster frame), the width in pixels.
type FrameKey = (&'static str, usize, i64, u32);

/// A template's thumbnail in a look, at time `t` (seconds; None: its poster frame), `px` wide.
fn template_thumb(ui: &Ui, tp: &Template, look: usize, t: Option<f64>, px: u32) -> Option<egui::TextureHandle> {
    thread_local! {
        static DOCS: RefCell<HashMap<(&'static str, usize), Option<splinx_doc::Document>>> = RefCell::new(HashMap::new());
        static RENDERER: RefCell<splinx_render::Renderer> = RefCell::new(splinx_render::Renderer::new());
        static CACHE: RefCell<HashMap<FrameKey, Option<egui::TextureHandle>>> = RefCell::new(HashMap::new());
    }
    // frames at 15 per second, so a hovered card's loop is made once
    let frame = t.map(|t| (t * 15.0).floor() as i64).unwrap_or(-1);
    let key = (tp.id, look, frame, px);
    if let Some(tex) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return tex;
    }
    let doc = DOCS.with(|d| {
        d.borrow_mut()
            .entry((tp.id, look))
            .or_insert_with(|| {
                let mut s = splinx_engine::Session::new();
                s.execute("template.new", &json!({ "template": tp.id, "look": LOOKS[look].id })).ok()?;
                Some((*s.doc().ok()?.doc).clone())
            })
            .clone()
    })?;
    let at = match (t, tp.duration) {
        (Some(t), Some(_)) => Some(frame as f64 / 15.0 + t.fract() * 0.0),
        (None, Some(d)) => Some(d * 0.7),
        _ => None,
    };
    let shown = match (at, &doc.animation) {
        (Some(t), Some(a)) => a.frame(&doc, t),
        _ => doc.clone(),
    };
    let board = shown.artboards.first()?.rect;
    let scale = px as f64 / board.width().max(1.0);
    let img = RENDERER.with(|r| r.borrow_mut().render_region(&shown, board, scale, true));
    let color = egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels);
    let tex = Some(ui.ctx().load_texture(format!("tpl-{}-{look}-{frame}-{px}", tp.id), color, egui::TextureOptions::LINEAR));
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 1500 {
            c.clear();
        }
        c.insert(key, tex.clone());
    });
    tex
}

/// A recent file's first artboard, rendered once per modification.
fn file_thumb(ui: &Ui, path: &str, px: u32) -> Option<egui::TextureHandle> {
    thread_local! {
        static RENDERER: RefCell<splinx_render::Renderer> = RefCell::new(splinx_render::Renderer::new());
        static CACHE: RefCell<HashMap<(String, u64, u32), Option<egui::TextureHandle>>> = RefCell::new(HashMap::new());
    }
    let modified = std::fs::metadata(path).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let key = (path.to_string(), modified, px);
    if let Some(t) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return t;
    }
    let made = (|| {
        let bytes = std::fs::read(path).ok()?;
        let doc = splinx_engine::cmd::fileio::load(path, &bytes).ok()?.doc;
        let board = doc.artboards.first()?.rect;
        let scale = px as f64 / board.width().max(board.height()).max(1.0);
        let img = RENDERER.with(|r| r.borrow_mut().render_region(&doc, board, scale, true));
        let color = egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels);
        Some(ui.ctx().load_texture(format!("recent-{path}-{modified}"), color, egui::TextureOptions::LINEAR))
    })();
    CACHE.with(|c| c.borrow_mut().insert(key, made.clone()));
    made
}

/// When `path` was last changed, in words ("2 h", "Yesterday", "Oct 30").
fn when(path: &str) -> String {
    let Some(m) = std::fs::metadata(path).ok().and_then(|m| m.modified().ok()) else { return String::new() };
    let secs = std::time::SystemTime::now().duration_since(m).map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..3_600 => format!("{} min", (secs / 60).max(1)),
        3_600..86_400 => format!("{} h", secs / 3_600),
        86_400..172_800 => "Yesterday".into(),
        _ => format!("{} days", secs / 86_400),
    }
}

// ---------- drawing ----------

/// Height of a card's caption: its name, then a quieter detail (size, length, when) under it.
const META: f32 = 40.0;

/// A card's caption under its thumbnail: the name, cut short with … when the card is narrow, the detail below.
fn meta(ui: &Ui, t: &Tokens, card: Rect, name: &str, detail: &str) {
    let line = |s: &str, size: f32, color: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(s.to_string(), egui::FontId::proportional(size), color);
        job.wrap = egui::text::TextWrapping { max_width: card.width() - 2.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
        ui.fonts_mut(|f| f.layout_job(job))
    };
    ui.painter().galley(pos2(card.left() + 1.0, card.bottom() - META + 6.0), line(name, 13.0, t.text_strong), t.text_strong);
    ui.painter().galley(pos2(card.left() + 1.0, card.bottom() - META + 23.0), line(detail, 11.5, t.text_dim), t.text_dim);
}

/// A section's title at `at` (serif), with room on its right for `right`.
fn heading(ui: &Ui, t: &Tokens, at: Pos2, title: &str) {
    ui.painter().text(at, egui::Align2::LEFT_BOTTOM, title, theme::serif(19.0), t.text_strong);
}

fn nav_item(ui: &mut Ui, t: &Tokens, icon: &str, label: &str, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    if on {
        ui.painter().rect_filled(r, CornerRadius::same(8), t.tool_active);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(8), t.hover);
    }
    crate::icons::paint(ui, icon, Rect::from_min_size(r.min + vec2(10.0, 8.0), vec2(18.0, 18.0)), if on { t.accent_strong } else { t.icon });
    ui.painter().text(
        pos2(r.left() + 38.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.0),
        if on { t.accent_strong } else { t.text },
    );
    resp
}

fn sidebar(app: &mut SplinxApp, ui: &mut Ui, t: &Tokens, gallery: bool, scroll_to: &mut Option<&'static str>) {
    ui.add_space(20.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
        crate::brand::paint_mark(ui, r);
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Splinx").font(theme::semibold(16.0)).color(t.text_strong));
    });
    ui.add_space(20.0);
    // New: a solid blue button
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    ui.painter().rect_filled(r, CornerRadius::same(10), if resp.hovered() { t.accent } else { t.accent_strong });
    crate::icons::paint(ui, "plus", Rect::from_min_size(r.min + vec2(14.0, 10.0), vec2(18.0, 18.0)), Color32::WHITE);
    ui.painter().text(pos2(r.left() + 40.0, r.center().y), egui::Align2::LEFT_CENTER, tl!("New"), theme::semibold(14.0), Color32::WHITE);
    if resp.clicked() {
        app.run("file.newDialog", json!({})).ok();
    }
    ui.add_space(8.0);
    if nav_item(ui, t, "folder-open", tl!("Open…"), false).clicked() {
        app.run("file.open", json!({})).ok();
    }
    ui.add_space(14.0);
    if nav_item(ui, t, "dt-select", tl!("Home"), !gallery).clicked() {
        *scroll_to = Some("top");
    }
    if nav_item(ui, t, "sx-graphic-styles", tl!("Templates"), gallery).clicked() {
        *scroll_to = Some("templates");
    }
    if nav_item(ui, t, "history", tl!("Recent"), false).clicked() {
        *scroll_to = Some("recent");
    }
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.add_space(14.0);
        if nav_item(ui, t, "settings", tl!("Settings"), false).clicked() {
            app.run("edit.preferences", json!({})).ok();
        }
    });
}

/// The featured templates on Home (the rest are under All templates).
const FEATURED: [&str; 6] = ["fourier", "results", "two-panel", "pipeline", "network", "slide"];

/// The composer in `rect`, a chat box: the prompt on top, a small drawing in the top-right corner that morphs into
/// what the hovered shortcut makes, the shortcuts along the bottom left, dictation and send at the bottom right.
fn banner(app: &mut SplinxApp, ui: &mut Ui, rect: Rect, t: &Tokens, st: &mut State, now: f64) {
    let cr = CornerRadius::same(16);
    let fill = if t.dark { t.input } else { Color32::WHITE };
    let edge = if t.dark { t.input_border } else { Color32::from_rgb(0xDD, 0xE1, 0xF0) };
    ui.painter().add(
        egui::epaint::Shadow { offset: [0, 4], blur: 18, spread: 0, color: Color32::from_rgba_unmultiplied(5, 0, 181, if t.dark { 50 } else { 14 }) }
            .as_shape(rect, cr),
    );
    ui.painter().rect_filled(rect, cr, fill);
    ui.painter().rect_stroke(rect, cr, Stroke::new(1.0, edge), StrokeKind::Inside);
    // the drawing, small, in the top-right corner
    let stage = Rect::from_min_size(pos2(rect.right() - 14.0 - 132.0, rect.top() + 10.0), vec2(132.0, 44.0));
    // the prompt
    let hint = st.shown.map(|i| CHIPS[i].2).unwrap_or("Describe a figure");
    let input = Rect::from_min_size(rect.min + vec2(18.0, 14.0), vec2(stage.left() - rect.left() - 36.0, 26.0));
    let mut field = ui.new_child(egui::UiBuilder::new().max_rect(input).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let edit = field.add_sized(
        input.size(),
        egui::TextEdit::singleline(&mut st.prompt)
            .frame(egui::Frame::NONE)
            .hint_text(egui::RichText::new(hint).color(t.text_dim).size(15.0))
            .font(egui::FontId::proportional(15.0))
            .text_color(t.text_strong),
    );
    let send_now = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    // the bottom row: shortcuts on the left, attach, voice and send on the right
    let row_y = rect.bottom() - 22.0;
    let send = Rect::from_center_size(pos2(rect.right() - 24.0, row_y), vec2(30.0, 30.0));
    let mut x = rect.left() + 10.0;
    let mut hovered = None;
    let mut chip_rects = vec![];
    for (i, (name, _, _)) in CHIPS.iter().enumerate() {
        let w = ui.painter().layout_no_wrap(name.to_string(), egui::FontId::proportional(12.5), t.text).size().x + 32.0;
        let r = Rect::from_min_size(pos2(x, row_y - 13.0), vec2(w, 26.0));
        if r.right() > send.left() - 80.0 {
            break;
        }
        let resp = ui.interact(r, ui.id().with(("home-chip", i)), Sense::click());
        if resp.hovered() {
            hovered = Some(i);
        }
        if resp.clicked() {
            edit.request_focus();
        }
        chip_rects.push(r);
        x += w + 4.0;
    }
    for (i, r) in chip_rects.iter().enumerate() {
        let on = hovered == Some(i);
        let chip = if t.dark { t.hover } else { Color32::from_rgb(0xF3, 0xF5, 0xFC) };
        ui.painter().rect_filled(
            *r,
            CornerRadius::same(13),
            if on { Color32::from_rgb(0xE6, 0xEB, 0xFD).gamma_multiply(if t.dark { 0.3 } else { 1.0 }) } else { chip },
        );
        if on {
            ui.painter().rect_stroke(*r, CornerRadius::same(13), Stroke::new(1.0, Color32::from_rgb(0xC9, 0xD3, 0xFA)), StrokeKind::Inside);
        }
        crate::icons::paint(
            ui,
            CHIPS[i].1,
            Rect::from_min_size(pos2(r.left() + 9.0, r.center().y - 7.5), vec2(15.0, 15.0)),
            if on { t.accent_strong } else { t.icon },
        );
        ui.painter().text(
            pos2(r.left() + 27.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            CHIPS[i].0,
            egui::FontId::proportional(12.5),
            if on { t.accent_strong } else { t.text },
        );
    }
    // dictation, quiet, then send
    for (k, (icon, tip, cmd)) in [("mic", "Dictate", "agent.voice.listen")].into_iter().enumerate() {
        let b = Rect::from_center_size(pos2(send.left() - 20.0 - k as f32 * 32.0, row_y), vec2(28.0, 28.0));
        let resp = ui.interact(b, ui.id().with(("home-tool", k)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(b, CornerRadius::same(8), t.hover);
        }
        crate::icons::paint(ui, icon, Rect::from_center_size(b.center(), vec2(16.0, 16.0)), t.text_dim);
        if resp.on_hover_text(tip).clicked() {
            app.run("agent.panel", json!({"on": true})).ok();
            app.run(cmd, json!({})).ok();
        }
    }
    let sresp = ui.interact(send, ui.id().with("home-send"), Sense::click());
    let ready = !st.prompt.trim().is_empty();
    ui.painter().circle_filled(
        send.center(),
        15.0,
        if !ready {
            t.text_disabled
        } else if sresp.hovered() {
            t.accent
        } else {
            t.accent_strong
        },
    );
    crate::icons::paint(ui, "arrow-up", Rect::from_center_size(send.center(), vec2(15.0, 15.0)), Color32::WHITE);
    if (sresp.clicked() || send_now) && ready {
        let text = std::mem::take(&mut st.prompt);
        app.run("agent.panel", json!({"on": true})).ok();
        app.run("agent.send", json!({"text": text})).ok();
    }
    if hovered != st.shown {
        morph_to(st, hovered, now);
    }
    let pts = current(st, now);
    let resting = st.shown.is_none() && now - st.since > 0.76;
    paint_line(ui, stage, &pts, now, resting);
}

/// A template's thumbnail fitted into `r` (a dark page fills it; a light figure sits inside with a margin).
fn paint_template(ui: &Ui, r: Rect, tp: &Template, look: usize, time: Option<f64>) {
    let px = (r.width() * ui.ctx().pixels_per_point()).round() as u32;
    let Some(tex) = template_thumb(ui, tp, look, time, px.max(64)) else { return };
    let s = tex.size_vec2();
    let dark = tp.id == "slide" || LOOKS[look].night;
    if dark {
        // the page whole, on its own dark ground
        let ground = Color32::from_hex(LOOKS[look].dark).unwrap_or(Color32::BLACK);
        ui.painter().rect_filled(r.shrink(0.5), CornerRadius::same(10), ground);
        // inset, so the page's square corners stay inside the card's rounded ones
        let inner = r.shrink(6.0);
        let k = (inner.width() / s.x).min(inner.height() / s.y);
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(tex.id(), Rect::from_center_size(r.center(), s * k), full, Color32::WHITE);
    } else {
        let inner = r.shrink(r.width() * 0.05);
        let k = (inner.width() / s.x).min(inner.height() / s.y);
        ui.painter().image(tex.id(), Rect::from_center_size(r.center(), s * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    if let Some(d) = tp.duration {
        let playing = time.is_some();
        let badge = Rect::from_min_size(pos2(r.left() + 8.0, r.bottom() - 26.0), vec2(if playing { 58.0 } else { 40.0 }, 18.0));
        ui.painter().rect_filled(badge, CornerRadius::same(5), Color32::from_rgba_unmultiplied(19, 17, 58, 190));
        let label = if playing { format!("{:.0} / {d:.0} s", time.unwrap_or(0.0)) } else { format!("{d:.0} s") };
        crate::icons::paint(ui, "dt-play", Rect::from_min_size(badge.min + vec2(5.0, 3.5), vec2(11.0, 11.0)), Color32::WHITE);
        ui.painter().text(
            pos2(badge.left() + 20.0, badge.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(10.5),
            Color32::WHITE,
        );
    }
}

/// The Look chips, right-aligned so they end at `right`; returns the look picked.
fn looks(ui: &mut Ui, t: &Tokens, right: Pos2, look: usize, bg: Color32) -> usize {
    let mut picked = look;
    let mut x = right.x;
    for (i, l) in LOOKS.iter().enumerate().rev() {
        let galley = ui.painter().layout_no_wrap(l.name.to_string(), egui::FontId::proportional(12.0), t.text);
        let w = galley.size().x + 40.0;
        let r = Rect::from_min_size(pos2(x - w, right.y - 13.0), vec2(w, 26.0));
        x -= w + 2.0;
        let resp = ui.interact(r, ui.id().with(("look", i)), Sense::click());
        if i == look {
            ui.painter().rect_filled(r, CornerRadius::same(13), if t.dark { t.input } else { Color32::WHITE });
            ui.painter().rect_stroke(r, CornerRadius::same(13), Stroke::new(1.0, Color32::from_rgb(0xD9, 0xDF, 0xFB)), StrokeKind::Inside);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same(13), t.hover);
        }
        for (k, c) in [l.accent, l.second, l.third].iter().enumerate() {
            let cc = pos2(r.left() + 11.0 + k as f32 * 6.5, r.center().y);
            ui.painter().circle_filled(cc, 4.5, Color32::from_hex(c).unwrap_or(t.accent));
            // a ring that shows each swatch on either theme (a black ink on a dark page)
            ui.painter().circle_stroke(cc, 4.5, Stroke::new(1.1, if t.dark { t.text_dim } else { bg }));
        }
        ui.painter().galley(pos2(r.left() + 32.0, r.center().y - galley.size().y / 2.0), galley, if i == look { t.accent_strong } else { t.text });
        if resp.clicked() {
            picked = i;
        }
    }
    picked
}

pub fn show(app: &mut SplinxApp, ui: &mut Ui, rect: Rect) {
    let t = Tokens::get(ui.ctx());
    let bg = if t.dark { t.panel_darker } else { Color32::from_rgb(0xF6, 0xF7, 0xFD) };
    ui.painter().rect_filled(rect, 0.0, bg);
    let now = ui.input(|i| i.time);
    let mut st = state(ui);
    if st.to.is_empty() {
        st.to = resample(&shape(None));
        st.from = st.to.clone();
    }
    // the side panel
    let side = Rect::from_min_size(rect.min, vec2(208.0, rect.height()));
    ui.painter().rect_filled(side, 0.0, t.panel);
    ui.painter().line_segment([side.right_top(), side.right_bottom()], Stroke::new(1.0, t.divider));
    let mut nav: Option<&'static str> = None;
    let mut sui = ui.new_child(egui::UiBuilder::new().max_rect(side.shrink2(vec2(12.0, 0.0))).layout(egui::Layout::top_down(egui::Align::Min)));
    sidebar(app, &mut sui, &t, st.gallery, &mut nav);
    if nav == Some("templates") {
        st.gallery = true;
    } else if nav.is_some() {
        st.gallery = false;
    }
    // one page, laid out to the window: composer, featured templates, recent and blank
    let main = rect.with_min_x(side.right());
    let w = (main.width() - 72.0).min(1240.0);
    let x0 = main.center().x - w / 2.0;
    let top = main.top() + 28.0;
    let avail = main.height() - 56.0;
    let comp_h = 104.0;
    let gap = 18.0;
    let head = 34.0;
    let cols = 6.0;
    let cw = (w - gap * (cols - 1.0)) / cols;
    // thumbnails as large as the height allows (two rows of cards and the lists under them)
    // as many rows of templates as fit over the recent files and blank sizes (one or two), each card as large as
    // its share of the height and its width allow
    let for_rows = avail - comp_h - 30.0 - head - 30.0 - head - BLANK.len() as f32 * 30.0;
    let rows = if (for_rows - gap) / 2.0 - META >= 96.0 { 2 } else { 1 };
    let th = ((for_rows - gap * (rows as f32 - 1.0)) / rows as f32 - META).min(cw * 0.72).max(40.0);
    let mut clicked: Option<&'static str> = None;
    let comp = Rect::from_min_size(pos2(x0, top), vec2(w, comp_h));
    banner(app, ui, comp, &t, &mut st, now);
    // templates
    let ty = comp.bottom() + 30.0;
    heading(ui, &t, pos2(x0, ty + 22.0), if st.gallery { tl!("All templates") } else { tl!("Templates") });
    let all = Rect::from_min_size(pos2(x0 + w - 108.0, ty + 4.0), vec2(108.0, 24.0));
    let all_resp = ui.interact(all, ui.id().with("all-templates"), Sense::click());
    ui.painter().text(
        all.right_center(),
        egui::Align2::RIGHT_CENTER,
        if st.gallery { tl!("Back") } else { tl!("All templates") },
        egui::FontId::proportional(12.5),
        if all_resp.hovered() { t.accent } else { t.accent_strong },
    );
    if all_resp.clicked() {
        st.gallery = !st.gallery;
    }
    st.look = looks(ui, &t, pos2(all.left() - 18.0, all.center().y), st.look, bg);
    let look = st.look;
    let mut hover_now = None;
    let card_at = |ui: &mut Ui, r: Rect, tp: &'static Template, st: &State| {
        let clock = st.hovered.filter(|(id, _)| *id == tp.id).map(|(_, since)| now - since);
        let resp = ui.interact(r, ui.id().with(("tpl", tp.id)), Sense::click());
        let hov = resp.hovered();
        let lift = ui.ctx().animate_bool_with_time(resp.id, hov, 0.16);
        let thumb = Rect::from_min_size(r.min - vec2(0.0, 2.0 * lift), vec2(r.width(), r.height() - META));
        ui.painter().add(
            egui::epaint::Shadow {
                offset: [0, (1.0 + 6.0 * lift) as i8],
                blur: (4.0 + 14.0 * lift) as u8,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(5, 0, 181, (8.0 + 18.0 * lift) as u8),
            }
            .as_shape(thumb, CornerRadius::same(10)),
        );
        ui.painter().rect_filled(thumb, CornerRadius::same(10), Color32::WHITE);
        let time = if hov { tp.duration.map(|d| clock.unwrap_or(0.0) % d) } else { None };
        paint_template(ui, thumb, tp, look, time);
        ui.painter().rect_stroke(
            thumb,
            CornerRadius::same(10),
            if hov { Stroke::new(1.5, t.accent) } else { Stroke::new(1.0, t.border) },
            StrokeKind::Inside,
        );
        meta(ui, &t, r, tp.name, tp.size);
        (resp, hov)
    };
    let grid_top = ty + head;
    if st.gallery {
        // every template, as many rows as it takes, smaller
        let gc = 6usize;
        let gw = (w - gap * (gc as f32 - 1.0)) / gc as f32;
        let gh = ((main.bottom() - 28.0 - grid_top - gap * 2.0) / 3.0).min(gw * 0.72 + META);
        for (i, tp) in TEMPLATES.iter().enumerate() {
            let (row, col) = (i / gc, i % gc);
            let r = Rect::from_min_size(pos2(x0 + col as f32 * (gw + gap), grid_top + row as f32 * (gh + gap)), vec2(gw, gh));
            let (resp, hov) = card_at(ui, r, tp, &st);
            if hov {
                hover_now = Some(tp.id);
            }
            if resp.clicked() {
                clicked = Some(tp.id);
            }
        }
    } else {
        // the featured ones first, then the rest in order
        let order: Vec<&'static Template> = FEATURED
            .iter()
            .filter_map(|id| TEMPLATES.iter().find(|tp| tp.id == *id))
            .chain(TEMPLATES.iter().filter(|tp| !FEATURED.contains(&tp.id)))
            .take(6 * rows)
            .collect();
        for (i, tp) in order.into_iter().enumerate() {
            let (row, col) = (i / 6, i % 6);
            let r = Rect::from_min_size(pos2(x0 + col as f32 * (cw + gap), grid_top + row as f32 * (th + META + gap)), vec2(cw, th + META));
            let (resp, hov) = card_at(ui, r, tp, &st);
            if hov {
                hover_now = Some(tp.id);
            }
            if resp.clicked() {
                clicked = Some(tp.id);
            }
        }
        // recent files and blank sizes, side by side
        let by = grid_top + rows as f32 * (th + META) + (rows as f32 - 1.0) * gap + 30.0;
        let right_w = 300.0;
        let left_w = w - right_w - 40.0;
        heading(ui, &t, pos2(x0, by + 22.0), tl!("Recent"));
        heading(ui, &t, pos2(x0 + left_w + 40.0, by + 22.0), tl!("Blank"));
        let ly = by + head;
        let recent: Vec<String> = crate::io::recent_files(app).iter().filter(|p| std::path::Path::new(p).exists()).take(4).cloned().collect();
        let rw = (left_w - gap * 3.0) / 4.0;
        let rh = (main.bottom() - 28.0 - ly).min(rw * 0.72 + META).max(60.0);
        if recent.is_empty() {
            // nothing yet: a quiet place to drop a file (or click to open one), lit while files are dragged in
            let zone = Rect::from_min_size(pos2(x0, ly), vec2(left_w, (rh - 6.0).min(BLANK.len() as f32 * 30.0)));
            let resp = ui.interact(zone, ui.id().with("recent-drop"), Sense::click());
            let dragging = ui.input(|i| !i.raw.hovered_files.is_empty());
            let lit = dragging || resp.hovered();
            ui.painter().rect_filled(zone, CornerRadius::same(12), if lit { t.hover } else { t.panel });
            ui.painter().rect_stroke(zone, CornerRadius::same(12), Stroke::new(1.0, if dragging { t.accent } else { t.border }), StrokeKind::Inside);
            let c = zone.center();
            crate::icons::paint(
                ui,
                "file-plus",
                Rect::from_center_size(c - vec2(0.0, 22.0), vec2(26.0, 26.0)),
                if lit { t.accent_strong } else { t.icon },
            );
            ui.painter().text(
                c + vec2(0.0, 10.0),
                egui::Align2::CENTER_CENTER,
                tl!("Drop a file here, or open one"),
                egui::FontId::proportional(13.5),
                t.text_strong,
            );
            ui.painter().text(
                c + vec2(0.0, 30.0),
                egui::Align2::CENTER_CENTER,
                tl!("SVG, PDF, AI, EPS, PNG and Splinx files"),
                egui::FontId::proportional(11.5),
                t.text_dim,
            );
            if resp.clicked() {
                app.run("file.open", json!({})).ok();
            }
        }
        for (i, path) in recent.iter().enumerate() {
            let r = Rect::from_min_size(pos2(x0 + i as f32 * (rw + gap), ly), vec2(rw, rh));
            let resp = ui.interact(r, ui.id().with(("recent", i)), Sense::click());
            let thumb = Rect::from_min_size(r.min, vec2(rw, rh - META));
            ui.painter().rect_filled(thumb, CornerRadius::same(10), Color32::WHITE);
            let px = (thumb.width() * ui.ctx().pixels_per_point()).round() as u32;
            if let Some(tex) = file_thumb(ui, path, px.max(64)) {
                let s = tex.size_vec2();
                let k = (thumb.width() / s.x).min(thumb.height() / s.y) * 0.9;
                ui.painter().image(
                    tex.id(),
                    Rect::from_center_size(thumb.center(), s * k),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            ui.painter().rect_stroke(
                thumb,
                CornerRadius::same(10),
                if resp.hovered() { Stroke::new(1.5, t.accent) } else { Stroke::new(1.0, t.border) },
                StrokeKind::Inside,
            );
            let name = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            meta(ui, &t, r, &name, &when(path));
            if resp.on_hover_text(path).clicked() {
                app.run(&format!("file.openRecent{}", i + 1), json!({})).ok();
            }
        }
        let bx = x0 + left_w + 40.0;
        let row_h = ((main.bottom() - 28.0 - ly) / BLANK.len() as f32).clamp(24.0, 34.0);
        for (k, (preset, label, size)) in BLANK.iter().enumerate() {
            let Some(s) = splinx_engine::cmd::newdoc::find(&app.session, preset) else { continue };
            let r = Rect::from_min_size(pos2(bx, ly + k as f32 * row_h), vec2(right_w, row_h));
            let resp = ui.interact(r, ui.id().with(("blank", k)), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(7), t.hover);
            }
            if k + 1 < BLANK.len() {
                ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, t.divider));
            }
            let g = 15.0 / s.width.max(s.height) as f32;
            let glyph = Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(s.width as f32 * g, s.height as f32 * g));
            ui.painter().rect_stroke(glyph, CornerRadius::same(1), Stroke::new(1.2, t.text), StrokeKind::Inside);
            ui.painter().text(
                pos2(r.left() + 32.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                *label,
                egui::FontId::proportional(13.0),
                t.text_strong,
            );
            ui.painter().text(pos2(r.right() - 6.0, r.center().y), egui::Align2::RIGHT_CENTER, *size, egui::FontId::proportional(11.5), t.text_dim);
            if resp.clicked() {
                app.run("file.new", json!({ "preset": s.name })).ok();
            }
        }
    }
    match (hover_now, st.hovered) {
        (Some(id), Some((cur, _))) if id == cur => {}
        (Some(id), _) => st.hovered = Some((id, now)),
        (None, _) => st.hovered = None,
    }
    set_state(ui, st);
    if let Some(id) = clicked
        && app.run("template.new", json!({ "template": id, "look": LOOKS[look].id })).is_ok()
        && TEMPLATES.iter().any(|tp| tp.id == id && tp.duration.is_some())
    {
        app.run("timeline.show", json!({ "on": true })).ok();
    }
    // the drawing breathes and hovered templates play: keep drawing while Home shows
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_is_one_line_of_n_points() {
        for which in std::iter::once(None).chain((0..CHIPS.len()).map(Some)) {
            let r = resample(&shape(which));
            assert_eq!(r.len(), N);
            assert!(
                r.iter().all(|p| p[0].is_finite() && p[1].is_finite() && (0.0..=560.0).contains(&p[0]) && (-10.0..=200.0).contains(&p[1])),
                "{which:?}"
            );
        }
    }

    #[test]
    fn hovering_morphs_the_drawing_and_leaving_lets_it_rest() {
        let mut st = State::default();
        morph_to(&mut st, Some(0), 0.0);
        assert_eq!(st.shown, Some(0));
        let end = current(&st, 5.0);
        let want = resample(&shape(Some(0)));
        let rev: Vec<_> = want.iter().rev().copied().collect();
        let near = |a: &[[f32; 2]], b: &[[f32; 2]]| a.iter().zip(b).all(|(p, q)| (p[0] - q[0]).abs() < 1e-3 && (p[1] - q[1]).abs() < 1e-3);
        assert!(near(&end, &want) || near(&end, &rev));
        morph_to(&mut st, None, 5.0);
        assert_eq!(st.shown, None);
    }
}
