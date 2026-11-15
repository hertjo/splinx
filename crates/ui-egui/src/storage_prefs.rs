//! Preferences › Storage (desktop): how much the caches, the Python environment and the agent
//! workspace take on disk, with a Clear button each (`splinx_engine::storage`). Sizes are measured
//! on a background thread when the section opens, never on the UI thread; clearing runs there
//! too. The Python environment and the agent workspace ask before they go.

use std::sync::{Arc, Mutex};

use splinx_engine::storage::{self, Item};

use crate::state::Dialog;
use crate::theme::Tokens;
use crate::widgets;

pub const CATEGORY: &str = "Storage";

/// Where the items come from (tests point it at scratch folders).
type Source = Arc<dyn Fn() -> Vec<Item> + Send + Sync>;

#[derive(Default)]
struct Panel {
    items: Vec<Item>,
    /// Bytes per item; None while it's being measured.
    sizes: Vec<Option<u64>>,
    scanning: bool,
    /// The item being cleared.
    clearing: Option<&'static str>,
    /// The item whose Clear waits for a confirmation.
    confirm: Option<&'static str>,
    error: Option<String>,
    /// The pass the section was last drawn in: shown again after a gap, it measures again.
    last_pass: Option<u64>,
    source: Option<Source>,
}

type Shared = Arc<Mutex<Panel>>;

fn shared(ctx: &egui::Context) -> Shared {
    ctx.data_mut(|d| d.get_temp_mut_or_insert_with(egui::Id::new("sx-storage-panel"), Shared::default).clone())
}

fn lock(p: &Shared) -> std::sync::MutexGuard<'_, Panel> {
    // A worker that panicked left plain data behind: keep using it.
    p.lock().unwrap_or_else(|e| e.into_inner())
}

/// Use `f` for the items instead of the real folders (tests).
#[cfg(test)]
fn set_source(ctx: &egui::Context, f: impl Fn() -> Vec<Item> + Send + Sync + 'static) {
    lock(&shared(ctx)).source = Some(Arc::new(f));
}

/// Measure every item on a background thread (the item list too: resolving the cache folder may
/// move it from its old place).
fn scan(ctx: &egui::Context, p: &Shared) {
    let source = {
        let mut g = lock(p);
        if g.scanning {
            return;
        }
        g.scanning = true;
        g.sizes.iter_mut().for_each(|s| *s = None);
        g.source.clone()
    };
    let (ctx2, p2) = (ctx.clone(), p.clone());
    let spawned = std::thread::Builder::new().name("splinx-storage-sizes".into()).spawn(move || {
        let (ctx, p) = (ctx2, p2);
        let items = source.map_or_else(storage::items, |f| f());
        {
            let mut g = lock(&p);
            g.sizes = vec![None; items.len()];
            g.items = items.clone();
        }
        ctx.request_repaint();
        for (i, item) in items.iter().enumerate() {
            let n = storage::folder_size(&item.path);
            if let Some(s) = lock(&p).sizes.get_mut(i) {
                *s = Some(n);
            }
            ctx.request_repaint();
        }
        lock(&p).scanning = false;
        ctx.request_repaint();
    });
    if spawned.is_err() {
        lock(p).scanning = false;
    }
}

/// Clear item `id` on a background thread, then measure it again.
fn start_clear(ctx: &egui::Context, p: &Shared, id: &'static str) {
    let item = {
        let mut g = lock(p);
        if g.clearing.is_some() {
            return;
        }
        let Some(item) = g.items.iter().find(|i| i.id == id).cloned() else { return };
        g.clearing = Some(id);
        g.confirm = None;
        g.error = None;
        item
    };
    let (ctx2, p2) = (ctx.clone(), p.clone());
    let spawned = std::thread::Builder::new().name("splinx-storage-clear".into()).spawn(move || {
        let (ctx, p) = (ctx2, p2);
        let r = storage::clear(&item);
        let n = storage::folder_size(&item.path);
        let mut g = lock(&p);
        if let Some(i) = g.items.iter().position(|x| x.id == item.id)
            && let Some(s) = g.sizes.get_mut(i)
        {
            *s = Some(n);
        }
        if let Err(e) = r {
            g.error = Some(e);
        }
        g.clearing = None;
        drop(g);
        ctx.request_repaint();
    });
    if spawned.is_err() {
        lock(p).clearing = None;
    }
}

/// Clear pressed: right away for a cache, after a confirmation for the others.
fn request_clear(ctx: &egui::Context, p: &Shared, id: &'static str) {
    let ask = lock(p).items.iter().any(|i| i.id == id && i.confirm);
    if ask {
        lock(p).confirm = Some(id);
    } else {
        start_clear(ctx, p, id);
    }
}

pub fn show(ui: &mut egui::Ui, _d: &mut Dialog) {
    let ctx = ui.ctx().clone();
    let t = Tokens::get(&ctx);
    let p = shared(&ctx);
    let pass = ctx.cumulative_pass_nr();
    let reopened = {
        let mut g = lock(&p);
        let again = g.last_pass.is_none_or(|last| pass > last + 1);
        g.last_pass = Some(pass);
        again
    };
    if reopened {
        scan(&ctx, &p);
    }
    ui.add(
        egui::Label::new(
            egui::RichText::new(tl!(
                "What Splinx keeps on disk besides your files. The caches refill as needed and stay under their size limits (LaTeX 256 MB, molecules 512 MB)."
            ))
            .color(t.text_dim)
            .size(11.0),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    let (items, sizes, scanning, clearing, confirm, error) = {
        let g = lock(&p);
        (g.items.clone(), g.sizes.clone(), g.scanning, g.clearing, g.confirm, g.error.clone())
    };
    if items.is_empty() {
        widgets::dim_label(ui, tl!("Calculating…"));
        return;
    }
    let mut clicked = None;
    let mut confirmed = None;
    let mut cancelled = false;
    // Name and folder take what the size and Clear leave; a long folder is cut short (hover shows it).
    let home = home_dir();
    for (i, item) in items.iter().enumerate() {
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 170.0).max(140.0);
            ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(w);
                ui.add(egui::Label::new(egui::RichText::new(tl!(item.label)).color(t.text)).truncate());
                let path = shown_path(&item.path, home.as_deref());
                ui.add(egui::Label::new(egui::RichText::new(path).color(t.text_dim).size(10.5)).truncate());
            });
            let size = match sizes.get(i).copied().flatten() {
                _ if clearing == Some(item.id) => tl!("Clearing…").to_string(),
                Some(n) => storage::human_size(n),
                None => tl!("Calculating…").to_string(),
            };
            ui.add_sized([96.0, 20.0], egui::Label::new(egui::RichText::new(size).color(t.text)).truncate());
            let empty = sizes.get(i).copied().flatten() == Some(0);
            let enabled = clearing.is_none() && !empty && sizes.get(i).copied().flatten().is_some();
            if ui.add_enabled(enabled, egui::Button::new(tl!("Clear"))).clicked() {
                clicked = Some(item.id);
            }
        });
        if confirm == Some(item.id) {
            ui.add(egui::Label::new(egui::RichText::new(confirm_text(item.id)).color(t.text_strong).size(11.0)).wrap());
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, tl!("Delete")).clicked() {
                    confirmed = Some(item.id);
                }
                if widgets::secondary_button(ui, tl!("Cancel")).clicked() {
                    cancelled = true;
                }
            });
        }
        ui.add_space(6.0);
    }
    let total: u64 = sizes.iter().flatten().sum();
    ui.add_space(6.0);
    let note = if scanning { tl!("Calculating…").to_string() } else { format!("{} {}", tl!("Total:"), storage::human_size(total)) };
    widgets::dim_label(ui, &note);
    if let Some(e) = error {
        ui.label(egui::RichText::new(e).color(t.text_strong).size(11.0));
    }
    if let Some(id) = clicked {
        request_clear(&ctx, &p, id);
    }
    if let Some(id) = confirmed {
        start_clear(&ctx, &p, id);
    }
    if cancelled {
        lock(&p).confirm = None;
    }
}

/// The home folder (`HOME`, else `USERPROFILE`).
fn home_dir() -> Option<std::path::PathBuf> {
    ["HOME", "USERPROFILE"].iter().filter_map(std::env::var_os).find(|v| !v.is_empty()).map(std::path::PathBuf::from)
}

/// `path` for display, the home folder written as `~`.
fn shown_path(path: &std::path::Path, home: Option<&std::path::Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => path.display().to_string(),
    }
}

fn confirm_text(id: &str) -> &'static str {
    match id {
        "python" => tl!("Delete this Python environment? Scripts need numpy and Pillow again until one is set up."),
        "agent-log" => tl!("Delete the agent log? Its records of past agent sessions are gone."),
        _ => tl!("Delete the agent workspace and everything agents wrote in it? Its instructions are written again at the next session."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn texts(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }

    fn frame(ctx: &egui::Context, d: &mut Dialog) -> Vec<String> {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| show(ui, d));
        });
        out.textures_delta.clear();
        let mut shown = vec![];
        out.shapes.iter().for_each(|c| texts(&c.shape, &mut shown));
        shown
    }

    /// Frames until `done` holds (the workers run on their own threads).
    fn until(ctx: &egui::Context, d: &mut Dialog, done: impl Fn(&[String]) -> bool) -> Vec<String> {
        let t0 = std::time::Instant::now();
        loop {
            let shown = frame(ctx, d);
            if done(&shown) || t0.elapsed() > std::time::Duration::from_secs(20) {
                return shown;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn scratch() -> PathBuf {
        let d = std::env::temp_dir().join(format!("sx-storage-panel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("tex")).unwrap();
        std::fs::write(d.join("tex/a.svg"), vec![b'x'; 1536]).unwrap();
        std::fs::create_dir_all(d.join("venv/bin")).unwrap();
        std::fs::write(d.join("venv/pyvenv.cfg"), "home = /x\n").unwrap();
        std::fs::write(d.join("venv/bin/python3"), vec![b'p'; 2048]).unwrap();
        d
    }

    #[test]
    fn paths_show_the_home_folder_as_a_tilde() {
        let home = std::path::Path::new("/Users/ada");
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(shown_path(&home.join("Library/Caches/Splinx/tex"), Some(home)), format!("~{sep}Library/Caches/Splinx/tex"));
        assert_eq!(shown_path(home, Some(home)), "~");
        assert_eq!(shown_path(std::path::Path::new("/Users/adam/x"), Some(home)), "/Users/adam/x");
        assert_eq!(shown_path(std::path::Path::new("/opt/x"), None), "/opt/x");
    }

    /// Each name stays on one line, whatever the folder's length (the layout used to squash the
    /// name column to a few letters per line).
    #[test]
    fn names_keep_one_line_beside_long_folders() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let long = PathBuf::from("/a-very/long/folder/that/keeps/going/and/going/and/going/and/going/and/going/and/going/tex");
        set_source(&ctx, move || vec![Item { id: "tex", label: "LaTeX cache", path: long.clone(), confirm: false }]);
        let mut dialog = Dialog { kind: "preferences".into(), fields: Default::default() };
        until(&ctx, &mut dialog, |s| s.iter().any(|t| t.starts_with("Total:")));
        fn rows(s: &egui::Shape, label: &str, out: &mut Vec<usize>) {
            match s {
                egui::Shape::Text(t) if t.galley.text() == label => out.push(t.galley.rows.len()),
                egui::Shape::Vec(v) => v.iter().for_each(|s| rows(s, label, out)),
                _ => {}
            }
        }
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| show(ui, &mut dialog));
        });
        out.textures_delta.clear();
        let mut found = vec![];
        out.shapes.iter().for_each(|c| rows(&c.shape, "LaTeX cache", &mut found));
        assert_eq!(found, vec![1], "the name on one line");
    }

    #[test]
    fn sizes_are_measured_off_the_ui_thread_and_cleared_on_request() {
        let d = scratch();
        let root = d.clone();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let listed_on: Arc<Mutex<Vec<std::thread::ThreadId>>> = Arc::default();
        let on = listed_on.clone();
        set_source(&ctx, move || {
            on.lock().unwrap().push(std::thread::current().id());
            vec![
                Item { id: "tex", label: "LaTeX cache", path: root.join("tex"), confirm: false },
                Item { id: "python", label: "Python environment", path: root.join("venv"), confirm: true },
            ]
        });
        let mut dialog = Dialog { kind: "preferences".into(), fields: Default::default() };
        let shown = until(&ctx, &mut dialog, |s| s.iter().any(|t| t.starts_with("Total:")));
        assert!(shown.iter().any(|s| s == "1.5 KB"), "{shown:?}");
        assert!(shown.iter().any(|s| s == "2.0 KB"), "{shown:?}");
        assert!(shown.iter().any(|s| s == "Total: 3.5 KB"), "{shown:?}");
        // Listed (and measured) once, on a worker thread: never on the UI thread.
        assert_eq!(listed_on.lock().unwrap().len(), 1);
        assert_ne!(listed_on.lock().unwrap()[0], std::thread::current().id());

        let p = shared(&ctx);
        // The Python environment asks first.
        request_clear(&ctx, &p, "python");
        let shown = frame(&ctx, &mut dialog);
        assert!(shown.iter().any(|s| s.starts_with("Delete this Python environment?")), "{shown:?}");
        assert!(d.join("venv/pyvenv.cfg").is_file(), "nothing deleted before the confirmation");
        // A cache goes right away.
        request_clear(&ctx, &p, "tex");
        let shown = until(&ctx, &mut dialog, |s| s.iter().any(|t| t == "Total: 2.0 KB"));
        assert!(shown.iter().any(|s| s == "0 B"), "{shown:?}");
        assert!(d.join("tex").is_dir() && !d.join("tex/a.svg").exists());
        start_clear(&ctx, &p, "python");
        until(&ctx, &mut dialog, |s| s.iter().any(|t| t == "Total: 0 B"));
        assert!(!d.join("venv").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
