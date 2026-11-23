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
const N: usize = 600;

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
    /// Your saved templates (name, path), newest first, and when the folder was last read.
    mine: Vec<(String, String)>,
    mine_read: Option<f64>,
    /// One of yours asked to be deleted, waiting for the confirmation: (name, path).
    confirm_delete: Option<(String, String)>,
    /// The last of yours deleted, which Undo brings back for a while: (name, where it went, when).
    deleted: Option<(String, String, f64)>,
}

/// How long Home offers to undo a deleted template (seconds).
const UNDO_FOR: f64 = 12.0;

/// What a card of yours was asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MineAction {
    Open,
    Delete,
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

/// The Splinx sphinx's head as one line, drawn over the app icon: the headdress with its stripes, band and the turn to
/// its side, the face (eye, nostril, mouth, ear) and both lappets. The composer's drawing at rest. In the drawings'
/// 560 × 190 box but twice its height, so at rest the head stands almost as tall as the composer.
#[rustfmt::skip]
const LOGO: [[f32; 2]; 600] = [
    [269.7, 83.7], [271.3, 90.0], [273.0, 96.3], [274.6, 102.5], [276.2, 108.8], [277.8, 115.1], [279.4, 121.3], [281.1, 127.6],
    [282.7, 133.8], [284.3, 140.1], [285.9, 146.4], [287.5, 152.6], [289.2, 158.9], [290.8, 165.2], [292.4, 171.4], [294.0, 177.7],
    [295.6, 183.9], [297.3, 190.2], [298.9, 196.5], [300.5, 202.7], [302.1, 209.0], [303.7, 215.3], [305.4, 221.5], [307.0, 227.8],
    [308.6, 234.1], [310.2, 240.3], [311.8, 246.6], [308.8, 245.5], [303.8, 241.3], [298.8, 237.2], [293.9, 233.0], [288.9, 228.9],
    [283.9, 224.8], [278.9, 220.6], [274.0, 216.5], [269.0, 212.4], [264.0, 208.2], [259.0, 204.1], [254.1, 199.9], [249.1, 195.8],
    [244.1, 191.7], [239.1, 187.5], [234.2, 183.4], [229.2, 179.3], [224.2, 175.1], [219.2, 171.0], [214.3, 166.8], [209.3, 162.7],
    [204.3, 158.6], [199.8, 154.3], [202.1, 148.2], [204.4, 142.2], [206.7, 136.2], [209.1, 130.1], [211.4, 124.1], [213.8, 118.1],
    [216.1, 112.0], [218.5, 106.0], [220.9, 100.0], [223.4, 94.0], [225.8, 88.1], [228.3, 82.1], [230.8, 76.1], [233.4, 70.2],
    [236.0, 64.2], [238.6, 58.3], [241.3, 52.4], [244.0, 46.6], [246.7, 40.7], [249.6, 34.9], [252.4, 29.1], [255.4, 23.3],
    [253.9, 24.6], [250.9, 30.2], [249.0, 36.4], [248.3, 42.8], [248.9, 49.3], [250.7, 55.5], [253.7, 61.2], [257.8, 66.2],
    [262.7, 70.4], [268.3, 73.6], [274.4, 75.8], [270.3, 74.5], [264.5, 71.6], [259.3, 67.7], [255.0, 62.9], [251.6, 57.4],
    [249.4, 51.4], [248.4, 45.0], [248.6, 38.5], [250.1, 32.3], [252.8, 26.4], [256.4, 21.4], [253.4, 27.2], [250.5, 32.9],
    [247.7, 38.8], [244.9, 44.6], [242.2, 50.5], [239.5, 56.4], [236.9, 62.3], [234.3, 68.2], [231.7, 74.1], [229.2, 80.1],
    [226.7, 86.1], [224.2, 92.0], [221.8, 98.0], [219.3, 104.0], [216.9, 110.0], [214.6, 116.0], [212.2, 122.1], [209.9, 128.1],
    [207.5, 134.1], [205.2, 140.2], [202.9, 146.2], [200.6, 152.3], [195.9, 155.5], [189.6, 156.9], [183.3, 158.3], [177.0, 159.7],
    [170.6, 161.1], [164.3, 162.4], [158.0, 163.8], [151.7, 165.2], [145.4, 166.6], [139.0, 168.0], [132.7, 169.4], [126.4, 170.7],
    [120.1, 172.1], [113.8, 173.5], [107.4, 174.9], [101.1, 176.3], [94.8, 177.7], [88.5, 179.0], [82.2, 180.4], [76.4, 179.5],
    [73.2, 173.9], [72.7, 167.5], [74.5, 161.3], [77.7, 155.7], [81.0, 150.1], [84.2, 144.5], [87.5, 139.0], [90.8, 133.4],
    [94.1, 127.8], [97.5, 122.3], [100.8, 116.8], [104.2, 111.3], [107.6, 105.7], [111.0, 100.2], [114.4, 94.7], [117.8, 89.3],
    [121.3, 83.8], [124.7, 78.3], [128.2, 72.8], [131.7, 67.4], [135.2, 61.9], [138.7, 56.5], [142.2, 51.1], [145.7, 45.6],
    [149.2, 40.2], [152.8, 34.8], [156.3, 29.4], [159.9, 24.0], [163.4, 18.6], [167.0, 13.2], [170.6, 7.8], [174.2, 2.4],
    [177.8, -2.9], [181.4, -8.3], [185.1, -13.6], [188.7, -19.0], [192.3, -24.4], [196.1, -29.6], [200.0, -34.8], [204.1, -39.8],
    [210.3, -39.4], [216.6, -38.2], [223.0, -36.9], [229.3, -35.4], [235.5, -33.7], [241.7, -31.8], [247.8, -29.7], [253.9, -27.4],
    [259.8, -25.0], [265.7, -22.3], [271.6, -19.5], [277.3, -16.5], [282.9, -13.2], [288.4, -9.8], [293.7, -6.2], [298.9, -2.4],
    [304.0, 1.7], [300.5, -1.1], [295.3, -5.0], [290.0, -8.7], [284.6, -12.2], [279.0, -15.5], [273.3, -18.6], [267.5, -21.5],
    [261.7, -24.2], [255.7, -26.7], [249.7, -29.0], [243.6, -31.1], [237.4, -33.1], [231.2, -34.9], [224.9, -36.5], [218.6, -37.9],
    [212.2, -39.1], [205.8, -40.0], [208.1, -43.7], [212.9, -48.0], [218.0, -52.0], [223.3, -55.7], [228.8, -59.2], [234.4, -62.4],
    [240.2, -65.3], [246.1, -68.0], [252.1, -70.4], [258.2, -72.5], [264.4, -74.3], [268.9, -72.5], [271.3, -66.5], [273.7, -60.6],
    [276.3, -54.6], [278.9, -48.7], [281.6, -42.8], [284.3, -36.9], [287.1, -31.1], [289.9, -25.3], [292.9, -19.5], [295.8, -13.8],
    [298.9, -8.1], [302.0, -2.4], [304.2, 1.5], [301.1, -4.2], [297.9, -9.8], [294.9, -15.5], [291.9, -21.3], [289.0, -27.1],
    [286.2, -32.9], [283.4, -38.7], [280.7, -44.6], [278.1, -50.5], [275.5, -56.4], [273.0, -62.4], [270.5, -68.4], [268.2, -74.4],
    [273.2, -76.6], [279.5, -78.1], [285.9, -79.4], [292.2, -80.5], [298.6, -81.4], [305.1, -82.1], [311.5, -82.6], [318.0, -82.9],
    [324.5, -83.0], [330.9, -82.9], [334.8, -78.3], [338.1, -72.7], [341.2, -67.1], [344.3, -61.4], [347.3, -55.7], [350.2, -49.9],
    [353.0, -44.1], [355.7, -38.2], [358.4, -32.3], [360.9, -26.3], [363.3, -20.3], [365.5, -14.2], [367.6, -8.1], [369.6, -2.0],
    [368.6, -5.2], [366.5, -11.4], [364.3, -17.4], [362.0, -23.5], [359.6, -29.5], [357.0, -35.4], [354.3, -41.3], [351.6, -47.1],
    [348.7, -52.9], [345.7, -58.7], [342.7, -64.4], [339.6, -70.1], [336.4, -75.7], [333.1, -81.3], [336.8, -82.6], [343.3, -82.3],
    [349.8, -81.8], [356.2, -81.2], [362.6, -80.4], [369.0, -79.4], [375.3, -78.1], [381.6, -76.5], [387.7, -74.4], [393.7, -71.9],
    [392.8, -66.4], [390.9, -60.2], [389.2, -53.9], [387.9, -47.6], [386.9, -41.2], [386.3, -34.8], [386.0, -28.3], [386.0, -21.8],
    [386.4, -15.4], [387.0, -8.9], [388.0, -2.5], [387.1, -8.6], [386.4, -15.0], [386.0, -21.5], [386.0, -28.0], [386.2, -34.4],
    [386.9, -40.9], [387.8, -47.3], [389.1, -53.6], [390.8, -59.9], [392.7, -66.0], [395.2, -71.1], [400.2, -67.0], [404.7, -62.3],
    [408.7, -57.2], [412.0, -51.7], [414.9, -45.9], [417.2, -39.8], [419.0, -33.6], [420.3, -27.3], [421.3, -20.9], [421.9, -14.4],
    [422.1, -8.0], [422.1, -1.5], [415.7, -1.2], [409.2, -0.9], [402.8, -0.6], [396.3, -0.4], [389.8, -0.1], [383.4, 0.1],
    [376.9, 0.4], [370.4, 0.7], [364.0, 0.9], [357.5, 1.2], [351.0, 1.5], [344.6, 1.7], [338.1, 2.0], [331.7, 2.3],
    [325.2, 2.5], [318.7, 2.8], [312.3, 3.1], [307.5, 3.3], [313.9, 3.0], [320.4, 2.7], [326.9, 2.5], [333.3, 2.2],
    [339.8, 1.9], [346.2, 1.7], [352.7, 1.4], [359.2, 1.1], [365.6, 0.9], [372.1, 0.6], [378.6, 0.3], [385.0, 0.1],
    [391.5, -0.2], [398.0, -0.4], [404.4, -0.7], [410.9, -1.0], [417.3, -1.2], [422.2, 0.3], [422.5, 6.8], [422.9, 13.2],
    [423.3, 19.7], [423.6, 26.1], [424.0, 32.6], [418.4, 35.9], [413.1, 39.5], [408.5, 44.1], [406.0, 49.9], [400.3, 49.4],
    [394.0, 47.9], [387.8, 46.3], [381.7, 44.1], [375.4, 42.5], [369.1, 41.5], [362.6, 41.0], [356.1, 41.0], [349.7, 41.5],
    [343.3, 42.6], [337.1, 44.3], [331.0, 46.6], [331.3, 49.9], [336.7, 53.4], [342.5, 56.3], [348.5, 58.6], [354.8, 60.2],
    [361.2, 61.0], [367.7, 61.0], [374.0, 60.1], [380.2, 58.2], [386.0, 55.4], [389.0, 50.5], [389.0, 49.6], [386.7, 54.9],
    [381.0, 57.9], [374.9, 59.9], [368.5, 60.9], [362.0, 61.1], [355.6, 60.4], [349.3, 58.9], [343.2, 56.7], [337.4, 53.8],
    [331.9, 50.4], [330.3, 46.9], [336.3, 44.5], [342.5, 42.8], [348.9, 41.6], [355.3, 41.0], [361.8, 40.9], [368.2, 41.4],
    [374.6, 42.3], [380.9, 43.9], [387.0, 46.0], [393.2, 47.8], [399.5, 49.2], [405.8, 50.6], [407.9, 56.6], [410.4, 62.6],
    [412.9, 68.6], [410.4, 73.6], [405.9, 78.2], [400.2, 79.0], [393.9, 77.6], [388.4, 76.3], [394.7, 77.7], [401.0, 79.2],
    [406.8, 81.8], [411.3, 86.5], [412.7, 92.6], [407.3, 95.8], [401.5, 98.7], [395.1, 98.3], [388.7, 97.7], [382.3, 97.1],
    [387.0, 97.5], [393.4, 98.1], [399.8, 98.7], [405.7, 101.3], [411.4, 104.4], [409.8, 110.3], [405.8, 115.4], [408.5, 120.2],
    [411.6, 125.8], [412.8, 132.2], [411.7, 138.5], [406.1, 141.5], [399.7, 142.4], [393.2, 142.2], [386.8, 141.2], [380.4, 140.3],
    [374.0, 139.8], [367.5, 139.2], [361.1, 138.4], [354.7, 137.3], [348.4, 136.1], [342.1, 134.6], [335.9, 132.8], [329.8, 130.7],
    [323.8, 128.2], [318.0, 125.3], [312.5, 121.9], [307.4, 117.9], [302.9, 113.3], [299.1, 108.1], [295.9, 102.5], [293.2, 96.6],
    [291.0, 90.5], [289.3, 84.3], [288.2, 77.9], [287.6, 71.4], [287.7, 65.0], [288.6, 58.6], [290.2, 52.3], [292.9, 46.4],
    [296.5, 41.1], [301.0, 36.5], [306.3, 32.8], [312.8, 32.6], [319.2, 32.6], [325.7, 32.6], [332.2, 32.6], [338.6, 32.6],
    [345.1, 32.6], [351.6, 32.6], [358.0, 32.6], [364.5, 32.6], [371.0, 32.6], [377.4, 32.6], [383.9, 32.6], [390.4, 32.6],
    [396.9, 32.6], [403.3, 32.6], [409.8, 32.6], [416.3, 32.6], [422.7, 32.6], [425.2, 37.7], [426.8, 44.0], [428.1, 50.3],
    [429.1, 56.7], [430.0, 63.1], [431.0, 69.5], [431.9, 75.9], [432.8, 82.3], [433.8, 88.7], [434.7, 95.1], [435.6, 101.5],
    [436.5, 107.9], [437.4, 114.3], [438.3, 120.7], [439.2, 127.1], [440.1, 133.5], [441.1, 140.0], [442.0, 146.4], [442.9, 152.8],
    [443.8, 159.2], [444.7, 165.6], [445.6, 172.0], [446.5, 178.4], [447.5, 184.8], [448.4, 191.2], [449.3, 197.6], [450.2, 204.0],
    [451.2, 210.4], [452.1, 216.8], [453.0, 223.2], [454.0, 229.6], [453.6, 226.7], [452.6, 220.3], [451.7, 213.9], [450.7, 207.5],
    [449.8, 201.1], [448.9, 194.7], [448.0, 188.3], [447.0, 181.9], [446.1, 175.5], [445.2, 169.1], [444.3, 162.7], [443.4, 156.3],
    [442.5, 149.9], [441.6, 143.5], [440.6, 137.1], [439.7, 130.7], [438.8, 124.3], [437.9, 117.9], [437.0, 111.5], [436.1, 105.1],
    [435.2, 98.6], [434.3, 92.2], [433.3, 85.8], [432.4, 79.4], [431.5, 73.0], [430.6, 66.6], [429.6, 60.2], [428.7, 53.8],
    [427.9, 48.1], [430.2, 54.1], [432.6, 60.2], [434.9, 66.2], [437.3, 72.2], [439.7, 78.2], [442.0, 84.2], [444.4, 90.2],
    [446.8, 96.3], [449.2, 102.3], [451.6, 108.3], [454.0, 114.3], [456.4, 120.3], [458.8, 126.3], [461.2, 132.3], [463.6, 138.3],
    [465.9, 144.4], [468.2, 150.4], [470.6, 156.4], [472.8, 162.5], [475.1, 168.6], [477.3, 174.6], [479.4, 180.7], [481.6, 186.9],
    [483.6, 193.0], [485.6, 199.2], [487.0, 205.2], [481.9, 209.2], [476.9, 213.3], [471.8, 217.3], [466.8, 221.3], [461.7, 225.4],
    [456.7, 229.4], [454.7, 234.7], [455.5, 241.1], [456.4, 247.5], [457.4, 253.9], [458.4, 260.3], [459.6, 266.7], [460.9, 273.0],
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
    for (width, alpha) in [(7.0, 0.07 * glow), (4.0, 0.12 * glow), (if resting { 1.5 } else { 1.8 }, 1.0)] {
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
/// Below this width Home's side panel shows its icons alone.
const COMPACT_BELOW: f32 = 900.0;
/// The narrowest a template card gets before a column goes.
const MIN_CARD: f32 = 130.0;
/// The height of the Look chips' own row, when they don't fit beside the title.
const LOOKS_ROW: f32 = 34.0;
/// The Blank list's shortest row; a list that doesn't fit at this height scrolls.
const BLANK_ROW_MIN: f32 = 24.0;

/// A card's caption under its thumbnail: the name, cut short with … when the card is narrow, the detail below.
fn meta(ui: &Ui, t: &Tokens, card: Rect, name: &str, detail: &str) {
    let line = |s: &str, size: f32, color: Color32| {
        // whole words and the file extension kept where they fit ("lecture-07….pdf")
        let s = crate::widgets::elide_name(ui, s, &egui::FontId::proportional(size), card.width() - 2.0);
        let mut job = egui::text::LayoutJob::simple_singleline(s, egui::FontId::proportional(size), color);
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

/// A side panel entry; `compact`: the icon alone, its label as the tooltip.
fn nav_item(ui: &mut Ui, t: &Tokens, icon: &str, label: &str, on: bool, compact: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    if on {
        ui.painter().rect_filled(r, CornerRadius::same(8), t.tool_active);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(8), t.hover);
    }
    let color = if on { t.accent_strong } else { t.icon };
    if compact {
        crate::icons::paint(ui, icon, Rect::from_center_size(r.center(), vec2(18.0, 18.0)), color);
        return resp.on_hover_text(label);
    }
    crate::icons::paint(ui, icon, Rect::from_min_size(r.min + vec2(10.0, 8.0), vec2(18.0, 18.0)), color);
    ui.painter().text(
        pos2(r.left() + 38.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.0),
        if on { t.accent_strong } else { t.text },
    );
    resp
}

/// The side panel; `compact` (a narrow window): icons alone, their names as tooltips.
fn sidebar(app: &mut SplinxApp, ui: &mut Ui, t: &Tokens, gallery: bool, compact: bool, scroll_to: &mut Option<&'static str>) {
    ui.add_space(20.0);
    ui.horizontal(|ui| {
        ui.add_space(if compact { (ui.available_width() - 26.0) / 2.0 } else { 8.0 });
        let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
        crate::brand::paint_mark(ui, r);
        if !compact {
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Splinx").font(theme::semibold(16.0)).color(t.text_strong));
        }
    });
    ui.add_space(20.0);
    // New: a solid blue button
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    ui.painter().rect_filled(r, CornerRadius::same(10), if resp.hovered() { t.accent } else { t.accent_strong });
    if compact {
        crate::icons::paint(ui, "plus", Rect::from_center_size(r.center(), vec2(18.0, 18.0)), Color32::WHITE);
    } else {
        crate::icons::paint(ui, "plus", Rect::from_min_size(r.min + vec2(14.0, 10.0), vec2(18.0, 18.0)), Color32::WHITE);
        ui.painter().text(pos2(r.left() + 40.0, r.center().y), egui::Align2::LEFT_CENTER, tl!("New"), theme::semibold(14.0), Color32::WHITE);
    }
    if resp.on_hover_text(tl!("New")).clicked() {
        app.run("file.newDialog", json!({})).ok();
    }
    ui.add_space(8.0);
    if nav_item(ui, t, "folder-open", tl!("Open…"), false, compact).clicked() {
        app.run("file.open", json!({})).ok();
    }
    ui.add_space(14.0);
    if nav_item(ui, t, "dt-select", tl!("Home"), !gallery, compact).clicked() {
        *scroll_to = Some("top");
    }
    if nav_item(ui, t, "sx-graphic-styles", tl!("Templates"), gallery, compact).clicked() {
        *scroll_to = Some("templates");
    }
    if nav_item(ui, t, "history", tl!("Recent"), false, compact).clicked() {
        *scroll_to = Some("recent");
    }
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.add_space(14.0);
        if nav_item(ui, t, "settings", tl!("Settings"), false, compact).clicked() {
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
    // the drawing, small, on the right just before dictation and send (the logo at rest stands taller than its stage)
    let stage = Rect::from_center_size(pos2(rect.right() - 85.0 - 66.0, rect.center().y), vec2(132.0, 44.0));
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
        // the shortcuts that fit before the drawing (and dictation and send)
        if r.right() > stage.left().min(send.left() - 80.0) - 8.0 {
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

/// One of your saved templates as a card like the built-in ones: its first artboard, its name, "Yours". Hovered, a
/// delete button shows in its corner; its context menu has Delete Template… too.
fn mine_card(ui: &mut Ui, t: &Tokens, r: Rect, name: &str, path: &str) -> Option<MineAction> {
    let resp = ui.interact(r, ui.id().with(("mine", path)), Sense::click());
    let thumb_r = Rect::from_min_size(r.min, vec2(r.width(), r.height() - META));
    let bin = Rect::from_min_size(pos2(thumb_r.right() - 30.0, thumb_r.top() + 6.0), vec2(24.0, 24.0));
    let pointer_on = ui.rect_contains_pointer(r);
    let bin_resp = pointer_on.then(|| ui.interact(bin, ui.id().with(("mine-delete", path)), Sense::click()));
    let hov = resp.hovered() || bin_resp.as_ref().is_some_and(|b| b.hovered());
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
        if hov { Stroke::new(1.5, t.accent) } else { Stroke::new(1.0, t.border) },
        StrokeKind::Inside,
    );
    meta(ui, t, r, name, tl!("Yours"));
    let mut action = None;
    if let Some(b) = bin_resp {
        let on = b.hovered();
        ui.painter().rect_filled(bin.translate(vec2(0.0, -2.0 * lift)), CornerRadius::same(6), if on { t.error } else { t.panel });
        ui.painter().rect_stroke(bin.translate(vec2(0.0, -2.0 * lift)), CornerRadius::same(6), Stroke::new(1.0, t.border), StrokeKind::Inside);
        crate::icons::paint(ui, "trash-2", bin.translate(vec2(0.0, -2.0 * lift)).shrink(5.0), if on { Color32::WHITE } else { t.icon });
        if b.on_hover_text(tl!("Delete Template…")).clicked() {
            action = Some(MineAction::Delete);
        }
    }
    resp.context_menu(|ui| {
        if ui.button(tl!("Open as a New Document")).clicked() {
            action = Some(MineAction::Open);
        }
        if ui.button(tl!("Delete Template…")).clicked() {
            action = Some(MineAction::Delete);
        }
    });
    if action.is_none() && resp.clicked() {
        action = Some(MineAction::Open);
    }
    action
}

/// The confirmation before one of yours is deleted (Undo can still bring it back afterwards).
fn confirm_delete(app: &mut SplinxApp, ui: &Ui, t: &Tokens, st: &mut State, now: f64) {
    let Some((name, path)) = st.confirm_delete.clone() else { return };
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::new("home-delete-template")).show(ui.ctx(), |ui| {
        ui.set_width(340.0);
        ui.label(
            egui::RichText::new(crate::i18n::fmt(tl!("Delete the template “{name}”?"), &[("name", &name)]))
                .font(theme::semibold(14.0))
                .color(t.text_strong),
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(tl!("It leaves Home and your templates. You can undo this for a few seconds afterwards."))
                .size(12.5)
                .color(t.text_dim),
        );
        ui.add_space(14.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::widgets::primary_button(ui, tl!("Delete")).clicked() {
                match app.run("template.delete", json!({ "path": path })) {
                    Ok(r) => {
                        let gone = r["deleted"].as_str().unwrap_or_default().to_string();
                        st.deleted = Some((name.clone(), gone, now));
                    }
                    Err(e) => app.status(e),
                }
                st.mine_read = None;
                close = true;
            }
            ui.add_space(8.0);
            if crate::widgets::secondary_button(ui, tl!("Cancel")).clicked() {
                close = true;
            }
        });
    });
    if close || modal.should_close() {
        st.confirm_delete = None;
    }
}

/// After a template of yours was deleted: a note at the foot of Home with Undo, for [`UNDO_FOR`] seconds.
fn undo_note(app: &mut SplinxApp, ui: &mut Ui, main: Rect, st: &mut State, now: f64) {
    let Some((name, gone, at)) = st.deleted.clone() else { return };
    if now - at > UNDO_FOR {
        st.deleted = None;
        return;
    }
    let text =
        ui.painter().layout_no_wrap(crate::i18n::fmt(tl!("Deleted “{name}”."), &[("name", &name)]), egui::FontId::proportional(13.0), Color32::WHITE);
    let undo = ui.painter().layout_no_wrap(tl!("Undo").to_string(), theme::semibold(13.0), Color32::WHITE);
    let w = (text.size().x + undo.size().x + 52.0).min(main.width() - 24.0);
    let note = Rect::from_center_size(pos2(main.center().x, main.bottom() - 34.0), vec2(w, 36.0));
    ui.painter().rect_filled(note, CornerRadius::same(10), Color32::from_rgba_unmultiplied(19, 17, 58, 235));
    let undo_r = Rect::from_min_size(pos2(note.right() - undo.size().x - 18.0, note.top()), vec2(undo.size().x + 12.0, note.height()));
    let resp = ui.interact(undo_r, ui.id().with("home-undo-delete"), Sense::click());
    ui.painter().with_clip_rect(note.shrink(2.0)).galley(pos2(note.left() + 16.0, note.center().y - text.size().y / 2.0), text, Color32::WHITE);
    let uy = note.center().y - undo.size().y / 2.0;
    ui.painter().galley(pos2(undo_r.left() + 6.0, uy), undo, if resp.hovered() { Color32::from_rgb(0xC9, 0xD3, 0xFA) } else { Color32::WHITE });
    if resp.clicked() {
        if let Err(e) = app.run("template.restore", json!({ "deleted": gone })) {
            app.status(e);
        }
        st.deleted = None;
        st.mine_read = None;
    }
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

/// A Look chip's width: its swatches and name, or (`compact`) its swatches alone.
fn look_chip_width(ui: &Ui, name: &str, compact: bool) -> f32 {
    if compact { 34.0 } else { ui.painter().layout_no_wrap(name.to_string(), egui::FontId::proportional(12.0), Color32::PLACEHOLDER).size().x + 40.0 }
}

/// How wide the row of Look chips is.
fn looks_width(ui: &Ui, compact: bool) -> f32 {
    LOOKS.iter().map(|l| look_chip_width(ui, l.name, compact) + 2.0).sum::<f32>() - 2.0
}

/// The Look chips, right-aligned so they end at `right`; returns the look picked. `compact`: the
/// swatches alone, the name as the tooltip.
fn looks(ui: &mut Ui, t: &Tokens, right: Pos2, look: usize, bg: Color32, compact: bool) -> usize {
    let mut picked = look;
    let mut x = right.x;
    for (i, l) in LOOKS.iter().enumerate().rev() {
        let w = look_chip_width(ui, l.name, compact);
        let r = Rect::from_min_size(pos2(x - w, right.y - 13.0), vec2(w, 26.0));
        x -= w + 2.0;
        let resp = ui.interact(r, ui.id().with(("look", i)), Sense::click());
        let resp = if compact { resp.on_hover_text(l.name) } else { resp };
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
        if !compact {
            let color = if i == look { t.accent_strong } else { t.text };
            let galley = ui.painter().layout_no_wrap(l.name.to_string(), egui::FontId::proportional(12.0), color);
            ui.painter().galley(pos2(r.left() + 32.0, r.center().y - galley.size().y / 2.0), galley, color);
        }
        if resp.clicked() {
            picked = i;
        }
    }
    picked
}

/// What the empty Recent shows in `inner`: an icon, "Drop a file here, or open one" and the formats,
/// each line wrapped to the width; what doesn't fit the height goes, the formats first, then the icon.
fn drop_zone_text(ui: &Ui, t: &Tokens, inner: Rect, lit: bool) {
    let wrap = |s: &str, size: f32, color: Color32| {
        let mut job = egui::text::LayoutJob::simple(s.to_string(), egui::FontId::proportional(size), color, inner.width().max(10.0));
        job.halign = egui::Align::Center;
        ui.painter().layout_job(job)
    };
    let title = wrap(tl!("Drop a file here, or open one"), 13.5, t.text_strong);
    let formats = wrap(tl!("SVG, PDF, AI, EPS, PNG and Splinx files"), 11.5, t.text_dim);
    let (icon, gap) = (26.0, 8.0);
    let full = icon + gap + title.size().y + 4.0 + formats.size().y;
    let (show_icon, show_formats) = if full <= inner.height() {
        (true, true)
    } else if icon + gap + title.size().y <= inner.height() {
        (true, false)
    } else {
        (false, title.size().y + 4.0 + formats.size().y <= inner.height())
    };
    let h = if show_icon { icon + gap } else { 0.0 } + title.size().y + if show_formats { 4.0 + formats.size().y } else { 0.0 };
    let mut y = inner.center().y - h / 2.0;
    if show_icon {
        crate::icons::paint(
            ui,
            "file-plus",
            Rect::from_center_size(pos2(inner.center().x, y + icon / 2.0), vec2(icon, icon)),
            if lit { t.accent_strong } else { t.icon },
        );
        y += icon + gap;
    }
    let th = title.size().y;
    ui.painter().galley(pos2(inner.center().x, y), title, t.text_strong);
    if show_formats {
        ui.painter().galley(pos2(inner.center().x, y + th + 4.0), formats, t.text_dim);
    }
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
    // the side panel, icons alone in a narrow window (Home over a document with the dock open)
    let compact_side = rect.width() < COMPACT_BELOW;
    let side = Rect::from_min_size(rect.min, vec2(if compact_side { 60.0 } else { 208.0 }, rect.height()));
    ui.painter().rect_filled(side, 0.0, t.panel);
    ui.painter().line_segment([side.right_top(), side.right_bottom()], Stroke::new(1.0, t.divider));
    let mut nav: Option<&'static str> = None;
    let mut sui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(side.shrink2(vec2(if compact_side { 8.0 } else { 12.0 }, 0.0)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    sidebar(app, &mut sui, &t, st.gallery, compact_side, &mut nav);
    if nav == Some("templates") {
        st.gallery = true;
    } else if nav.is_some() {
        st.gallery = false;
    }
    // one page, laid out to the window: composer, featured templates, recent and blank
    let main = rect.with_min_x(side.right());
    let w = (main.width() - if compact_side { 40.0 } else { 72.0 }).min(1240.0);
    let x0 = main.center().x - w / 2.0;
    let top = main.top() + 28.0;
    let avail = main.height() - 56.0;
    let comp_h = 104.0;
    let gap = 18.0;
    let head = 34.0;
    // as many columns as fit cards at least MIN_CARD wide, at most six
    let ncols = (((w + gap) / (MIN_CARD + gap)).floor() as usize).clamp(2, 6);
    let cols = ncols as f32;
    let cw = (w - gap * (cols - 1.0)) / cols;
    // thumbnails as large as the height allows (two rows of cards and the lists under them)
    // as many rows of templates as fit over the recent files and blank sizes (one or two), each card as large as
    // its share of the height and its width allow
    // the Look chips between the Templates title and All templates: with their names, else their swatches alone,
    // else on a row of their own under the title
    let title = if st.gallery { tl!("All templates") } else { tl!("Templates") };
    let title_w = ui.painter().layout_no_wrap(title.to_string(), theme::serif(19.0), t.text_strong).size().x;
    let all_w = ui.painter().layout_no_wrap(tl!("All templates").to_string(), egui::FontId::proportional(12.5), t.text).size().x + 4.0;
    let room = w - all_w - 18.0 - (title_w + 20.0);
    let (compact_looks, looks_row) = if looks_width(ui, false) <= room {
        (false, false)
    } else if looks_width(ui, true) <= room {
        (true, false)
    } else {
        (looks_width(ui, false) > w, true)
    };
    let for_rows = avail - comp_h - 30.0 - head - 30.0 - head - BLANK.len() as f32 * 30.0 - if looks_row { LOOKS_ROW } else { 0.0 };
    let rows = if (for_rows - gap) / 2.0 - META >= 96.0 { 2 } else { 1 };
    let th = ((for_rows - gap * (rows as f32 - 1.0)) / rows as f32 - META).min(cw * 0.72).max(40.0);
    let mut clicked: Option<&'static str> = None;
    let mut open_mine: Option<String> = None;
    // your templates: the folder read again every few seconds (a template saved meanwhile shows up)
    if st.mine_read.is_none_or(|at| now - at > 2.0) {
        st.mine = splinx_engine::cmd::templates::mine().into_iter().map(|(n, p, _)| (n, p)).collect();
        st.mine_read = Some(now);
    }
    let mine = st.mine.clone();
    let comp = Rect::from_min_size(pos2(x0, top), vec2(w, comp_h));
    banner(app, ui, comp, &t, &mut st, now);
    // templates
    let ty = comp.bottom() + 30.0;
    heading(ui, &t, pos2(x0, ty + 22.0), title);
    let all = Rect::from_min_size(pos2(x0 + w - all_w, ty + 4.0), vec2(all_w, 24.0));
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
    let looks_at = if looks_row { pos2(x0 + w, ty + head + 14.0) } else { pos2(all.left() - 18.0, all.center().y) };
    st.look = looks(ui, &t, looks_at, st.look, bg, compact_looks);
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
    let grid_top = ty + head + if looks_row { LOOKS_ROW } else { 0.0 };
    if st.gallery {
        // every template, as many rows as it takes, smaller
        let gc = ncols;
        let gw = (w - gap * (gc as f32 - 1.0)) / gc as f32;
        let gh = ((main.bottom() - 28.0 - grid_top - gap * 2.0) / 3.0).min(gw * 0.72 + META);
        let at = |i: usize| {
            let (row, col) = (i / gc, i % gc);
            Rect::from_min_size(pos2(x0 + col as f32 * (gw + gap), grid_top + row as f32 * (gh + gap)), vec2(gw, gh))
        };
        for (i, (name, path)) in mine.iter().enumerate() {
            match mine_card(ui, &t, at(i), name, path) {
                Some(MineAction::Open) => open_mine = Some(path.clone()),
                Some(MineAction::Delete) => st.confirm_delete = Some((name.clone(), path.clone())),
                None => {}
            }
        }
        for (i, tp) in TEMPLATES.iter().enumerate() {
            let r = at(i + mine.len());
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
            .take((ncols * rows as usize).saturating_sub(mine.len().min(ncols)))
            .collect();
        let slot = |i: usize| {
            let (row, col) = (i / ncols, i % ncols);
            Rect::from_min_size(pos2(x0 + col as f32 * (cw + gap), grid_top + row as f32 * (th + META + gap)), vec2(cw, th + META))
        };
        for (i, (name, path)) in mine.iter().take(ncols).enumerate() {
            match mine_card(ui, &t, slot(i), name, path) {
                Some(MineAction::Open) => open_mine = Some(path.clone()),
                Some(MineAction::Delete) => st.confirm_delete = Some((name.clone(), path.clone())),
                None => {}
            }
        }
        for (i, tp) in order.into_iter().enumerate() {
            let r = slot(i + mine.len().min(ncols));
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
        let right_w = (w * 0.42).clamp(150.0, 300.0);
        let between = if w < 640.0 { 24.0 } else { 40.0 };
        let left_w = w - right_w - between;
        heading(ui, &t, pos2(x0, by + 22.0), tl!("Recent"));
        heading(ui, &t, pos2(x0 + left_w + between, by + 22.0), tl!("Blank"));
        let ly = by + head;
        // up to four recent files, each at least 110 points wide
        let nrecent = (((left_w + gap) / (110.0 + gap)).floor() as usize).clamp(1, 4);
        let recent: Vec<String> = crate::io::recent_files(app).iter().filter(|p| std::path::Path::new(p).exists()).take(nrecent).cloned().collect();
        let rw = (left_w - gap * (nrecent as f32 - 1.0)) / nrecent as f32;
        let rh = (main.bottom() - 28.0 - ly).min(rw * 0.72 + META).max(60.0);
        if recent.is_empty() {
            // nothing yet: a quiet place to drop a file (or click to open one), lit while files are dragged in
            let zone_h = (main.bottom() - 28.0 - ly).min(BLANK.len() as f32 * 30.0).max(48.0);
            let zone = Rect::from_min_size(pos2(x0, ly), vec2(left_w, zone_h));
            let resp = ui.interact(zone, ui.id().with("recent-drop"), Sense::click());
            let dragging = ui.input(|i| !i.raw.hovered_files.is_empty());
            let lit = dragging || resp.hovered();
            ui.painter().rect_filled(zone, CornerRadius::same(12), if lit { t.hover } else { t.panel });
            ui.painter().rect_stroke(zone, CornerRadius::same(12), Stroke::new(1.0, if dragging { t.accent } else { t.border }), StrokeKind::Inside);
            drop_zone_text(ui, &t, zone.shrink2(vec2(12.0, 8.0)), lit);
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
        // the blank sizes: rows as tall as the room allows, and in a short window (Home over a document with the
        // dock open) a list that scrolls rather than running under the status bar
        let bx = x0 + left_w + between;
        let room = (main.bottom() - 28.0 - ly).max(BLANK_ROW_MIN);
        let row_h = (room / BLANK.len() as f32).clamp(BLANK_ROW_MIN, 34.0);
        let list = Rect::from_min_size(pos2(bx, ly), vec2(right_w, room));
        let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(list).layout(egui::Layout::top_down(egui::Align::Min)));
        let mut new_preset: Option<String> = None;
        egui::ScrollArea::vertical().id_salt("home-blank").max_height(room).auto_shrink([false, true]).show(&mut lui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (k, (preset, label, size)) in BLANK.iter().enumerate() {
                let Some(s) = splinx_engine::cmd::newdoc::find(&app.session, preset) else { continue };
                let (r, resp) = ui.allocate_exact_size(vec2(right_w, row_h), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, *label));
                if resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(7), t.hover);
                }
                if k + 1 < BLANK.len() {
                    ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, t.divider));
                }
                let g = 15.0 / s.width.max(s.height) as f32;
                let glyph = Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(s.width as f32 * g, s.height as f32 * g));
                ui.painter().rect_stroke(glyph, CornerRadius::same(1), Stroke::new(1.2, t.text), StrokeKind::Inside);
                let name = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(13.0), t.text_strong);
                let dims = ui.painter().layout_no_wrap(size.to_string(), egui::FontId::proportional(11.5), t.text_dim);
                // a narrow list keeps the names and shows the sizes as tooltips
                let both = 32.0 + name.size().x + 12.0 + dims.size().x + 6.0 <= r.width();
                let dims_w = dims.size().x;
                if both {
                    ui.painter().galley(pos2(r.right() - 6.0 - dims_w, r.center().y - dims.size().y / 2.0), dims, t.text_dim);
                }
                ui.painter().galley(pos2(r.left() + 32.0, r.center().y - name.size().y / 2.0), name, t.text_strong);
                let resp = if both { resp } else { resp.on_hover_text(*size) };
                if resp.clicked() {
                    new_preset = Some(s.name.clone());
                }
            }
        });
        if let Some(name) = new_preset {
            app.run("file.new", json!({ "preset": name })).ok();
        }
    }
    confirm_delete(app, ui, &t, &mut st, now);
    undo_note(app, ui, main, &mut st, now);
    match (hover_now, st.hovered) {
        (Some(id), Some((cur, _))) if id == cur => {}
        (Some(id), _) => st.hovered = Some((id, now)),
        (None, _) => st.hovered = None,
    }
    set_state(ui, st);
    if let Some(path) = open_mine {
        app.run("template.new", json!({ "path": path })).ok();
    }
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
            // the logo at rest may stand twice the box's height
            let ys = if which.is_none() { -95.0..=285.0 } else { -10.0..=200.0 };
            assert!(r.iter().all(|p| p[0].is_finite() && p[1].is_finite() && (0.0..=560.0).contains(&p[0]) && ys.contains(&p[1])), "{which:?}");
        }
    }

    /// Home's texts at `width` × 720 (over a document with the dock open it gets the canvas's room): (text, rect).
    fn home_texts(width: f32) -> (Rect, Vec<(String, Rect)>) {
        let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(width, 720.0));
        let mut texts = vec![];
        for _ in 0..3 {
            let raw = egui::RawInput { screen_rect: Some(rect), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| show(&mut app, ui, rect));
            out.textures_delta.clear();
            texts.clear();
            fn walk(s: &egui::Shape, v: &mut Vec<(String, Rect)>) {
                match s {
                    egui::Shape::Text(t) => v.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
                    egui::Shape::Vec(x) => x.iter().for_each(|s| walk(s, v)),
                    _ => {}
                }
            }
            out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        }
        // the mark's picture shows a placeholder headless (no image loaders)
        texts.retain(|(s, r)| !s.trim().is_empty() && s != "⚠" && r.width() > 0.5);
        (rect, texts)
    }

    /// At every width, from Home over a document in a 1000-point window up to a wide screen, no text runs into
    /// another (the Look chips never sit on "Templates", the drop note stays in its box) or out of the window.
    #[test]
    fn home_lays_out_without_overlaps_at_any_width() {
        for width in [560.0, 700.0, 860.0, 1000.0, 1440.0] {
            let (rect, texts) = home_texts(width);
            assert!(texts.iter().any(|(s, _)| s == "Templates"), "{width}: {texts:?}");
            for (i, (a, ra)) in texts.iter().enumerate() {
                assert!(rect.expand(0.5).contains_rect(*ra), "{width}: {a:?} at {ra:?} leaves Home");
                for (b, rb) in &texts[i + 1..] {
                    assert!(!ra.shrink(1.0).intersects(rb.shrink(1.0)), "{width}: {a:?} {ra:?} overlaps {b:?} {rb:?}");
                }
            }
        }
    }

    /// The Blank list in a short Home (760 × 560 with the dock open leaves Home about 384 × 470): no row runs out
    /// of Home, and the wheel brings the last size into view.
    #[test]
    fn the_blank_list_scrolls_in_a_short_window() {
        for size in [vec2(384.0, 470.0), vec2(560.0, 440.0)] {
            let mut app = SplinxApp::new(splinx_engine::Session::new(), Default::default());
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            ctx.all_styles_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
            let rect = Rect::from_min_size(Pos2::ZERO, size);
            let labels: Vec<&str> = BLANK.iter().map(|b| b.1).collect();
            // each Blank label: (text, its rect, the rect it shows in)
            let mut frame = |events: Vec<egui::Event>, time: f64| {
                let raw = egui::RawInput { screen_rect: Some(rect), events, time: Some(time), ..Default::default() };
                let mut out = ctx.run_ui(raw, |ui| show(&mut app, ui, rect));
                out.textures_delta.clear();
                let mut v = vec![];
                for c in &out.shapes {
                    if let egui::Shape::Text(t) = &c.shape
                        && labels.contains(&t.galley.text())
                    {
                        v.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()), c.clip_rect));
                    }
                }
                v
            };
            frame(vec![], 0.0);
            let mut rows = frame(vec![], 0.1);
            assert_eq!(rows.len(), BLANK.len(), "{size:?}: {rows:?}");
            for (s, r, clip) in &rows {
                assert!(
                    !clip.intersects(*r) || rect.contains_rect(clip.intersect(*r)),
                    "{size:?}: {s:?} at {r:?} (shown in {clip:?}) runs out of Home"
                );
            }
            let (_, first, _) = &rows[0];
            let last = |rows: &[(String, Rect, Rect)]| rows.iter().find(|x| x.0 == BLANK[BLANK.len() - 1].1).map(|x| (x.1, x.2)).unwrap();
            if !last(&rows).1.contains_rect(last(&rows).0) {
                let at = first.center();
                for i in 0..6 {
                    let ev = vec![
                        egui::Event::PointerMoved(at),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: vec2(0.0, -120.0),
                            phase: egui::TouchPhase::Move,
                            modifiers: Default::default(),
                        },
                    ];
                    frame(ev, 1.0 + i as f64 * 0.1);
                }
                rows = frame(vec![], 3.0);
            }
            let (r, clip) = last(&rows);
            assert!(clip.contains_rect(r) && rect.contains_rect(r), "{size:?}: the last size {r:?} stays hidden (shown in {clip:?})");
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
