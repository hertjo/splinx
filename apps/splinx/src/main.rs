//! Splinx desktop app.
//!
//! Usage: `splinx [--control <port>] [--safe-mode] [files…]`
//!
//! `--safe-mode` starts without plug-ins (Object › Plug-ins › Turn Plug-ins On loads them); a
//! launch after one that stopped while a plug-in was loading starts that way by itself.
//!
//! `--control <port>` (or `SPLINX_CONTROL_PORT`) starts a localhost JSON-lines control server:
//! `{"id":1,"method":"ui.inspect","params":{}}` → `{"id":1,"ok":true,"result":…}`.
//! See `splinx_ui_egui::control` for the methods.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod clipboard;
mod control_server;
#[cfg(target_os = "macos")]
mod native_menu;
mod printing;
mod python_finder;
mod scripts;
mod window;

use splinx_engine::Session;
use splinx_engine::cmd::fileio;
use splinx_ui_egui::{FilePick, Services, SplinxApp};

struct App(SplinxApp, #[cfg(target_os = "macos")] Option<native_menu::NativeMenu>);

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "macos")]
        {
            if self.1.is_none() && std::env::var_os("SPLINX_NO_NATIVE_MENU").is_none() {
                self.1 = Some(native_menu::NativeMenu::install(&mut self.0));
            }
            if let Some(m) = &mut self.1 {
                m.poll(&mut self.0, ctx);
            }
        }
        self.0.logic(ctx);
        window::track(ctx, &mut self.0.ui.window);
        if self.0.ui.status == "quit" {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.0.raw_input_hook(raw);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.ui(ui);
        #[cfg(target_os = "macos")]
        if self.0.take_ime_discard() {
            discard_marked_text();
        }
    }
    fn on_exit(&mut self) {
        save_prefs(&self.0);
        // the local speech model goes before the process (whisper.cpp's GPU device asserts at exit otherwise)
        splinx_ui_egui::agent::voice::shutdown();
    }
}

/// Tell the macOS input method to drop its composition (the Type tool kept the marked text as
/// typed). winit's IME toggle only clears its own copy, so the IME would type it again.
#[cfg(target_os = "macos")]
fn discard_marked_text() {
    if let Some(mtm) = objc2::MainThreadMarker::new()
        && let Some(ic) = objc2_app_kit::NSTextInputContext::currentInputContext(mtm)
    {
        ic.discardMarkedText();
    }
}

/// Where UI preferences live: ~/Library/Application Support/Splinx (macOS),
/// %APPDATA%\Splinx (Windows), $XDG_CONFIG_HOME or ~/.config/splinx (Linux); `$SPLINX_SUPPORT_DIR`
/// when set.
fn prefs_path() -> Option<std::path::PathBuf> {
    splinx_engine::agent_workspace::support_dir().map(|b| b.join("ui.json"))
}

/// Runs without preferences (`SPLINX_NO_PREFS`, agents' test runs) neither read nor write them.
fn prefs_enabled() -> bool {
    std::env::var_os("SPLINX_NO_PREFS").is_none()
}

/// The saved UI preferences, read before the window opens (they hold its size and position).
fn read_prefs() -> Option<splinx_ui_egui::UiState> {
    if !prefs_enabled() {
        return None;
    }
    let bytes = prefs_path().and_then(|p| std::fs::read(p).ok())?;
    serde_json::from_slice(&bytes).ok()
}

fn load_prefs(app: &mut SplinxApp, saved: Option<splinx_ui_egui::UiState>) {
    if !prefs_enabled() {
        return;
    }
    if let Some(ui) = saved {
        app.ui = ui.sanitized();
    }
    splinx_ui_egui::prefs_dialog::restore(app);
}

fn save_prefs(app: &SplinxApp) {
    if !prefs_enabled() {
        return;
    }
    if let Some(p) = prefs_path() {
        let _ = std::fs::create_dir_all(p.parent().unwrap_or(std::path::Path::new(".")));
        let mut ui = app.ui.clone();
        ui.engine_prefs = app.session.prefs.to_json();
        if let Ok(bytes) = serde_json::to_vec_pretty(&ui) {
            // Preferences are best effort: a failed write keeps the previous file.
            let _ = fileio::write_atomic(&p, &bytes);
        }
    }
}

/// A native file dialog showing `pick`'s file types, folder and suggested name.
fn file_dialog(pick: &FilePick) -> rfd::FileDialog {
    let d = pick.filters.iter().fold(rfd::FileDialog::new(), |d, (name, exts)| d.add_filter(*name, exts));
    let d = match &pick.folder {
        Some(folder) => d.set_directory(folder),
        None => d,
    };
    if pick.name.is_empty() { d } else { d.set_file_name(&pick.name) }
}

/// File → Show in Folder: select `path` in Finder / Explorer, or open its folder elsewhere.
fn reveal(path: &str) -> Result<(), String> {
    reveal_command(path).spawn().map(|_| ()).map_err(|e| format!("can't show {path}: {e}"))
}

#[cfg(target_os = "macos")]
fn reveal_command(path: &str) -> std::process::Command {
    let mut c = std::process::Command::new("open");
    c.args(["-R", path]);
    c
}

#[cfg(windows)]
fn reveal_command(path: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt as _;
    // Explorer reads `/select,"path"` itself (the usual argument quoting breaks paths with spaces)
    // and needs backslashes.
    let mut c = std::process::Command::new("explorer");
    c.raw_arg(format!("/select,\"{}\"", path.replace('/', "\\")));
    c
}

#[cfg(not(any(target_os = "macos", windows)))]
fn reveal_command(path: &str) -> std::process::Command {
    let folder = std::path::Path::new(path).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
    let mut c = std::process::Command::new("xdg-open");
    c.arg(folder);
    c
}

/// Write a file the safe way: a failed write keeps the old file ([`fileio::write_atomic`]).
fn write_file(path: &str, bytes: &[u8]) -> Result<(), String> {
    fileio::write_atomic(std::path::Path::new(path), bytes).map_err(|e| e.to_string())
}

fn services() -> Services {
    Services {
        pick_open: Some(Box::new(|pick: &FilePick| file_dialog(pick).pick_file().map(|p| p.to_string_lossy().to_string()))),
        pick_open_multi: Some(Box::new(|| {
            fileio::place_filters()
                .fold(rfd::FileDialog::new().set_title("Place"), |d, (name, exts)| d.add_filter(name, exts))
                .pick_files()
                .unwrap_or_default()
                .into_iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect()
        })),
        pick_save: Some(Box::new(|pick: &FilePick| {
            // The Templates folder may not exist yet.
            if let Some(folder) = &pick.folder {
                let _ = std::fs::create_dir_all(folder);
            }
            file_dialog(pick).save_file().map(|p| p.to_string_lossy().to_string())
        })),
        read: Some(Box::new(|p: &str| std::fs::read(p).map_err(|e| e.to_string()))),
        write: Some(Box::new(write_file)),
        // Background Save and Export write from a worker thread.
        write_shared: Some(std::sync::Arc::new(write_file)),
        // Every format Copy offers and Paste reads (menu-bar Paste never sees egui's Paste event).
        system_clipboard: Some(clipboard::system_clipboard()),
        // Links opened from the app.
        open_url: Some(Box::new(|url: &str| {
            let _ = webbrowser::open(url);
        })),
        reveal: Some(Box::new(reveal)),
        // Links panel: Edit Original; Package: Show Package. Relink to Folder and Package pick folders.
        open_file: Some(Box::new(open_file)),
        pick_folder: Some(Box::new(|| rfd::FileDialog::new().pick_folder().map(|p| p.to_string_lossy().to_string()))),
        // File → Print: the system's printers and print queue.
        print: Some(Box::new(printing::SystemPrint)),
        // The Script panel's Python scripts.
        run_script: Some(Box::new(scripts::run)),
        // The Python they run with: one that has numpy and Pillow, looked for off the UI thread.
        find_python: Some(Box::new(python_finder::spawn_find)),
        python_command: Some(Box::new(scripts::python_command)),
        // The timeline's narration, sounds and music on the speakers.
        open_audio: Some(Box::new(|| {
            let d = splinx_audio::device::open()?;
            let name = d.name.clone();
            let transport = d.transport.clone();
            Ok((transport, Box::new(d) as Box<dyn std::any::Any>, name))
        })),
        ..Default::default()
    }
}

/// Edit Original, Show Package: open `path` (a file or a folder) in the system's default app for it.
fn open_file(path: &str) -> Result<(), String> {
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt as _;
        let mut c = std::process::Command::new("explorer");
        c.raw_arg(format!("\"{}\"", path.replace('/', "\\")));
        c
    };
    #[cfg(target_os = "macos")]
    let mut c = std::process::Command::new("open");
    #[cfg(not(any(target_os = "macos", windows)))]
    let mut c = std::process::Command::new("xdg-open");
    #[cfg(not(windows))]
    c.arg(path);
    c.spawn().map(|_| ()).map_err(|e| format!("can't open {path}: {e}"))
}

/// The window, Dock, taskbar and app-switcher icon (`assets/app-icon/`, see its README). macOS gets
/// the version with Apple's transparent margin; elsewhere the full-bleed tile. The app ID matches
/// `packaging/linux/app.splinx.Splinx.desktop` so Wayland docks find the launcher icon.
fn app_icon() -> egui::IconData {
    #[cfg(target_os = "macos")]
    let png: &[u8] = include_bytes!("../../../assets/app-icon/splinx-macos-512.png");
    #[cfg(not(target_os = "macos"))]
    let png: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/app.splinx.Splinx.png");
    eframe::icon_data::from_png_bytes(png).unwrap_or_default()
}

/// The power preference wgpu picks the window's graphics adapter with (#306): the
/// `WGPU_POWER_PREF` environment variable (`low`, `high`, `none`) when set, otherwise Preferences ›
/// Performance › Graphics Processor (`gpuPreference`). Power saving unless the preference asks for
/// high performance: the canvas is rasterized on the CPU and the GPU only composites it, which the
/// integrated GPU of a hybrid-graphics laptop does easily, while presenting frames rendered on the
/// discrete GPU through the integrated one made the window flicker on some laptops. With a single
/// GPU both preferences pick it.
fn power_preference(pref: Option<&str>, env: Option<eframe::wgpu::PowerPreference>) -> eframe::wgpu::PowerPreference {
    use eframe::wgpu::PowerPreference;
    match (env, pref) {
        (Some(p), _) => p,
        (None, Some("highPerformance")) => PowerPreference::HighPerformance,
        (None, _) => PowerPreference::LowPower,
    }
}

/// "name (backend, kind)" of the adapter the window renders with, for Help › About and bug reports.
fn adapter_summary(info: &eframe::wgpu::AdapterInfo) -> String {
    format!("{} ({:?}, {:?})", info.name.trim(), info.backend, info.device_type)
}

/// Windows and Linux: no OS title bar; the app bar is the title bar (`splinx_ui_egui::titlebar`).
/// macOS keeps its traffic lights over the integrated title strip.
const CUSTOM_TITLEBAR: bool = !cfg!(target_os = "macos");

fn main() -> eframe::Result {
    splinx_ui_egui::i18n::detect_system_lang_in_background();
    // The login shell's PATH for scripts and LaTeX, fetched off the UI thread.
    splinx_engine::search_path::prefetch_login_path();
    // The caches back under their size caps, once per launch, off the UI thread and after startup.
    splinx_engine::storage::evict_caches_later(std::time::Duration::from_secs(20));
    // Leftovers of earlier runs in the temporary folder (script runs, export frames of a killed
    // export), once per launch, off the UI thread and after startup.
    splinx_engine::temp_sweep::sweep_later(std::time::Duration::from_secs(30));
    // Ray-traced solids on the canvas: on the GPU where there is one (exports stay on the CPU).
    #[cfg(not(target_arch = "wasm32"))]
    splinx_gpu::register();
    let mut control_port: Option<u16> = std::env::var("SPLINX_CONTROL_PORT").ok().and_then(|p| p.parse().ok());
    let mut files = Vec::new();
    let mut safe_mode = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--control" => control_port = args.next().and_then(|p| p.parse().ok()),
            "--safe-mode" => safe_mode = true,
            "--version" => {
                println!("splinx {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            _ => files.push(a),
        }
    }
    let saved = read_prefs();
    let saved_window = saved.as_ref().and_then(|ui| ui.window);
    let gpu_pref = saved.as_ref().and_then(|ui| ui.engine_prefs.get("gpuPreference")).and_then(serde_json::Value::as_str);
    let power = power_preference(gpu_pref, eframe::wgpu::PowerPreference::from_env());
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Splinx")
            .with_inner_size(window::DEFAULT_SIZE)
            .with_min_inner_size(window::MIN_SIZE)
            .with_drag_and_drop(true)
            .with_decorations(!CUSTOM_TITLEBAR)
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
            .with_icon(app_icon())
            .with_app_id("app.splinx.Splinx"),
        ..Default::default()
    };
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(create) = &mut options.wgpu_options.wgpu_setup {
        create.power_preference = power;
    }
    eframe::run_native(
        "Splinx",
        options,
        Box::new(move |cc| {
            let mut app = SplinxApp::new(Session::new(), services());
            // Plug-in data (settings, cache, grants) lives next to the preferences; a launch after
            // one that stopped while a plug-in was loading starts in Safe Mode. Both before the
            // preferences load the plug-ins folder.
            let plugin_data = prefs_path().filter(|_| prefs_enabled()).and_then(|p| Some(p.parent()?.join("Plug-in Data")));
            let crashed = match &plugin_data {
                Some(dir) => splinx_engine::cmd::plugin::start_launch(dir, safe_mode),
                None => {
                    splinx_engine::cmd::plugin::force_safe_mode(safe_mode);
                    None
                }
            };
            load_prefs(&mut app, saved);
            if let Some(name) = crashed {
                app.status(format!(
                    "Splinx stopped while loading the plug-in {name}: plug-ins are off (Safe Mode). Object › Plug-ins › Turn Plug-ins On loads them."
                ));
            }
            // Fit the window to its monitor, or put it back where it was (still hidden).
            if let Some(w) = cc.winit_window() {
                app.ui.window = Some(window::restore(w, saved_window));
            }
            // User Defined swatch and graphic style libraries live next to the preferences.
            let swatches = prefs_path().and_then(|p| Some(p.parent()?.join("Swatches").to_string_lossy().to_string()));
            app.session.swatch_libraries.set_user_dir(swatches);
            let styles = prefs_path().and_then(|p| Some(p.parent()?.join("Graphic Styles").to_string_lossy().to_string()));
            app.session.style_libraries.set_user_dir(styles);
            let brushes = prefs_path().and_then(|p| Some(p.parent()?.join("Brushes").to_string_lossy().to_string()));
            app.session.brush_libraries.set_user_dir(brushes);
            let symbols = prefs_path().and_then(|p| Some(p.parent()?.join("Symbols").to_string_lossy().to_string()));
            app.session.symbol_libraries.set_user_dir(symbols);
            // Spelling dictionaries (<code>.aff + <code>.dic) the user adds.
            let dictionaries = prefs_path().and_then(|p| Some(p.parent()?.join("Dictionaries").to_string_lossy().to_string()));
            app.session.spell.set_user_dir(dictionaries);
            // Data Recovery copies live next to the preferences too (none for runs without
            // preferences, such as agents' test runs, unless the recoveryFolder preference is set).
            if std::env::var_os("SPLINX_NO_PREFS").is_none() {
                let recovery = prefs_path().and_then(|p| Some(p.parent()?.join("Data Recovery").to_string_lossy().to_string()));
                app.session.recovery.set_default_folder(recovery);
                // The Agent panel's past chats too.
                let chats = prefs_path().and_then(|p| Some(p.parent()?.join("Agent Chats")));
                splinx_ui_egui::agent::history::set_dir(&mut app, chats);
            }
            // `SPLINX_AGENT_CHATS` keeps them elsewhere (also in runs without preferences).
            if let Some(dir) = std::env::var_os("SPLINX_AGENT_CHATS").filter(|d| !d.is_empty()) {
                splinx_ui_egui::agent::history::set_dir(&mut app, Some(dir.into()));
            }
            if let Some(rs) = &cc.wgpu_render_state {
                let summary = adapter_summary(&rs.adapter.get_info());
                log::info!("splinx: rendering with {summary} (power preference {power:?})");
                app.graphics_adapter = Some(summary);
            }
            app.integrated_titlebar = cfg!(target_os = "macos");
            app.custom_titlebar = CUSTOM_TITLEBAR;
            if let Some(port) = control_port {
                match control_server::start(port, cc.egui_ctx.clone()) {
                    Ok((port, rx)) => {
                        app = app.with_control(rx);
                        app.control_port = Some(port);
                    }
                    Err(e) => eprintln!("splinx: {e}"),
                }
            }
            // The Script panel starts a control server of its own when it first runs a script.
            let ctx = cc.egui_ctx.clone();
            app.services.start_control = Some(Box::new(move || control_server::start(0, ctx.clone())));
            for f in files {
                if let Err(e) = splinx_ui_egui::io::open_path(&mut app, &f) {
                    eprintln!("splinx: {f}: {e}");
                }
            }
            Ok(Box::new(App(
                app,
                #[cfg(target_os = "macos")]
                None,
            )))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::wgpu::PowerPreference;

    #[test]
    fn power_saving_unless_the_preference_or_the_environment_says_otherwise() {
        assert_eq!(power_preference(None, None), PowerPreference::LowPower);
        assert_eq!(power_preference(Some("powerSaving"), None), PowerPreference::LowPower);
        assert_eq!(power_preference(Some("highPerformance"), None), PowerPreference::HighPerformance);
        // A value this version doesn't know (a newer or damaged preference file) is the default.
        assert_eq!(power_preference(Some("turbo"), None), PowerPreference::LowPower);
        assert_eq!(power_preference(Some(""), None), PowerPreference::LowPower);
        // WGPU_POWER_PREF wins over the preference, either way.
        assert_eq!(power_preference(Some("powerSaving"), Some(PowerPreference::HighPerformance)), PowerPreference::HighPerformance);
        assert_eq!(power_preference(Some("highPerformance"), Some(PowerPreference::LowPower)), PowerPreference::LowPower);
        assert_eq!(power_preference(None, Some(PowerPreference::None)), PowerPreference::None);
    }

    /// The preference the engine saves is the one the app reads back before the window opens.
    #[test]
    fn the_saved_engine_preference_is_found() {
        let mut prefs = splinx_engine::Prefs::default();
        let saved = prefs.to_json();
        assert_eq!(saved.get("gpuPreference").and_then(serde_json::Value::as_str), Some("powerSaving"));
        prefs.gpu_preference = "highPerformance".into();
        let saved = prefs.to_json();
        let pref = saved.get("gpuPreference").and_then(serde_json::Value::as_str);
        assert_eq!(power_preference(pref, None), PowerPreference::HighPerformance);
    }
}
