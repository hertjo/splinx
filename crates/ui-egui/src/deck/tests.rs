use std::path::{Path, PathBuf};

use egui::{Key, vec2};
use serde_json::json;
use splinx_engine::Session;

use super::*;

/// A deck folder: a 5-page PDF (pages 3–5 one animation frame with 3 overlays), its page map,
/// main.tex and the animation's manifest and frames.
pub fn sample(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sx-deck-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("figs")).unwrap();
    std::fs::create_dir_all(dir.join("build")).unwrap();
    std::fs::write(dir.join("deck.json"), r#"{"slug": "talk", "title": "A talk"}"#).unwrap();
    std::fs::write(
        dir.join("main.tex"),
        "\\documentclass{beamer}\n\\begin{document}\n\\begin{frame}\\titlepage\\end{frame}\n\\begin{frame}{Text}\n  Hello\n\\end{frame}\n\\begin{frame}{Moving}\n  \\input{figs/wave-slides}\n\\end{frame}\n\\end{document}\n",
    )
    .unwrap();
    std::fs::write(dir.join("main.pagemap"), "1 1 0\n2 2 0\n3 3 1\n4 3 1\n5 3 1\n").unwrap();
    std::fs::write(dir.join("figs/wave.slides.json"), r#"{"frames": 6, "fps": 10, "keyframes": [2, 4, 6], "width": 160, "height": 90}"#).unwrap();
    std::fs::write(dir.join("figs/wave.py"), "from splinx import draw as sx\n").unwrap();
    let mut doc = splinx_doc::Document::new(320.0, 180.0);
    doc.artboards.clear();
    for i in 0..5 {
        let rect = splinx_geom::Rect::new(i as f64 * 400.0, 0.0, i as f64 * 400.0 + 320.0, 180.0);
        doc.artboards.push(splinx_doc::Artboard {
            id: i,
            name: format!("p{i}"),
            rect,
            show_center_mark: false,
            show_cross_hairs: false,
            finish: None,
        });
    }
    let pdf = splinx_pdf::export(&doc, &splinx_pdf::PdfOptions::default()).unwrap();
    std::fs::write(dir.join("build/talk.pdf"), pdf).unwrap();
    let frame = splinx_pdf::export(&splinx_doc::Document::new(160.0, 90.0), &splinx_pdf::PdfOptions::default()).unwrap();
    for k in 1..=6 {
        std::fs::write(dir.join(format!("figs/wave-{k}.pdf")), &frame).unwrap();
    }
    dir
}

fn app_with(dir: &Path) -> SplinxApp {
    let mut app = SplinxApp::new(Session::new(), Default::default());
    app.run("deck.open", json!({"path": dir.display().to_string()})).unwrap();
    app
}

fn current(app: &SplinxApp) -> usize {
    app.decks.open.as_ref().unwrap().current
}

fn playing(app: &SplinxApp) -> Option<Play> {
    app.decks.open.as_ref().unwrap().play
}

/// One headless frame delivering `keys` to the app's key handling.
fn press(app: &mut SplinxApp, keys: &[Key]) {
    let ctx = egui::Context::default();
    let events = keys
        .iter()
        .flat_map(|&key| {
            [true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() })
        })
        .collect();
    ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| crate::shortcuts::handle(app, ui.ctx())).textures_delta.clear();
}

#[test]
fn opening_a_deck_by_folder_json_or_pdf() {
    let dir = sample("open");
    for path in [dir.clone(), dir.join("deck.json"), dir.join("build/talk.pdf")] {
        let mut app = SplinxApp::new(Session::new(), Default::default());
        app.run("file.open", json!({"path": path.display().to_string()})).unwrap();
        assert!(shown(&app), "{}", path.display());
        assert!(app.session.documents().is_empty(), "no document opened for a deck");
        let st = app.run("deck.status", json!({})).unwrap();
        assert_eq!((st["slides"].as_u64(), st["current"].as_u64(), st["title"].as_str()), (Some(5), Some(1), Some("A talk")));
        assert_eq!(st["animations"][0]["slides"], json!([3, 5]));
        assert_eq!(st["animations"][0]["script"], json!(dir.join("figs/wave.py").display().to_string()));
    }
    let mut app = SplinxApp::new(Session::new(), Default::default());
    assert!(app.run("deck.open", json!({"path": dir.join("figs").display().to_string()})).unwrap_err().contains("not a deck"));
    assert_eq!(app.run("deck.status", json!({})).unwrap()["open"], false);
    assert!(app.run("deck.goto", json!({"slide": 1})).unwrap_err().contains("No deck"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn keys_click_through_and_animations_play_to_their_stop() {
    let dir = sample("keys");
    let mut app = app_with(&dir);
    press(&mut app, &[Key::ArrowRight]);
    assert_eq!((current(&app), playing(&app)), (1, None), "a text slide");
    press(&mut app, &[Key::Space]);
    let p = playing(&app).expect("the animation slide plays on arrival");
    assert_eq!((current(&app), p.from, p.to, p.shown), (2, 1, 2, 1));
    press(&mut app, &[Key::PageDown]);
    assert_eq!((current(&app), playing(&app)), (2, None), "a press while it plays finishes it");
    press(&mut app, &[Key::ArrowRight]);
    assert_eq!((current(&app), playing(&app).map(|p| (p.from, p.to))), (3, Some((2, 4))), "from the last stop to the next");
    press(&mut app, &[Key::ArrowLeft]);
    assert_eq!((current(&app), playing(&app)), (2, None), "back shows the slide as it ends");
    press(&mut app, &[Key::End]);
    assert_eq!(current(&app), 4);
    press(&mut app, &[Key::ArrowRight]);
    assert_eq!(current(&app), 4, "the end stays");
    press(&mut app, &[Key::Home]);
    assert_eq!(current(&app), 0);
    press(&mut app, &[Key::PageUp]);
    assert_eq!(current(&app), 0);
    // The control channel.
    let st = app.run("deck.goto", json!({"slide": 4, "play": true})).unwrap();
    assert_eq!((st["current"].as_u64(), st["playing"]["from"].as_u64()), (Some(4), Some(2)));
    assert!(app.run("deck.goto", json!({"slide": 6})).is_err());
    app.run("deck.next", json!({})).unwrap();
    app.run("deck.next", json!({})).unwrap();
    assert_eq!(current(&app), 4);
    app.run("deck.back", json!({})).unwrap();
    assert_eq!(current(&app), 3);
    // Hidden, the deck's keys are the tools' again.
    app.run("deck.show", json!({"on": false})).unwrap();
    press(&mut app, &[Key::ArrowRight]);
    assert_eq!(current(&app), 3);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn playback_waits_for_frames_and_keeps_the_rate() {
    let dir = sample("play");
    let mut app = app_with(&dir);
    let v = app.decks.open.as_mut().unwrap();
    v.go(4, true);
    let t0 = v.play.unwrap().tick;
    assert_eq!(v.play.map(|p| (p.from, p.to)), Some((4, 6)));
    // 10 fps: after 150 ms one frame is due; none is made yet, so it waits.
    assert!(v.advance(t0 + 150.0, |_| false));
    assert_eq!(v.play.unwrap().shown, 4);
    assert!(v.advance(t0 + 160.0, |k| k == 5));
    assert_eq!(v.play.unwrap().shown, 5, "the frame arrived: shown, the clock from there");
    assert!(v.advance(t0 + 200.0, |_| true), "not yet due");
    assert!(!v.advance(t0 + 270.0, |_| true), "the last frame: held");
    assert!(v.play.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_deck_is_a_tab_beside_the_documents() {
    let dir = sample("tab");
    let mut app = app_with(&dir);
    app.run("file.new", json!({"width": 100, "height": 100})).unwrap();
    // A document opened over the deck shows; the deck's tab brings it back.
    app.decks.shown = true;
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let frame = |app: &mut SplinxApp, events: Vec<egui::Event>| {
        let input =
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 500.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| crate::tab_strip::show(app, ui, crate::tab_strip::Look::Full));
        out.textures_delta.clear();
        out.shapes
    };
    let shapes = frame(&mut app, vec![]);
    let texts: Vec<String> = shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t.contains("A talk")), "{texts:?}");
    crate::chrome::switch_tabs(&mut app, Some(0), None);
    assert!(!shown(&app), "choosing a document hides the deck");
    app.run("deck.show", json!({"on": true})).unwrap();
    assert!(shown(&app));
    app.run("deck.close", json!({})).unwrap();
    assert!(app.decks.open.is_none() && !shown(&app));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Frames of the view, headless (thumbnails, slides and frames come from the workers): what the
/// slide area painted each frame (the page and the animation frame over it) until `done`.
fn frames_until(app: &mut SplinxApp, ctx: &egui::Context, max: usize, done: impl Fn(&DeckView) -> bool) -> Vec<(usize, Option<usize>, bool)> {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 600.0));
    let mut out = vec![];
    for _ in 0..max {
        let mut o = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            app.logic(ui.ctx());
            // The sample's pages have no clip for the animation: say where it sits (the frames'
            // 16:9 box), over what the workers found.
            if let Some(pages) = app.decks.open.as_mut().and_then(|v| v.pages.as_mut()) {
                for page in 2..5 {
                    pages.regions.insert(page, Some((splinx_geom::Rect::new(80.0, 45.0, 240.0, 135.0), [255, 255, 255])));
                }
            }
            crate::canvas::show(app, ui);
        });
        o.textures_delta.clear();
        let v = app.decks.open.as_mut().unwrap();
        if let Some((page, frame)) = v.painted {
            out.push((page, frame, v.play.is_some()));
        }
        if done(v) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    out
}

/// Going on to an animation slide paints the animation's start (the stop before) first, never
/// the page (its end); cold, the slide before stays until the start frame is made.
#[test]
fn going_on_to_an_animation_never_flashes_its_end() {
    let dir = sample("flash");
    for warm in [false, true] {
        let mut app = app_with(&dir);
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        app.decks.open.as_mut().unwrap().go(2, false);
        if warm {
            // The slide before shows until everything it asks for (the next start included) is made.
            frames_until(&mut app, &ctx, 600, |v| v.pages.as_ref().is_some_and(|p| p.idle() && p.regions.contains_key(&3)) && v.painted.is_some());
            frames_until(&mut app, &ctx, 3, |_| false);
        }
        app.decks.open.as_mut().unwrap().next();
        let p = app.decks.open.as_ref().unwrap().play.unwrap();
        assert_eq!((p.from, p.to), (2, 4));
        let painted = frames_until(&mut app, &ctx, 800, |v| v.play.is_none());
        let first = painted.iter().position(|(page, ..)| *page == 3).expect("the new slide shows");
        assert!(painted[..first].iter().all(|(page, ..)| *page == 2), "{warm}: the slide before is held: {painted:?}");
        assert_eq!(painted[first].1, Some(2), "{warm}: first painted: the step's start frame: {painted:?}");
        assert!(!painted.iter().any(|&(page, frame, playing)| page == 3 && frame.is_none() && playing), "{warm}: never the end page while it plays");
        if warm {
            assert_eq!(first, 0, "warm: the start frame was made ahead, the new slide shows at once");
        }
        assert!(painted.last().is_some_and(|(page, frame, playing)| *page == 3 && !playing && frame.is_none()), "it ends on the page");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The status bar's texts in one headless frame.
fn status_texts(app: &mut SplinxApp) -> Vec<String> {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 300.0));
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| crate::chrome::status_bar(app, ui));
    out.textures_delta.clear();
    out.shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_status_bar_says_where_in_the_deck_not_the_canvas_zoom_or_tool() {
    let dir = sample("status");
    let mut app = app_with(&dir);
    app.run("file.new", json!({"width": 100, "height": 100})).unwrap();
    for quiet in [false, true] {
        app.ui.quiet_chrome = quiet;
        app.decks.shown = true;
        app.run("deck.goto", json!({"slide": 2})).unwrap();
        let texts = status_texts(&mut app);
        assert!(texts.iter().any(|t| t == "Slide 2 of 5"), "{texts:?}");
        assert!(!texts.iter().any(|t| t.contains('%') || t.contains("Selection") || t.contains("Click")), "{texts:?}");
        // The document's tab: the canvas's zoom and tool again.
        app.decks.shown = false;
        let texts = status_texts(&mut app);
        assert!(texts.iter().any(|t| t.ends_with('%')) && !texts.iter().any(|t| t.starts_with("Slide")), "{texts:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The view draws headless: thumbnails and the slide arrive from the workers.
#[test]
fn the_view_draws_the_slides_it_is_given() {
    let dir = sample("view");
    let mut app = app_with(&dir);
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 600.0));
    for _ in 0..300 {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            app.logic(ui.ctx());
            crate::canvas::show(&mut app, ui);
        });
        out.textures_delta.clear();
        let v = app.decks.open.as_ref().unwrap();
        if v.first_slide_ms.is_some() && v.pages.as_ref().is_some_and(|p| p.idle()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let v = app.decks.open.as_ref().unwrap();
    let pages = v.pages.as_ref().unwrap();
    assert!(v.first_slide_ms.is_some(), "the first slide showed");
    assert!(pages.error.is_none(), "{:?}", pages.error);
    for i in 0..5 {
        assert!(pages.best(&pages::What::Page(i), 256).is_some(), "thumbnail {i}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Draw `app` dark or light. The preference is what decides (each frame puts it into
/// `app.ui.brightness`): setting `app.ui.brightness` alone is undone on the first frame, which
/// left "light" previews dark (the default, System, is dark without a system appearance).
fn set_theme(app: &mut SplinxApp, dark: bool) {
    let b = if dark { crate::theme::Brightness::Dark } else { crate::theme::Brightness::Light };
    app.session.prefs.ui_brightness = b.id().into();
    app.ui.brightness = b;
}

#[test]
fn a_light_preview_draws_light() {
    let dir = sample("theme");
    for dark in [true, false] {
        let mut app = app_with(&dir);
        set_theme(&mut app, dark);
        let ctx = egui::Context::default();
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| app.logic(ui.ctx())).textures_delta.clear();
        }
        assert_eq!(crate::theme::Tokens::get(&ctx).dark, dark);
        assert_eq!(ctx.theme(), if dark { egui::Theme::Dark } else { egui::Theme::Light });
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Pictures of the Deck view in the whole window, for looking at (the window may be locked):
/// `SPLINX_PREVIEW_DIR=dir SPLINX_DECKS=deck1:deck2 cargo test -p splinx-ui-egui deck::tests::previews
/// -- --ignored` writes `deck-<name>-<state>-<theme>.png` there (`SPLINX_PREVIEW_ONLY=state`: that state).
#[test]
#[ignore = "writes preview images; needs a GPU adapter"]
fn previews() {
    let Ok(out) = std::env::var("SPLINX_PREVIEW_DIR") else { return };
    let decks = std::env::var("SPLINX_DECKS").unwrap_or_default();
    let only = std::env::var("SPLINX_PREVIEW_ONLY").ok();
    type Setup = fn(&mut SplinxApp);
    let states: [(&str, Setup); 7] = [
        ("first", |_| {}),
        ("text", |app| {
            let v = app.decks.open.as_mut().unwrap();
            let i = (0..v.count()).find(|&i| i > 0 && v.deck.anim_of(i).is_none()).unwrap_or(0);
            v.go(i, false);
        }),
        ("anim", |app| {
            let v = app.decks.open.as_mut().unwrap();
            let i = (0..v.count()).find(|&i| v.deck.segment(i).is_some()).unwrap_or(0);
            v.go(i, false);
        }),
        ("last", |app| app.decks.open.as_mut().unwrap().go(usize::MAX, false)),
        ("editing", |app| {
            let v = app.decks.open.as_mut().unwrap();
            v.go(1, false);
            app.run("deck.edit", json!({})).unwrap();
            let v = app.decks.open.as_mut().unwrap();
            v.build_error = Some(super::edit::BuildError {
                lines: vec!["error: main.tex:23: Undefined control sequence".into(), "! Undefined control sequence.".into(), "l.23 \\foo".into()],
                line: Some(23),
                step: super::build::Step::Pdf,
            });
        }),
        ("presenting", |app| {
            app.run("deck.goto", json!({"slide": 6})).unwrap();
            app.run("deck.present", json!({"on": true})).unwrap();
        }),
        ("playing", |app| {
            let v = app.decks.open.as_mut().unwrap();
            let i = (0..v.count()).filter(|&i| v.deck.segment(i).is_some()).nth(1).unwrap_or(0);
            v.go(i, true);
        }),
    ];
    for deck in decks.split(':').filter(|d| !d.is_empty()) {
        let name = Path::new(deck).file_name().unwrap().to_string_lossy().to_string();
        for (state, setup) in states {
            if only.as_deref().is_some_and(|o| o != state) {
                continue;
            }
            for dark in [true, false] {
                let mut app = app_with(Path::new(deck));
                set_theme(&mut app, dark);
                setup(&mut app);
                let mut harness = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).with_pixels_per_point(2.0).wgpu().build_ui_state(
                    |ui, app: &mut SplinxApp| {
                        app.logic(ui.ctx());
                        app.ui(ui);
                    },
                    app,
                );
                harness.run_steps(4);
                for _ in 0..600 {
                    harness.run_steps(1);
                    let v = harness.state().decks.open.as_ref().unwrap();
                    let mid = v.play.is_some_and(|p| p.shown >= p.from + (p.to - p.from) / 2);
                    if (v.first_slide_ms.is_some() && v.pages.as_ref().is_some_and(|p| p.idle()) && v.play.is_none()) || mid {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                let v = harness.state().decks.open.as_ref().unwrap();
                println!("play {:?} region {:?}", v.play, v.pages.as_ref().unwrap().regions.get(&v.current));
                let v = harness.state().decks.open.as_ref().unwrap();
                let pages = v.pages.as_ref().unwrap();
                println!(
                    "{name} {state}: first slide {:?} ms, {} pictures, render ms {:?}",
                    v.first_slide_ms,
                    pages.made,
                    &pages.times[..pages.times.len().min(8)]
                );
                let image = harness.render().unwrap();
                let theme = if dark { "dark" } else { "light" };
                image.save(format!("{out}/deck-{name}-{state}-{theme}.png")).unwrap();
            }
        }
    }
}

/// Frame by frame pictures of going on to each deck's animation slides (`SPLINX_PREVIEW_DIR`,
/// `SPLINX_DECKS` as for [`previews`]): `deck-<name>-goingon<slide>-<k>.png` for the first frames
/// after the click, the slide before shown and idle first (`SPLINX_PREVIEW_COLD=1`: clicked at
/// once, nothing made ahead). Each line printed says what the slide area painted.
#[test]
#[ignore = "writes preview images; needs a GPU adapter"]
fn going_on_frames() {
    let Ok(out) = std::env::var("SPLINX_PREVIEW_DIR") else { return };
    let decks = std::env::var("SPLINX_DECKS").unwrap_or_default();
    let cold = std::env::var("SPLINX_PREVIEW_COLD").is_ok_and(|c| c == "1");
    for deck in decks.split(':').filter(|d| !d.is_empty()) {
        let name = Path::new(deck).file_name().unwrap().to_string_lossy().to_string();
        let app = app_with(Path::new(deck));
        let v = app.decks.open.as_ref().unwrap();
        let targets: Vec<usize> = (1..v.count()).filter(|&i| v.deck.segment(i).is_some()).take(3).collect();
        println!("{name}: animation slides {targets:?}");
        for target in targets {
            let mut app = app_with(Path::new(deck));
            set_theme(&mut app, true);
            app.decks.open.as_mut().unwrap().go(target - 1, false);
            let mut harness = egui_kittest::Harness::builder().with_size(vec2(1440.0, 900.0)).with_pixels_per_point(1.0).wgpu().build_ui_state(
                |ui, app: &mut SplinxApp| {
                    app.logic(ui.ctx());
                    app.ui(ui);
                },
                app,
            );
            harness.run_steps(2);
            for _ in 0..if cold { 0 } else { 600 } {
                harness.run_steps(1);
                let v = harness.state().decks.open.as_ref().unwrap();
                if v.pages.as_ref().is_some_and(|p| p.idle()) && v.first_slide_ms.is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            harness.state_mut().decks.open.as_mut().unwrap().next();
            let (from, to) = harness.state().decks.open.as_ref().unwrap().play.map_or((0, 0), |p| (p.from, p.to));
            for k in 0..24 {
                harness.run_steps(1);
                let v = harness.state().decks.open.as_ref().unwrap();
                println!(
                    "{name} slide {target} (frames {from}..{to}) frame {k}: painted {:?} held {} playing {:?}",
                    v.painted,
                    v.held.is_some(),
                    v.play.map(|p| p.shown)
                );
                if k < 8 || k % 4 == 0 {
                    harness.render().unwrap().save(format!("{out}/deck-{name}-goingon{target}-{k:02}.png")).unwrap();
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
        }
    }
}

/// A real rebuild of a deck (needs Python with splinx and tectonic): `SPLINX_DECK_BUILD=<a copy
/// of a deck> SPLINX_PYTHON=python3 cargo test -p splinx-ui-egui deck::tests::rebuild_for_real -- --ignored`.
#[test]
#[ignore = "runs Python and TeX on a deck folder"]
fn rebuild_for_real() {
    let Ok(dir) = std::env::var("SPLINX_DECK_BUILD") else { return };
    let mut app = app_with(Path::new(&dir));
    let ctx = egui::Context::default();
    app.run("deck.goto", json!({"slide": 2})).unwrap();
    app.run("deck.edit", json!({})).unwrap();
    let v = app.decks.open.as_mut().unwrap();
    let e = v.editor.as_mut().unwrap();
    e.text = e.text.replacen("The fundamental theorem of algebra}", "The fundamental theorem of algebra (edited)}", 1);
    assert!(e.dirty());
    app.run("deck.save", json!({})).unwrap();
    app.decks.open.as_mut().unwrap().rebuild_at = Some(0.0);
    let t0 = std::time::Instant::now();
    loop {
        poll(&mut app, &ctx);
        let v = app.decks.open.as_ref().unwrap();
        if v.build.is_none() && v.rebuild_at.is_none() {
            break;
        }
        assert!(t0.elapsed().as_secs() < 600, "the build took too long");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let st = status(&app);
    println!("rebuilt in {:?}: changed {} error {}", t0.elapsed(), st["changedPages"], st["buildError"]);
    assert!(st["buildError"].is_null(), "{st}");
    assert_eq!(st["current"], 2, "the slide shown stays");
    assert_eq!(st["changedPages"], 1, "only the edited page changed");
    // A broken source: the error and its line.
    let v = app.decks.open.as_mut().unwrap();
    let e = v.editor.as_mut().unwrap();
    e.text = e.text.replacen("(edited)", "(edited \\undefinedmacro)", 1);
    app.run("deck.save", json!({})).unwrap();
    app.decks.open.as_mut().unwrap().rebuild_at = Some(0.0);
    loop {
        poll(&mut app, &ctx);
        let v = app.decks.open.as_ref().unwrap();
        if v.build.is_none() && v.rebuild_at.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let st = status(&app);
    println!("broken: {}", st["buildError"]);
    assert!(st["buildError"]["lines"].as_array().is_some_and(|l| !l.is_empty()), "{st}");
}
