use super::*;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

fn bw() -> TraceParams {
    TraceParams { ignore_white: true, ..TraceParams::default() }
}

fn disc(size: u32, cx: f64, cy: f64, r: f64) -> Raster {
    Raster::from_fn(size, size, |x, y| {
        let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
        if dx * dx + dy * dy <= r * r { BLACK } else { WHITE }
    })
}

/// Net filled area (outer contours positive, holes negative).
fn net_area(p: &splinx_geom::PathData) -> f64 {
    p.subpaths.iter().map(|s| s.area()).sum()
}

#[test]
fn black_disc_is_one_closed_path_with_disc_area() {
    let r = 80.0;
    let res = trace(&disc(200, 100.0, 100.0, r), &bw());
    assert_eq!(res.paths.len(), 1);
    let p = &res.paths[0];
    assert_eq!(p.path.subpaths.len(), 1);
    assert!(p.path.subpaths[0].closed);
    assert_eq!(p.color, [0, 0, 0]);
    let want = std::f64::consts::PI * r * r;
    let got = net_area(&p.path);
    assert!((got - want).abs() / want < 0.03, "area {got} vs {want}");
    // Curves, not a pixel staircase.
    assert!(p.path.anchor_count() < 40, "anchors {}", p.path.anchor_count());
}

#[test]
fn small_disc_area_within_tolerance() {
    let r = 20.0;
    let res = trace(&disc(64, 32.0, 32.0, r), &bw());
    assert_eq!(res.paths.len(), 1);
    let want = std::f64::consts::PI * r * r;
    let got = net_area(&res.paths[0].path);
    assert!((got - want).abs() / want < 0.03, "area {got} vs {want}");
}

#[test]
fn ring_has_outer_and_hole() {
    let img = Raster::from_fn(200, 200, |x, y| {
        let d2 = (x as f64 + 0.5 - 100.0).powi(2) + (y as f64 + 0.5 - 100.0).powi(2);
        if (40.0 * 40.0..=80.0 * 80.0).contains(&d2) { BLACK } else { WHITE }
    });
    let res = trace(&img, &bw());
    assert_eq!(res.paths.len(), 1);
    assert_eq!(res.paths[0].path.subpaths.len(), 2);
    let want = std::f64::consts::PI * (80.0f64.powi(2) - 40.0f64.powi(2));
    let got = net_area(&res.paths[0].path);
    assert!((got - want).abs() / want < 0.03, "area {got} vs {want}");
    // Opposite orientations → fills the same under non-zero.
    let a: Vec<f64> = res.paths[0].path.subpaths.iter().map(|s| s.area()).collect();
    assert!(a[0] * a[1] < 0.0);
}

#[test]
fn stripes_give_one_path_per_stripe() {
    // 5 black stripes, 10 px wide, separated by 10 px of white.
    let img = Raster::from_fn(100, 60, |x, _| if (x / 10) % 2 == 0 { BLACK } else { WHITE });
    let res = trace(&img, &bw());
    assert_eq!(res.paths.len(), 5);
    for p in &res.paths {
        let a = net_area(&p.path);
        assert!((a - 600.0).abs() < 1.0, "stripe area {a}");
        assert_eq!(p.path.anchor_count(), 4, "rectangles keep their 4 corners");
    }
}

#[test]
fn two_colour_stripes_without_ignore_white_trace_both_colours() {
    let img = Raster::from_fn(100, 60, |x, _| if (x / 10) % 2 == 0 { BLACK } else { WHITE });
    let res = trace(&img, &TraceParams::default());
    assert_eq!(res.paths.len(), 10);
    assert_eq!(res.palette.len(), 2);
    let total: f64 = res.paths.iter().map(|p| net_area(&p.path)).sum();
    assert!((total - 6000.0).abs() < 2.0);
}

#[test]
fn noise_removal_drops_speckles() {
    let img = Raster::from_fn(100, 100, |x, y| {
        let square = (20..60).contains(&x) && (20..60).contains(&y);
        let speck = (x % 13 == 3 && y % 11 == 5) && !(15..65).contains(&x);
        if square || speck { BLACK } else { WHITE }
    });
    let noisy = trace(&img, &TraceParams { noise: 0, ..bw() });
    assert!(noisy.paths.len() > 10, "{} paths", noisy.paths.len());
    let clean = trace(&img, &TraceParams { noise: 10, ..bw() });
    assert_eq!(clean.paths.len(), 1);
    assert!((net_area(&clean.paths[0].path) - 1600.0).abs() < 1.0);
}

#[test]
fn noise_removal_fills_pinholes() {
    let img = Raster::from_fn(60, 60, |x, y| {
        let square = (10..50).contains(&x) && (10..50).contains(&y);
        let hole = x == 30 && y == 30;
        if square && !hole { BLACK } else { WHITE }
    });
    let res = trace(&img, &TraceParams { noise: 4, ..bw() });
    assert_eq!(res.paths.len(), 1);
    assert_eq!(res.paths[0].path.subpaths.len(), 1);
}

#[test]
fn diagonal_pixels_stay_separate() {
    let img = Raster::from_fn(4, 4, |x, y| if (x, y) == (1, 1) || (x, y) == (2, 2) { BLACK } else { WHITE });
    let res = trace(&img, &TraceParams { noise: 0, ..bw() });
    assert_eq!(res.paths.len(), 2);
}

#[test]
fn contour_loops_are_consistent() {
    let mask = vec![true, true, true, true, false, true, true, true, true];
    let comps = trace_mask(&mask, 3, 3);
    assert_eq!(comps.len(), 1);
    assert_eq!(comps[0].pixels, 8);
    assert_eq!(comps[0].outer.area2, 18);
    assert_eq!(comps[0].holes.len(), 1);
    assert_eq!(comps[0].holes[0].area2, -2);
}

#[test]
fn color_mode_palette_size_matches_request() {
    let quad = |x: u32, y: u32| match (x < 50, y < 50) {
        (true, true) => [220, 30, 30, 255],
        (false, true) => [30, 200, 40, 255],
        (true, false) => [30, 40, 210, 255],
        (false, false) => [240, 220, 20, 255],
    };
    let img = Raster::from_fn(100, 100, quad);
    let p4 = trace(&img, &TraceParams { mode: Mode::Color, colors: 4, ..TraceParams::default() });
    assert_eq!(p4.palette.len(), 4);
    assert_eq!(p4.paths.len(), 4);
    let p2 = trace(&img, &TraceParams { mode: Mode::Color, colors: 2, ..TraceParams::default() });
    assert_eq!(p2.palette.len(), 2);
    // Palette colours are close to the originals.
    assert!(p4.palette.iter().any(|c| c[0] > 200 && c[1] < 60 && c[2] < 60));
}

#[test]
fn color_mode_gradient_uses_at_most_n_colors() {
    let img = Raster::from_fn(128, 32, |x, _| [(x * 2) as u8, 255 - (x * 2) as u8, 128, 255]);
    for n in [3, 6, 16] {
        let q = quantize(&img, &TraceParams { mode: Mode::Color, colors: n, ..TraceParams::default() });
        assert!(q.palette.len() <= n as usize && q.palette.len() >= 2, "n={n}: {}", q.palette.len());
    }
}

#[test]
fn grayscale_levels() {
    let img = Raster::from_fn(256, 8, |x, _| [x as u8, x as u8, x as u8, 255]);
    let q = quantize(&img, &TraceParams { mode: Mode::Grayscale, colors: 4, ..TraceParams::default() });
    assert_eq!(q.palette.len(), 4);
    assert!(q.palette.iter().all(|c| c[0] == c[1] && c[1] == c[2]));
    let res = trace(&img, &TraceParams { mode: Mode::Grayscale, colors: 4, noise: 0, ..TraceParams::default() });
    assert_eq!(res.paths.len(), 4);
}

#[test]
fn overlapping_layers_stack() {
    // White background with a black square: overlapping → bottom layer covers everything.
    let img = Raster::from_fn(50, 50, |x, y| if (10..30).contains(&x) && (10..30).contains(&y) { BLACK } else { WHITE });
    let ab = trace(&img, &TraceParams::default());
    let ov = trace(&img, &TraceParams { method: Method::Overlapping, ..TraceParams::default() });
    assert_eq!(ab.paths.len(), 2);
    assert_eq!(ov.paths.len(), 2);
    // Abutting: white has a hole; overlapping: white is a full rectangle underneath.
    assert_eq!(ab.paths[0].path.subpaths.len(), 2);
    assert_eq!(ov.paths[0].path.subpaths.len(), 1);
    assert!((net_area(&ov.paths[0].path) - 2500.0).abs() < 1.0);
    assert_eq!(ov.paths[1].color, [0, 0, 0]);
}

#[test]
fn transparent_pixels_are_not_traced() {
    let img = Raster::from_fn(40, 40, |x, _| if x < 20 { [0, 0, 0, 0] } else { BLACK });
    let res = trace(&img, &TraceParams::default());
    assert_eq!(res.paths.len(), 1);
    assert!((net_area(&res.paths[0].path) - 800.0).abs() < 1.0);
}

#[test]
fn threshold_controls_black_and_white() {
    let img = Raster::from_fn(40, 40, |x, _| if x < 20 { [100, 100, 100, 255] } else { WHITE });
    assert_eq!(trace(&img, &TraceParams { threshold: 128, ..bw() }).paths.len(), 1);
    assert_eq!(trace(&img, &TraceParams { threshold: 90, ..bw() }).paths.len(), 0);
}

#[test]
fn fidelity_changes_anchor_count() {
    let img = Raster::from_fn(200, 200, |x, y| {
        let t = (y as f64 / 12.0).sin() * 20.0 + 100.0;
        if (x as f64) < t { BLACK } else { WHITE }
    });
    let lo = trace(&img, &TraceParams { paths: 0.0, ..bw() }).anchor_count();
    let hi = trace(&img, &TraceParams { paths: 100.0, ..bw() }).anchor_count();
    assert!(hi >= lo, "hi {hi} lo {lo}");
}

#[test]
fn snap_curves_to_lines_straightens_near_lines() {
    // A slightly jagged, almost straight edge.
    let img = Raster::from_fn(200, 100, |x, y| if y as f64 > 30.0 + (x as f64 * 0.05) + if x % 37 < 2 { 1.0 } else { 0.0 } { BLACK } else { WHITE });
    let res = trace(&img, &TraceParams { snap_curves_to_lines: true, ..bw() });
    let sp = &res.paths[0].path.subpaths[0];
    let curves = (0..sp.segment_count()).filter(|&i| !sp.segment_is_line(i)).count();
    assert_eq!(curves, 0, "{sp:?}");
}

#[test]
fn presets_resolve() {
    assert_eq!(presets().len(), 14);
    for n in PRESET_NAMES {
        assert!(preset(n).is_some(), "{n}");
    }
    assert!(preset("[Default]").is_some());
    assert_eq!(preset("16 colors").unwrap().colors, 16);
    assert_eq!(preset("Shades of Gray").unwrap().mode, Mode::Grayscale);
    assert!(preset("nope").is_none());
}

#[test]
fn params_json_roundtrip_and_partial() {
    let p = preset("6 Colors").unwrap();
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(v["mode"], "color");
    let back: TraceParams = serde_json::from_value(v).unwrap();
    assert_eq!(back, p);
    let partial: TraceParams = serde_json::from_value(serde_json::json!({"threshold": 90, "ignoreWhite": true})).unwrap();
    assert_eq!(partial.threshold, 90);
    assert!(partial.ignore_white);
    assert_eq!(partial.mode, Mode::BlackAndWhite);
}

#[test]
fn decode_png() {
    let img = disc(32, 16.0, 16.0, 10.0);
    let bytes = img.encode_png();
    let r = Raster::decode(&bytes).unwrap();
    assert_eq!(r, img);
    assert!(Raster::decode(b"not an image").is_err());
}

#[test]
fn all_presets_trace_a_colour_image() {
    let img = Raster::from_fn(64, 64, |x, y| [(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8, 255]);
    for (name, p) in presets() {
        let r = trace(&img, &p);
        assert!(!r.paths.is_empty() || p.ignore_white, "{name}");
        for tp in &r.paths {
            assert!(tp.path.subpaths.iter().all(|s| s.closed && s.anchors.iter().all(|a| a.p.x.is_finite())));
        }
    }
}

#[test]
#[ignore = "timing; run with --release --ignored"]
fn timing_1000x1000_bw_under_300ms() {
    let img = Raster::from_fn(1000, 1000, |x, y| {
        let (fx, fy) = (x as f64, y as f64);
        let v = (fx / 37.0).sin() * (fy / 23.0).cos() + ((fx + fy) / 91.0).sin() * 0.5;
        if v > 0.2 { BLACK } else { WHITE }
    });
    let t = std::time::Instant::now();
    let res = trace(&img, &TraceParams { ignore_white: true, ..TraceParams::default() });
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    eprintln!("1000x1000 B&W: {} paths, {} anchors in {ms:.1} ms", res.paths.len(), res.anchor_count());
    assert!(!res.paths.is_empty());
    assert!(ms < 300.0, "{ms} ms");
}

/// SVG of a trace result (pixel coordinates).
fn to_svg(res: &TraceResult, w: u32, h: u32) -> String {
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n");
    for p in &res.paths {
        let [r, g, b] = p.color;
        s += &format!("<path fill=\"#{r:02x}{g:02x}{b:02x}\" d=\"{}\"/>\n", p.path.to_bezpath().to_svg());
    }
    s + "</svg>\n"
}

#[test]
#[ignore = "dev harness: TRACE_IN=png TRACE_OUT=svg [TRACE_PRESET=name] [TRACE_PARAMS=json] cargo test --release -p splinx-trace trace_file -- --ignored"]
fn trace_file() {
    let (Ok(input), Ok(output)) = (std::env::var("TRACE_IN"), std::env::var("TRACE_OUT")) else { return };
    let img = Raster::decode(&std::fs::read(input).unwrap()).unwrap();
    let mut params = preset(&std::env::var("TRACE_PRESET").unwrap_or("Default".into())).unwrap();
    if let Ok(over) = std::env::var("TRACE_PARAMS")
        && !over.is_empty()
    {
        let mut v = serde_json::to_value(&params).unwrap();
        for (k, x) in serde_json::from_str::<serde_json::Value>(&over).unwrap().as_object().unwrap() {
            v[k] = x.clone();
        }
        params = serde_json::from_value(v).unwrap();
    }
    let t = std::time::Instant::now();
    let res = trace(&img, &params);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let curves: usize = res.paths.iter().map(|p| p.path.subpaths.iter().map(|s| s.segment_count()).sum::<usize>()).sum();
    eprintln!("{} paths, {} anchors, {curves} segments, {} colours in {ms:.0} ms", res.paths.len(), res.anchor_count(), res.palette.len());
    std::fs::write(output, to_svg(&res, img.width, img.height)).unwrap();
}

// ---------- curve fitting, staircase removal, layering ----------

/// Rasterize a trace result (non-zero fill, `ss`×`ss` samples per pixel, painter's order) into
/// RGBA; unpainted samples stay transparent.
fn rasterize(res: &TraceResult, w: u32, h: u32, ss: u32) -> Raster {
    let (sw, sh) = (w * ss, h * ss);
    let mut buf = vec![[0u8; 4]; (sw * sh) as usize];
    for p in &res.paths {
        // Flatten to edges in sample space.
        let mut edges: Vec<(f64, f64, f64, f64)> = Vec::new();
        for sp in &p.path.subpaths {
            let mut pts: Vec<splinx_geom::Point> = Vec::new();
            splinx_geom::kurbo::flatten(splinx_geom::PathData::single(sp.clone()).to_bezpath(), 0.05, |el| match el {
                splinx_geom::PathEl::MoveTo(q) | splinx_geom::PathEl::LineTo(q) => pts.push(q),
                _ => {}
            });
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                edges.push((a.x * ss as f64, a.y * ss as f64, b.x * ss as f64, b.y * ss as f64));
            }
        }
        for sy in 0..sh {
            let yc = sy as f64 + 0.5;
            let mut xs: Vec<(f64, i32)> = edges
                .iter()
                .filter(|e| (e.1 <= yc) != (e.3 <= yc))
                .map(|e| (e.0 + (yc - e.1) / (e.3 - e.1) * (e.2 - e.0), if e.3 > e.1 { 1 } else { -1 }))
                .collect();
            xs.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut wind = 0;
            for k in 0..xs.len() {
                wind += xs[k].1;
                if wind != 0 && k + 1 < xs.len() {
                    let x0 = (xs[k].0 - 0.5).ceil().max(0.0) as u32;
                    let x1 = ((xs[k + 1].0 - 0.5).ceil().max(0.0) as u32).min(sw);
                    for sx in x0..x1 {
                        buf[(sy * sw + sx) as usize] = [p.color[0], p.color[1], p.color[2], 255];
                    }
                }
            }
        }
    }
    // Box-filter down to pixels.
    Raster::from_fn(w, h, |x, y| {
        let mut s = [0u32; 4];
        for dy in 0..ss {
            for dx in 0..ss {
                let c = buf[((y * ss + dy) * sw + x * ss + dx) as usize];
                for k in 0..4 {
                    s[k] += c[k] as u32;
                }
            }
        }
        s.map(|v| (v / (ss * ss)) as u8)
    })
}

/// Mean absolute RGB error (0–255) and the fraction of opaque input pixels left uncovered.
fn trace_error(img: &Raster, res: &TraceResult) -> (f64, f64) {
    let r = rasterize(res, img.width, img.height, 4);
    let (mut err, mut gaps, mut n) = (0.0, 0usize, 0usize);
    for y in 0..img.height {
        for x in 0..img.width {
            let (a, b) = (img.pixel(x, y), r.pixel(x, y));
            if a[3] < 128 {
                continue;
            }
            n += 1;
            err += (0..3).map(|k| (a[k] as f64 - b[k] as f64).abs()).sum::<f64>() / 3.0;
            if b[3] < 250 {
                gaps += 1;
            }
        }
    }
    (err / n.max(1) as f64, gaps as f64 / n.max(1) as f64)
}

/// An anti-aliased test illustration: shapes on a dark background, with a hairline and a soft
/// two-tone shading.
fn logo_like(size: u32) -> Raster {
    let s = size as f64;
    let ss = 4;
    let sample = |x: f64, y: f64| -> [f64; 3] {
        let (dx, dy) = (x - 0.38 * s, y - 0.45 * s);
        let in_disc = dx * dx + dy * dy < (0.28 * s).powi(2);
        let in_rect = (0.55 * s..0.9 * s).contains(&x) && (0.15 * s..0.55 * s).contains(&y);
        // A diagonal line ~2 px wide.
        let line = ((y - 0.75 * s) - 0.3 * (x - 0.1 * s)).abs() < 1.1 && (0.1 * s..0.9 * s).contains(&x);
        let in_tri = y > 0.65 * s && y < 0.95 * s && (x - 0.75 * s).abs() < (y - 0.65 * s) * 0.6;
        if line {
            [120.0, 200.0, 255.0]
        } else if in_disc {
            if y < 0.45 * s { [60.0, 90.0, 230.0] } else { [40.0, 60.0, 200.0] }
        } else if in_rect {
            [230.0, 180.0, 40.0]
        } else if in_tri {
            [200.0, 40.0, 60.0]
        } else {
            [18.0, 22.0, 58.0]
        }
    };
    Raster::from_fn(size, size, |x, y| {
        let mut acc = [0.0; 3];
        for j in 0..ss {
            for i in 0..ss {
                let c = sample(x as f64 + (i as f64 + 0.5) / ss as f64, y as f64 + (j as f64 + 0.5) / ss as f64);
                for k in 0..3 {
                    acc[k] += c[k];
                }
            }
        }
        let n = (ss * ss) as f64;
        [(acc[0] / n) as u8, (acc[1] / n) as u8, (acc[2] / n) as u8, 255]
    })
}

fn segments(r: &TraceResult) -> usize {
    r.paths.iter().map(|p| p.path.subpaths.iter().map(|s| s.segment_count()).sum::<usize>()).sum()
}

#[test]
fn fits_a_known_bezier_within_tolerance() {
    use splinx_geom::{CubicBez, ParamCurve, Point};
    let c = CubicBez::new(Point::new(0.0, 0.0), Point::new(30.0, 60.0), Point::new(90.0, -20.0), Point::new(120.0, 40.0));
    let pts: Vec<Point> = (0..=200).map(|i| c.eval(i as f64 / 200.0)).collect();
    let tol = 0.25;
    let fit = fit::fit_polyline(&pts, tol);
    assert!(fit.len() <= 2, "{} curves for one cubic", fit.len());
    // Every sample is within tolerance of the fitted curves, and vice versa.
    let near = |p: Point, curves: &[CubicBez]| {
        curves.iter().map(|k| (0..=400).map(|i| k.eval(i as f64 / 400.0).distance(p)).fold(f64::MAX, f64::min)).fold(f64::MAX, f64::min)
    };
    for p in &pts {
        assert!(near(*p, &fit) <= tol * 1.5, "sample {p:?} off by {}", near(*p, &fit));
    }
    for k in &fit {
        for i in 0..=20 {
            let q = k.eval(i as f64 / 20.0);
            assert!(near(q, &[c]) <= tol * 1.5);
        }
    }
    // A straight run is one line.
    let line: Vec<Point> = (0..50).map(|i| Point::new(i as f64, 0.5 * i as f64)).collect();
    let f = fit::fit_polyline(&line, tol);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].p1, f[0].p0);
}

#[test]
fn pixelated_circle_becomes_a_few_smooth_curves() {
    let (cx, r) = (100.0, 70.0);
    let res = trace(&disc(200, cx, cx, r), &TraceParams { paths: 90.0, ..bw() });
    assert_eq!(res.paths.len(), 1);
    let sp = &res.paths[0].path.subpaths[0];
    assert!(sp.segment_count() <= 10, "{} segments", sp.segment_count());
    assert!(sp.anchors.iter().all(|a| a.kind == splinx_geom::AnchorKind::Smooth), "no corners on a circle: {sp:?}");
    // The curve stays close to the true circle.
    let bez = splinx_geom::PathData::single(sp.clone()).to_bezpath();
    let mut worst: f64 = 0.0;
    splinx_geom::kurbo::flatten(bez, 0.01, |el| {
        if let splinx_geom::PathEl::LineTo(p) | splinx_geom::PathEl::MoveTo(p) = el {
            worst = worst.max(((p.x - cx).hypot(p.y - cx) - r).abs());
        }
    });
    assert!(worst < 0.75, "max radial error {worst}");
}

#[test]
fn diamond_keeps_its_four_corners() {
    // A square rotated 45°: four staircase edges meeting at sharp corners.
    let img = Raster::from_fn(120, 120, |x, y| {
        let (dx, dy) = ((x as f64 + 0.5 - 60.0).abs(), (y as f64 + 0.5 - 60.0).abs());
        if dx + dy < 45.0 { BLACK } else { WHITE }
    });
    let res = trace(&img, &bw());
    let sp = &res.paths[0].path.subpaths[0];
    assert_eq!(sp.anchors.len(), 4, "{sp:?}");
    for a in &sp.anchors {
        let d = [(60.0, 15.0), (105.0, 60.0), (60.0, 105.0), (15.0, 60.0)]
            .iter()
            .map(|&(x, y)| a.p.distance(splinx_geom::Point::new(x, y)))
            .fold(f64::MAX, f64::min);
        assert!(d < 1.5, "corner {a:?} is {d} px off");
        assert_eq!(a.kind, splinx_geom::AnchorKind::Corner);
    }
    // Fewer corners asked for: the diamond's edges still don't grow wiggles.
    let soft = trace(&img, &TraceParams { corners: 0.0, ..bw() });
    assert!(soft.paths[0].path.subpaths[0].anchors.len() <= 8);
}

#[test]
fn shallow_staircase_is_one_straight_edge() {
    // A half-plane with a 1:7 slope: the pixel boundary is a staircase of 7-pixel runs.
    let img = Raster::from_fn(140, 60, |x, y| if (y as f64) > 10.0 + x as f64 / 7.0 { BLACK } else { WHITE });
    let res = trace(&img, &bw());
    let sp = &res.paths[0].path.subpaths[0];
    // Quadrilateral (sloped top + three image edges), no staircase.
    assert!(sp.anchors.len() <= 5, "{} anchors: {sp:?}", sp.anchors.len());
}

#[test]
fn thin_lines_survive() {
    // 1 px and 2 px wide lines.
    let img = Raster::from_fn(80, 40, |x, y| if (y == 10 || y == 25 || y == 26) && (10..70).contains(&x) { BLACK } else { WHITE });
    let res = trace(&img, &TraceParams { noise: 4, ..bw() });
    assert_eq!(res.paths.len(), 2);
    let mut areas: Vec<f64> = res.paths.iter().map(|p| net_area(&p.path)).collect();
    areas.sort_by(f64::total_cmp);
    assert!((areas[0] - 60.0).abs() < 8.0, "1 px line area {}", areas[0]);
    assert!((areas[1] - 120.0).abs() < 8.0, "2 px line area {}", areas[1]);
}

#[test]
fn stacked_color_trace_reproduces_the_image_without_gaps() {
    let img = logo_like(160);
    let params =
        TraceParams { mode: Mode::Color, colors: 16, paths: 90.0, corners: 55.0, noise: 6, method: Method::Overlapping, ..TraceParams::default() };
    let res = trace(&img, &params);
    let (err, gaps) = trace_error(&img, &res);
    assert!(gaps == 0.0, "uncovered fraction {gaps}");
    assert!(err < 4.0, "mean error {err}");
    assert!(res.paths.len() <= 12, "{} shapes for 6 colour areas", res.paths.len());
    assert!(segments(&res) < 120, "{} segments", segments(&res));
    // Stacked: the first (bottom) shape is the whole background.
    assert!((net_area(&res.paths[0].path) - 160.0 * 160.0).abs() < 1.0);
    // Cutout covers the image too, with shapes side by side.
    let cut = trace(&img, &TraceParams { method: Method::Abutting, ..params.clone() });
    let (err_c, _) = trace_error(&img, &cut);
    assert!(err_c < 6.0, "cutout mean error {err_c}");
    let total: f64 = cut.paths.iter().map(|p| net_area(&p.path)).sum();
    assert!((total - 160.0 * 160.0).abs() / (160.0 * 160.0) < 0.02, "cutout area {total}");
}

#[test]
fn full_tone_keeps_region_colours_and_limited_caps_them() {
    let img = Raster::from_fn(120, 40, |x, _| [(x * 2) as u8, 80, 200 - x as u8, 255]);
    let lim = trace(&img, &TraceParams { mode: Mode::Color, colors: 4, noise: 1, ..TraceParams::default() });
    assert!(lim.palette.len() <= 4, "{}", lim.palette.len());
    let full = trace(
        &img,
        &TraceParams { mode: Mode::Color, colors: 4, noise: 1, palette: Palette::FullTone, layer_difference: 6.0, ..TraceParams::default() },
    );
    assert!(full.palette.len() > 4, "{}", full.palette.len());
    let p: TraceParams = serde_json::from_value(serde_json::json!({"mode": "color", "palette": "fullTone", "layering": "stacked"})).unwrap();
    assert_eq!((p.palette, p.method), (Palette::FullTone, Method::Overlapping));
    let p: TraceParams = serde_json::from_value(serde_json::json!({"method": "cutout"})).unwrap();
    assert_eq!(p.method, Method::Abutting);
}

#[test]
fn speckle_filter_drops_small_colour_specks() {
    // A flat background with a big square and 2×2 specks of a third colour.
    let img = Raster::from_fn(100, 100, |x, y| {
        if (30..70).contains(&x) && (30..70).contains(&y) {
            [220, 60, 40, 255]
        } else if x % 10 < 2 && y % 10 < 2 {
            [40, 200, 90, 255]
        } else {
            [20, 30, 80, 255]
        }
    });
    let base = TraceParams { mode: Mode::Color, colors: 8, method: Method::Overlapping, ..TraceParams::default() };
    let noisy = trace(&img, &TraceParams { noise: 2, ..base.clone() });
    assert!(noisy.paths.len() > 50, "{} paths", noisy.paths.len());
    let clean = trace(&img, &TraceParams { noise: 5, ..base });
    assert_eq!(clean.paths.len(), 2, "{:?}", clean.paths.iter().map(|p| p.color).collect::<Vec<_>>());
}

#[test]
fn antialiased_edges_leave_no_slivers() {
    // A disc anti-aliased onto a contrasting background: two shapes, not rings of edge colours.
    let img = logo_like(120);
    let res = trace(&img, &TraceParams { mode: Mode::Color, colors: 30, noise: 4, method: Method::Overlapping, ..TraceParams::default() });
    assert!(res.paths.len() <= 12, "{} shapes", res.paths.len());
}

#[test]
fn huge_images_are_traced_at_reduced_resolution() {
    let img = disc(300, 150.0, 150.0, 100.0);
    let res = trace_capped(&img, &bw(), 10_000);
    assert_eq!(res.paths.len(), 1);
    let want = std::f64::consts::PI * 100.0 * 100.0;
    let got = net_area(&res.paths[0].path);
    assert!((got - want).abs() / want < 0.05, "area {got} vs {want}");
}

#[test]
fn shape_count_is_capped() {
    // Two-colour 1 px checkerboard: every pixel is its own region.
    let key: Vec<u32> = (0..64 * 64).map(|i| ((i % 64) + (i / 64)) as u32 % 2).collect();
    let opts = cluster::ClusterOptions { speckle: 1, layer_difference: 0.0, exact_colors: true, max_layers: 10 };
    let l = cluster::cluster(&key, 64, 64, |i| if key[i] == 0 { [0; 3] } else { [255; 3] }, &opts);
    assert!(l.layers.len() <= 11, "{}", l.layers.len());
    assert!(l.owner.iter().all(|&o| (o as usize) < l.layers.len()));
}

/// 64 cases, unless `PROPTEST_CASES` asks for more.
fn prop_config() -> proptest::prelude::ProptestConfig {
    let mut c = proptest::prelude::ProptestConfig { failure_persistence: None, ..Default::default() };
    if std::env::var_os("PROPTEST_CASES").is_none() {
        c.cases = 64;
    }
    c
}

proptest::proptest! {
    #![proptest_config(prop_config())]

    /// Arbitrary small images and parameters: no panic, finite and bounded output.
    #[test]
    fn arbitrary_images_trace_safely(
        w in 1u32..20,
        h in 1u32..20,
        pal in proptest::collection::vec(proptest::prelude::any::<[u8; 4]>(), 1..6),
        picks in proptest::collection::vec(0usize..6, 400),
        mode in 0u8..3,
        colors in 0u32..300,
        paths in -10.0f64..120.0,
        corners in -10.0f64..120.0,
        noise in 0u32..50,
        stacked in proptest::prelude::any::<bool>(),
        full in proptest::prelude::any::<bool>(),
        ignore_white in proptest::prelude::any::<bool>(),
        snap in proptest::prelude::any::<bool>(),
        ld in -5.0f64..300.0,
    ) {
        let img = Raster::from_fn(w, h, |x, y| pal[picks[(y * w + x) as usize % picks.len()] % pal.len()]);
        let params = TraceParams {
            mode: [Mode::BlackAndWhite, Mode::Grayscale, Mode::Color][mode as usize],
            colors,
            paths,
            corners,
            noise,
            method: if stacked { Method::Overlapping } else { Method::Abutting },
            palette: if full { Palette::FullTone } else { Palette::Limited },
            layer_difference: ld,
            ignore_white,
            snap_curves_to_lines: snap,
            ..TraceParams::default()
        };
        let res = trace(&img, &params);
        proptest::prop_assert!(res.paths.len() <= (w * h) as usize);
        proptest::prop_assert!(res.anchor_count() <= 8 * ((w + 1) * (h + 1)) as usize);
        for p in &res.paths {
            for sp in &p.path.subpaths {
                proptest::prop_assert!(sp.closed);
                for a in &sp.anchors {
                    for q in [a.p, a.h_in, a.h_out] {
                        proptest::prop_assert!(q.x.is_finite() && q.y.is_finite());
                        proptest::prop_assert!(q.x > -2.0 * w as f64 - 2.0 && q.x < 3.0 * w as f64 + 2.0, "{q:?}");
                        proptest::prop_assert!(q.y > -2.0 * h as f64 - 2.0 && q.y < 3.0 * h as f64 + 2.0, "{q:?}");
                    }
                }
            }
        }
    }
}

// ---------- shared boundaries, background removal, presets ----------

/// Flat-colour synthetic logo (anti-aliased): a rounded badge with a ring, a triangle, a wave
/// and a star, six colour areas in total.
fn flat_logo(size: u32) -> Raster {
    let s = size as f64;
    let ss = 4;
    let star = |x: f64, y: f64| {
        let (cx, cy, r0, r1) = (0.72 * s, 0.68 * s, 0.11 * s, 0.045 * s);
        let pts: Vec<(f64, f64)> = (0..10)
            .map(|k| {
                let a = -std::f64::consts::FRAC_PI_2 + k as f64 * std::f64::consts::PI / 5.0;
                let r = if k % 2 == 0 { r0 } else { r1 };
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        let mut inside = false;
        for k in 0..10 {
            let (a, b) = (pts[k], pts[(k + 1) % 10]);
            if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                inside = !inside;
            }
        }
        inside
    };
    let sample = |x: f64, y: f64| -> [f64; 3] {
        let d = ((x - 0.4 * s).powi(2) + (y - 0.42 * s).powi(2)).sqrt();
        let (bx, by) = ((x - 0.5 * s).abs() - 0.32 * s, (y - 0.5 * s).abs() - 0.32 * s);
        let badge = bx.max(0.0).hypot(by.max(0.0)) + bx.max(by).min(0.0) < 0.1 * s;
        if star(x, y) || !badge {
            [255.0, 255.0, 255.0]
        } else if (0.1 * s..0.22 * s).contains(&d) {
            [242.0, 182.0, 50.0]
        } else if x > 0.6 * s && y < 0.4 * s && y > 0.15 * s && x - 0.6 * s > y - 0.15 * s {
            [226.0, 69.0, 60.0]
        } else if y > 0.78 * s + 0.04 * s * (x / s * 9.0).sin() && y < 0.86 * s + 0.04 * s * (x / s * 9.0).sin() {
            [79.0, 195.0, 247.0]
        } else {
            [27.0, 42.0, 107.0]
        }
    };
    Raster::from_fn(size, size, |x, y| {
        let mut acc = [0.0; 3];
        for j in 0..ss {
            for i in 0..ss {
                let c = sample(x as f64 + (i as f64 + 0.5) / ss as f64, y as f64 + (j as f64 + 0.5) / ss as f64);
                for k in 0..3 {
                    acc[k] += c[k];
                }
            }
        }
        let n = (ss * ss) as f64;
        [(acc[0] / n) as u8, (acc[1] / n) as u8, (acc[2] / n) as u8, 255]
    })
}

#[test]
fn logo_preset_traces_a_flat_logo_with_shared_edges() {
    let img = flat_logo(240);
    let res = trace(&img, &preset("Logo").unwrap());
    // Six colour areas, a few shapes each at most (white outside the badge and inside the star).
    assert!(res.palette.len() >= 5 && res.palette.len() <= 6, "palette {:?}", res.palette);
    assert!(res.paths.len() >= 6 && res.paths.len() <= 9, "{} shapes", res.paths.len());
    // Neighbours share their edges exactly: the shapes tile the image (areas add up to it) and
    // the rasterized result has no uncovered pixel.
    let total: f64 = res.paths.iter().map(|p| net_area(&p.path)).sum();
    assert!((total - 240.0 * 240.0).abs() < 1e-6 * 240.0 * 240.0, "area {total}");
    let (err, gaps) = trace_error(&img, &res);
    assert_eq!(gaps, 0.0, "uncovered fraction {gaps}");
    assert!(err < 4.0, "mean error {err}");
    // Few nodes: curves and crisp corners, not a pixel staircase.
    assert!(res.anchor_count() < 140, "{} anchors", res.anchor_count());
    // The star keeps its ten corners.
    let star = res.paths.iter().find(|p| p.color == [255, 255, 255] && p.pixels < 3000).expect("star");
    let corners = star.path.subpaths[0].anchors.iter().filter(|a| a.kind == splinx_geom::AnchorKind::Corner).count();
    assert!((10..=14).contains(&corners), "{corners} star corners: {:?}", star.path.subpaths[0]);
}

#[test]
fn cutout_shapes_share_their_boundaries() {
    // An anti-aliased disc on a two-colour background: three regions meeting at junctions.
    let img = logo_like(160);
    for colors in [4, 16] {
        let res = trace(&img, &TraceParams { mode: Mode::Color, colors, noise: 6, ..TraceParams::default() });
        let total: f64 = res.paths.iter().map(|p| net_area(&p.path)).sum();
        assert!((total - 160.0 * 160.0).abs() < 1e-6 * 160.0 * 160.0, "colors {colors}: area {total}");
        let (_, gaps) = trace_error(&img, &res);
        assert_eq!(gaps, 0.0, "colors {colors}");
        // Every anchor of a shape (other than image corners) lies on a neighbour's outline too, at
        // the same place.
        let pts: Vec<(i64, i64)> = res
            .paths
            .iter()
            .flat_map(|p| p.path.subpaths.iter().flat_map(|s| s.anchors.iter().map(|a| ((a.p.x * 1e6).round() as i64, (a.p.y * 1e6).round() as i64))))
            .collect();
        let shared = pts.iter().filter(|p| pts.iter().filter(|q| q == p).count() >= 2).count();
        assert!(shared * 10 >= pts.len() * 6, "colors {colors}: only {shared} of {} anchors shared", pts.len());
    }
}

#[test]
fn open_chains_keep_their_ends() {
    let opts = fit::FitOptions { tol: 0.6, corner_angle: 45.0, snap_lines: false, smooth: 8 };
    // A staircase quarter circle from (0, 40) to (40, 0).
    let mut v = vec![(0, 40)];
    let (mut x, mut y) = (0, 40);
    while (x, y) != (40, 0) {
        let r_next = (((x + 1) as f64).powi(2) + (y as f64).powi(2)).sqrt();
        if x < 40 && (r_next <= 40.0 || y == 0) {
            x += 1;
        } else {
            y -= 1;
        }
        v.push((x, y));
    }
    let curves = fit::fit_chain(&v, false, &opts);
    assert!(!curves.is_empty() && curves.len() <= 3, "{} curves", curves.len());
    assert_eq!(curves[0].0.p0, splinx_geom::Point::new(0.0, 40.0));
    assert_eq!(curves.last().unwrap().0.p3, splinx_geom::Point::new(40.0, 0.0));
    for w in curves.windows(2) {
        assert_eq!(w[0].0.p3, w[1].0.p0);
    }
    // A loop through a single junction still gives a closed outline of at least two curves.
    let ring = vec![(0, 0), (4, 0), (4, 4), (0, 4), (0, 0)];
    assert!(fit::fit_chain(&ring, false, &opts).len() >= 2);
}

/// A whiteboard photo stand-in: a lighting gradient with a glare spot, black and red strokes.
fn whiteboard(w: u32, h: u32) -> Raster {
    Raster::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f64 / w as f64, y as f64 / h as f64);
        let light = 150.0 + 80.0 * fx + 25.0 * (-((fx - 0.7).powi(2) + (fy - 0.3).powi(2)) * 20.0).exp();
        let bg = [light, light * 0.98, light * 0.93];
        let black = ((y as f64 - 30.0 - 0.2 * x as f64).abs() < 1.6 && x > 20 && x < 260) || ((x as i64 - 60).abs() < 2 && y > 60 && y < 140);
        let d = ((x as f64 - 200.0).powi(2) + (y as f64 - 110.0).powi(2)).sqrt();
        let red = (d - 35.0).abs() < 1.8;
        let ink = if black {
            [35.0, 38.0, 40.0]
        } else if red {
            [bg[0] * 0.85, bg[1] * 0.3, bg[2] * 0.32]
        } else {
            bg
        };
        [ink[0].min(255.0) as u8, ink[1].min(255.0) as u8, ink[2].min(255.0) as u8, 255]
    })
}

#[test]
fn whiteboard_preset_drops_the_background_and_keeps_the_strokes() {
    let img = whiteboard(300, 180);
    let p = preset("Whiteboard and Scan").unwrap();
    assert!(p.remove_background && p.ignore_white);
    let res = trace(&img, &p);
    // A diagonal line, a vertical line and a circle: a handful of shapes, no background blotches.
    assert!(
        !res.paths.is_empty() && res.paths.len() <= 6,
        "{} shapes: {:?}",
        res.paths.len(),
        res.paths.iter().map(|p| (p.color, p.pixels)).collect::<Vec<_>>()
    );
    let covered: usize = res.paths.iter().map(|p| p.pixels).sum();
    assert!(covered < 300 * 180 / 10, "{covered} px traced");
    // The circle stays red and the lines dark.
    assert!(res.paths.iter().any(|p| p.color[0] > 150 && p.color[1] < 110 && p.pixels > 300), "{:?}", res.palette);
    assert!(res.paths.iter().any(|p| p.color.iter().all(|&c| c < 90)), "{:?}", res.palette);
    // Without background removal the lighting gradient itself becomes shapes.
    let plain = trace(&img, &TraceParams { remove_background: false, ..p });
    let plain_cover: usize = plain.paths.iter().map(|p| p.pixels).sum();
    assert!(plain_cover > 300 * 180 / 4, "{plain_cover}");
}

#[test]
fn background_removal_flattens_lighting_to_white() {
    let img = whiteboard(300, 180);
    let flat = background::remove(&img);
    let white = flat.rgba.as_chunks::<4>().0.iter().filter(|p| p[0] == 255 && p[1] == 255 && p[2] == 255).count();
    assert!(white > 300 * 180 * 9 / 10, "{white} white px");
    // Ink stays ink.
    assert!(flat.pixel(60, 100)[0] < 80);
}
