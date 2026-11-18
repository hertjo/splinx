use serde_json::json;
use splinx_doc::Effect;
use splinx_geom::Rect;

use super::*;

#[test]
fn every_default_filter_reads_and_keeps_its_name() {
    for d in DEFAULT_FILTERS {
        let f = parse(d.xml).map_err(|e| format!("{}: {e}", d.name)).unwrap();
        assert_eq!(f.name, d.name);
        assert!(!f.primitives.is_empty());
        // Written back, it reads the same.
        assert_eq!(parse(&f.xml).unwrap().primitives, f.primitives, "{}", d.name);
        // Every default computes in sRGB.
        assert!(f.primitives.iter().all(|p| !p.linear), "{}", d.name);
    }
    let names: std::collections::HashSet<_> = DEFAULT_FILTERS.iter().map(|d| d.name).collect();
    assert_eq!(names.len(), DEFAULT_FILTERS.len(), "names are unique");
}

#[test]
fn inputs_resolve_to_named_results_and_the_previous_one() {
    let f = parse(
        r#"<filter id="s"><feGaussianBlur in="SourceAlpha" stdDeviation="2" result="b"/><feOffset dx="3" dy="4"/><feFlood flood-color="red" flood-opacity="50%"/><feComposite in2="b" operator="in"/><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/><feMergeNode in="BackgroundImage"/></feMerge></filter>"#,
    )
    .unwrap();
    let p = &f.primitives;
    assert_eq!(p[0].inputs, vec![Input::SourceAlpha]);
    assert_eq!(p[1].inputs, vec![Input::Result(0)]);
    assert_eq!(p[2].inputs, vec![]);
    assert_eq!(p[2].kind, Kind::Flood([1.0, 0.0, 0.0, 0.5]));
    assert_eq!(p[3].inputs, vec![Input::Result(2), Input::Result(0)]);
    assert_eq!(p[4].kind, Kind::Merge);
    assert_eq!(p[4].inputs, vec![Input::Result(3), Input::SourceGraphic, Input::Transparent]);
    // linearRGB unless the filter says otherwise.
    assert!(p.iter().all(|p| p.linear));
    assert_eq!(f.region, [Len::Box(-0.1), Len::Box(-0.1), Len::Box(1.2), Len::Box(1.2)]);
}

#[test]
fn color_matrix_types_become_matrices() {
    let m = |t: &str, v: &str| {
        let f = parse(&format!(r#"<filter><feColorMatrix type="{t}" values="{v}"/></filter>"#)).unwrap();
        match f.primitives[0].kind {
            Kind::ColorMatrix(m) => Some(m),
            _ => None,
        }
        .unwrap()
    };
    // Saturate 1 and a turn by 0° are the identity.
    for k in [m("saturate", "1"), m("hueRotate", "0")] {
        for (a, b) in k.iter().zip(IDENTITY) {
            assert!((a - b).abs() < 1e-3, "{k:?}");
        }
    }
    // Saturate 0: every row weighs the channels by luminance.
    let g = m("saturate", "0");
    assert!((g[0] - 0.213).abs() < 1e-6 && (g[6] - 0.715).abs() < 1e-6 && (g[12] - 0.072).abs() < 1e-6);
    assert_eq!(m("luminanceToAlpha", "")[15..18], [0.2125, 0.7154, 0.0721]);
    // A matrix with the wrong count is the identity.
    assert_eq!(m("matrix", "1 2 3"), IDENTITY);
}

#[test]
fn transfer_functions() {
    assert_eq!(Transfer::Table(vec![1.0, 0.0]).apply(0.25), 0.75);
    assert_eq!(Transfer::Discrete(vec![0.0, 0.5, 1.0]).apply(0.5), 0.5);
    assert_eq!(Transfer::Discrete(vec![0.0, 0.5, 1.0]).apply(1.0), 1.0);
    assert_eq!(Transfer::Linear { slope: 2.0, intercept: 0.1 }.apply(0.2), 0.5);
    assert!((Transfer::Gamma { amplitude: 1.0, exponent: 2.0, offset: 0.0 }.apply(0.5) - 0.25).abs() < 1e-6);
}

#[test]
fn written_filters_keep_only_filter_markup() {
    let f = parse(
        r#"<filter id="x" onload="alert(1)" style="color-interpolation-filters: sRGB"><script>alert(1)</script><feFlood style="flood-color: #00ff00; fill: red" foo="bar"/><feImage href="http://example.com/a.png"/></filter>"#,
    )
    .unwrap();
    assert_eq!(f.xml, r##"<filter id="x" color-interpolation-filters="sRGB"><feFlood flood-color="#00ff00"/><feImage/></filter>"##);
    assert!(!f.primitives[0].linear);
    assert_eq!(f.primitives[1].kind, Kind::Image);
    assert_eq!(with_name(&f.xml, "a \"b\"").unwrap(), f.xml.replace("id=\"x\"", "id=\"a &quot;b&quot;\""));
}

#[test]
fn bad_filters_are_refused() {
    assert!(parse("<filter/>").is_err(), "no primitives");
    assert!(parse("<rect/>").is_err());
    assert!(parse("<filter><feFlood></filter>").is_err());
    let many = format!("<filter>{}</filter>", "<feOffset/>".repeat(MAX_PRIMITIVES + 1));
    assert!(parse(&many).is_err());
    assert!(parse(&format!("<filter><feOffset/>{}</filter>", " ".repeat(MAX_XML))).is_err());
    // A DTD (entity expansion) is not read.
    assert!(parse(r#"<!DOCTYPE f [<!ENTITY a "aaaa">]><filter><feFlood flood-color="&a;"/></filter>"#).is_err());
    // An unusable kernel leaves the primitive transparent rather than failing the filter.
    let f = parse(r#"<filter><feConvolveMatrix order="3" kernelMatrix="1 2"/></filter>"#).unwrap();
    assert_eq!(f.primitives[0].kind, Kind::Image);
}

#[test]
fn filters_of_an_svg_file() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><defs><filter id="a"><feOffset dx="1"/></filter><filter id="empty"/><filter id="b"><feFlood/></filter></defs></svg>"#;
    let (found, skipped) = filters_of(svg, 10).unwrap();
    assert_eq!(found.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(skipped, 1);
    assert_eq!(filters_of(svg, 1).unwrap().1, 2);
}

#[test]
fn effect_params_name_a_default_or_carry_the_code() {
    let fx = SvgFilterFx::of(&json!({"name": "Glow"})).unwrap();
    assert_eq!(fx.filter.name, "Glow");
    assert_eq!((fx.scale, fx.origin), (1.0, splinx_geom::Vec2::ZERO));
    let fx =
        SvgFilterFx::of(&json!({"name": "Mine", "xml": "<filter id=\"m\"><feOffset dx=\"2\"/></filter>", "scale": 2, "origin": [10, 20]})).unwrap();
    assert_eq!(fx.filter.name, "m");
    assert!(SvgFilterFx::of(&json!({"name": "No such filter"})).is_none());
    assert!(SvgFilterFx::of(&json!({"xml": "<g/>"})).is_none());
    // Region: −10 %…120 % of the box by default; user units scale with `scale` from `origin`.
    let b = Rect::new(0.0, 0.0, 100.0, 50.0);
    let r = fx.region(b);
    assert!((r.x0 + 10.0).abs() < 1e-9 && (r.y1 - 55.0).abs() < 1e-9, "{r:?}");
    let user = SvgFilterFx::of(&json!({"xml": r#"<filter filterUnits="userSpaceOnUse" x="0" y="0" width="10" height="5"><feFlood/></filter>"#, "scale": 2, "origin": [10, 20]})).unwrap();
    assert_eq!(user.region(b), Rect::new(10.0, 20.0, 30.0, 30.0));
    assert_eq!(user.reach(b), Some(1.0));
}

#[test]
fn raster_effects_know_svg_filters_and_their_reach() {
    let e = |p| Effect { id: SVG_FILTER.into(), params: p, visible: true };
    let fx = crate::raster_effects(&[e(json!({"name": "Strong Blur"}))]);
    assert!(matches!(&fx[..], [crate::RasterFx::SvgFilter(f)] if f.filter.name == "Strong Blur"));
    assert!(!fx[0].is_below());
    // The region reaches 40 % of the box past each side.
    let b = Rect::new(0.0, 0.0, 100.0, 10.0);
    assert!((crate::outset_around(&[e(json!({"name": "Strong Blur"}))], b) - 40.0).abs() < 1e-9);
    // A filter that can't be read is left out.
    assert!(crate::raster_effects(&[e(json!({"xml": "nonsense"}))]).is_empty());
    assert!(crate::is_raster(SVG_FILTER) && !crate::is_geometry(SVG_FILTER));
    let info = crate::effect_info(SVG_FILTER).unwrap();
    assert_eq!(info.menu, ["Effect", "SVG Filters"]);
}

#[test]
fn reach_adds_up_what_moves_pixels() {
    let fx =
        SvgFilterFx::of(&json!({"xml": r#"<filter><feGaussianBlur stdDeviation="2"/><feOffset dx="-5" dy="1"/></filter>"#, "scale": 2})).unwrap();
    assert_eq!(fx.reach(Rect::new(0.0, 0.0, 10.0, 10.0)), Some((6.0 + 5.0) * 2.0 + 1.0));
    let tiled = SvgFilterFx::of(&json!({"xml": "<filter><feTile/></filter>"})).unwrap();
    assert_eq!(tiled.reach(Rect::ZERO), None);
}
