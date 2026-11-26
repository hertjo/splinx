//! `!command`: input starting with `!` runs a shell command in the working folder instead of
//! going to the agent, in a pseudo-terminal ([`splinx_agent::shell`]), its output streaming into
//! a terminal-styled block with ANSI colours. Stop kills it. Like the agent CLIs do, the command and
//! its output go with the next message to the agent as context (the block's chip removes it).

use egui::{Color32, CornerRadius, Margin, Rect, RichText, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};
use splinx_agent::shell::{ShellEvent, ShellRun};

use super::ansi::{self, Term};
use super::transcript::Entry;
use super::view::{Action, spinner};
use crate::theme::{self, Tokens};
use crate::{SplinxApp, icons};

/// Output bytes taken per frame from all running commands (the rest wait for the next frame).
const MAX_BYTES_PER_FRAME: usize = 512 * 1024;
/// Characters of a command's output sent to the agent (its end is kept).
const MAX_CONTEXT: usize = 20_000;
/// Height of a block's output area, at most (it scrolls).
const MAX_OUTPUT_H: f32 = 260.0;
/// Terminal width the commands see.
const COLUMNS: u16 = 100;

/// A command in the chat: what ran where, its output, how it ended.
#[derive(Clone, Debug, PartialEq)]
pub struct ShellBlock {
    pub id: u64,
    pub command: String,
    pub cwd: String,
    pub term: Term,
    pub running: bool,
    /// Its exit code (none: killed by a signal), or why it couldn't run.
    pub exit: Option<Result<Option<u32>, String>>,
    pub open: bool,
    /// Goes with the next message to the agent.
    pub attach: bool,
    /// An agent's sign-in ([`super::signin`]): what the user types goes to it, its output is
    /// never saved or sent anywhere.
    pub login: bool,
    /// Links it printed (a sign-in page).
    pub urls: Vec<String>,
}

impl ShellBlock {
    /// The command and its output as context for the agent.
    pub fn context(&self) -> String {
        let out = self.term.plain();
        let n = out.chars().count();
        let out: String = if n > MAX_CONTEXT { format!("…{}", out.chars().skip(n - MAX_CONTEXT).collect::<String>()) } else { out };
        let status = match &self.exit {
            Some(Ok(Some(code))) => format!("exit code {code}"),
            Some(Ok(None)) => "stopped".to_string(),
            Some(Err(e)) => format!("failed to run: {e}"),
            None => "still running".to_string(),
        };
        format!("The user ran a shell command in {}:\n$ {}\n({status})\n{out}", self.cwd, self.command)
    }
}

/// Run `command` (without its `!`) in the working folder.
pub fn run(app: &mut SplinxApp, command: &str) -> Result<Value, String> {
    let command = command.trim();
    if command.is_empty() {
        return Err("Type a command after !".into());
    }
    let cwd = super::workspace::prepare(app);
    let id = app.agent.next_shell;
    app.agent.next_shell += 1;
    let waker: splinx_agent::Waker = match app.agent.ctx.clone() {
        Some(ctx) => std::sync::Arc::new(move || ctx.request_repaint()),
        None => std::sync::Arc::new(|| {}),
    };
    let run = ShellRun::start(command, &cwd, &splinx_engine::search_path::child_env(), COLUMNS, waker);
    app.agent.shells.push((id, run));
    let block = ShellBlock {
        id,
        command: command.to_string(),
        cwd,
        term: Term::default(),
        running: true,
        exit: None,
        open: true,
        attach: true,
        login: false,
        urls: vec![],
    };
    app.agent.push(Entry::Shell(Box::new(block)));
    Ok(json!({"id": id}))
}

/// Run an agent's sign-in (`program` with `args`, no shell) in the panel's terminal; `label` is
/// what the block shows. Returns the block's id.
pub fn run_login(app: &mut SplinxApp, label: &str, program: String, args: Vec<String>, mut env: Vec<(String, String)>) -> u64 {
    let cwd = super::workspace::prepare(app);
    let id = app.agent.next_shell;
    app.agent.next_shell += 1;
    if !env.iter().any(|(k, _)| k == "PATH") {
        env.push(("PATH".into(), splinx_engine::search_path::child_path().to_string_lossy().into_owned()));
    }
    env.push((splinx_engine::search_path::NO_LOGIN_PATH.into(), "1".into()));
    let run = ShellRun::spawn(program, args, &cwd, &env, COLUMNS, super::session::waker(app));
    app.agent.shells.push((id, run));
    let block = ShellBlock {
        id,
        command: label.to_string(),
        cwd,
        term: Term::default(),
        running: true,
        exit: None,
        open: true,
        attach: false,
        login: true,
        urls: vec![],
    };
    app.agent.push(Entry::Shell(Box::new(block)));
    id
}

/// Type `text` into running command `id`.
pub fn write(app: &SplinxApp, id: u64, text: &[u8]) -> Result<(), String> {
    match app.agent.shells.iter().find(|(sid, _)| *sid == id) {
        Some((_, run)) => run.write(text),
        None => Err("The sign-in has ended".into()),
    }
}

/// The links in `text` (`https://…` up to a space, without trailing punctuation), in order.
pub fn links(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for word in text.split(|c: char| c.is_whitespace() || c == '<' || c == '>' || c == '"' || c == '\'') {
        let Some(at) = word.find("https://") else { continue };
        let url = word.get(at..).unwrap_or_default().trim_end_matches(['.', ',', ')', ']', ';', ':']);
        if url.len() > "https://".len() && url.len() <= 4000 && !out.iter().any(|u| u == url) {
            out.push(url.to_string());
        }
    }
    out
}

/// Stop command `id` (none: every running one).
pub fn stop(app: &mut SplinxApp, id: Option<u64>) -> usize {
    let mut n = 0;
    for (sid, run) in &app.agent.shells {
        if id.is_none_or(|i| i == *sid) {
            run.kill();
            n += 1;
        }
    }
    n
}

fn block_mut(app: &mut SplinxApp, id: u64) -> Option<&mut ShellBlock> {
    app.agent.entries.iter_mut().rev().find_map(|e| match e {
        Entry::Shell(b) if b.id == id => Some(b.as_mut()),
        _ => None,
    })
}

/// Take the running commands' output (once a frame).
pub fn poll(app: &mut SplinxApp, ctx: &egui::Context) {
    if app.agent.shells.is_empty() {
        return;
    }
    let mut budget = MAX_BYTES_PER_FRAME;
    let mut got: Vec<(u64, ShellEvent)> = vec![];
    for (id, run) in &app.agent.shells {
        while budget > 0 {
            match run.events.try_recv() {
                Ok(e) => {
                    if let ShellEvent::Output(b) = &e {
                        budget = budget.saturating_sub(b.len());
                    }
                    got.push((*id, e));
                }
                Err(_) => break,
            }
        }
    }
    if budget == 0 {
        ctx.request_repaint();
    }
    let mut ended = vec![];
    let mut logins_ended = vec![];
    let mut links_seen = vec![];
    for (id, e) in got {
        let Some(b) = block_mut(app, id) else {
            ended.push(id);
            continue;
        };
        match e {
            ShellEvent::Output(bytes) => {
                b.term.feed(&bytes);
                if b.login {
                    let found = links(&b.term.plain());
                    if found.len() > b.urls.len() {
                        b.urls = found;
                        links_seen.push((id, b.term.plain()));
                    }
                }
            }
            ShellEvent::Exit(r) => {
                b.running = false;
                if b.login {
                    logins_ended.push((id, r.clone()));
                }
                b.exit = Some(r);
                ended.push(id);
            }
        }
    }
    for (id, text) in links_seen {
        super::signin::links_found(app, id, &text);
    }
    for (id, r) in logins_ended {
        super::signin::login_finished(app, id, r);
    }
    if ended.is_empty() {
        return;
    }
    app.agent.shells.retain(|(id, _)| !ended.contains(id));
    app.agent.scroll_to_end = true;
    super::history::save(app);
}

/// The commands waiting to go with the next message, as prompt parts (and no longer waiting).
pub fn take_context(app: &mut SplinxApp) -> Vec<splinx_agent::PromptPart> {
    let mut parts = vec![];
    for e in app.agent.entries.iter_mut() {
        if let Entry::Shell(b) = e
            && b.attach
        {
            b.attach = false;
            parts.push(splinx_agent::PromptPart::Resource {
                uri: format!("splinx://shell/{}", b.id),
                mime: Some("text/plain".into()),
                text: b.context(),
            });
        }
    }
    parts
}

/// How many command outputs go with the next message.
pub fn attached(app: &SplinxApp) -> usize {
    app.agent.entries.iter().filter(|e| matches!(e, Entry::Shell(b) if b.attach)).count()
}

/// An ANSI colour on the theme.
fn color(c: ansi::Color, fallback: Color32, dark: bool) -> Color32 {
    match c {
        ansi::Color::Default => fallback,
        ansi::Color::Indexed(i) => {
            let (r, g, b) = ansi::indexed_rgb(i, dark);
            Color32::from_rgb(r, g, b)
        }
        ansi::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
    }
}

/// One terminal line as a layout job (runs of one style).
fn line_job(line: &[(char, ansi::Style)], t: &Tokens) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut i = 0;
    while i < line.len() {
        let style = line[i].1;
        let mut s = String::new();
        while i < line.len() && line[i].1 == style {
            s.push(line[i].0);
            i += 1;
        }
        let mut fg = color(style.fg, t.text, t.dark);
        if style.dim {
            fg = fg.gamma_multiply(0.6);
        }
        let format = egui::text::TextFormat {
            font_id: theme::mono(12.0),
            color: fg,
            background: if style.bg == ansi::Color::Default { Color32::TRANSPARENT } else { color(style.bg, Color32::TRANSPARENT, t.dark) },
            italics: style.italic,
            underline: if style.underline { Stroke::new(1.0, fg) } else { Stroke::NONE },
            ..Default::default()
        };
        job.append(&s, 0.0, format);
    }
    if job.text.is_empty() {
        job.append(" ", 0.0, egui::text::TextFormat { font_id: theme::mono(12.0), ..Default::default() });
    }
    job
}

/// The command's block: `$ command`, status, Stop, the output (virtualized), the context chip.
pub fn draw(ui: &mut Ui, i: usize, b: &ShellBlock, actions: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    egui::Frame::NONE.fill(t.code_bg).stroke(Stroke::new(1.0, t.divider)).corner_radius(CornerRadius::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(row.shrink(1.0), CornerRadius::same(9), t.hover);
        }
        let mut x = row.left() + 12.0;
        let prompt = ui.painter().layout_no_wrap("$".into(), theme::mono(12.5), t.accent);
        ui.painter().galley(egui::pos2(x, row.center().y - prompt.size().y / 2.0), prompt, t.accent);
        x += 16.0;
        // Right side: chevron, Stop or the exit status.
        let chev = Rect::from_center_size(row.right_center() - vec2(14.0, 0.0), vec2(12.0, 12.0));
        icons::paint(ui, if b.open { "chevron-down" } else { "chevron-right" }, chev, t.text_dim);
        let mut right = chev.left() - 8.0;
        if b.running {
            let stop = Rect::from_center_size(egui::pos2(right - 11.0, row.center().y), vec2(22.0, 22.0));
            let sr = ui.interact(stop, ui.id().with(("shell-stop", b.id)), Sense::click());
            ui.painter().rect_filled(stop, CornerRadius::same(5), if sr.hovered() { t.hover } else { Color32::TRANSPARENT });
            ui.painter().rect_filled(Rect::from_center_size(stop.center(), vec2(8.0, 8.0)), CornerRadius::same(1), t.error);
            if sr.on_hover_text(tl!("Stop")).clicked() {
                actions.push(Action::ShellStop(b.id));
            }
            right = stop.left() - 6.0;
            spinner(ui, egui::pos2(right - 6.0, row.center().y), 5.0, t.accent);
            right -= 18.0;
        } else {
            let (label, c) = match &b.exit {
                Some(Ok(Some(0))) => ("✓".to_string(), t.diff_added),
                Some(Ok(Some(code))) => (format!("exit {code}"), t.error),
                Some(Ok(None)) => (tl!("stopped").to_string(), t.warning),
                Some(Err(_)) => (tl!("failed").to_string(), t.error),
                None => (String::new(), t.text_dim),
            };
            let g = ui.painter().layout_no_wrap(label, theme::mono(11.5), c);
            right -= g.size().x;
            ui.painter().galley(egui::pos2(right, row.center().y - g.size().y / 2.0), g, c);
            right -= 8.0;
        }
        let mut job = egui::text::LayoutJob::simple_singleline(b.command.replace('\n', " "), theme::mono(12.5), t.text_strong);
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - x).max(20.0));
        let cmd = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter().galley(egui::pos2(x, row.center().y - cmd.size().y / 2.0), cmd, t.text_strong);
        let resp = resp.on_hover_text(&b.command);
        if resp.clicked() {
            actions.push(Action::Toggle(i));
        }
        if !b.open {
            return;
        }
        if let Some(Err(e)) = &b.exit {
            egui::Frame::NONE.inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 8 }).show(ui, |ui| {
                ui.label(RichText::new(e).font(theme::mono(12.0)).color(t.error));
            });
        }
        let lines = b.term.len();
        if lines > 0 {
            let line_h = 16.0;
            let h = (lines as f32 * line_h).min(MAX_OUTPUT_H);
            egui::Frame::NONE.inner_margin(Margin { left: 12, right: 8, top: 0, bottom: 6 }).show(ui, |ui| {
                // show_rows counts the spacing between rows: none, so rows sit exactly line_h apart.
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::ScrollArea::both().id_salt(("shell-out", b.id)).max_height(h).stick_to_bottom(true).auto_shrink([false, true]).show_rows(
                    ui,
                    line_h,
                    lines,
                    |ui, range| {
                        for line in b.term.lines.get(range).unwrap_or_default() {
                            let galley = ui.fonts_mut(|f| f.layout_job(line_job(line, &t)));
                            let (r, _) = ui.allocate_exact_size(vec2(galley.size().x.max(ui.available_width()), line_h), Sense::hover());
                            ui.painter().galley(egui::pos2(r.left(), r.center().y - galley.size().y / 2.0), galley, t.text);
                        }
                    },
                );
            });
        }
        if b.login && !b.urls.is_empty() && b.running {
            egui::Frame::NONE.inner_margin(Margin { left: 10, right: 10, top: 0, bottom: 8 }).show(ui, |ui| {
                let label = tl!("Open the sign-in page");
                let g = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(11.5), t.accent);
                let (r, cr) = ui.allocate_exact_size(g.size() + vec2(30.0, 8.0), Sense::click());
                ui.painter().rect_filled(r, CornerRadius::same(5), if cr.hovered() { t.hover } else { t.panel_darker });
                icons::paint(ui, "external-link", Rect::from_center_size(r.left_center() + vec2(11.0, 0.0), vec2(11.0, 11.0)), t.accent);
                ui.painter().galley(r.min + vec2(21.0, 4.0), g, t.accent);
                if let Some(url) = b.urls.first()
                    && cr.on_hover_text(url.as_str()).clicked()
                {
                    actions.push(Action::OpenUrl(url.clone()));
                }
            });
        }
        if !b.login && (!b.running || b.attach) {
            egui::Frame::NONE.inner_margin(Margin { left: 10, right: 10, top: 0, bottom: 8 }).show(ui, |ui| {
                let label = if b.attach { tl!("Goes with your next message  ✕") } else { tl!("Attach to the next message") };
                let g = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(11.0), t.text_dim);
                let (r, cr) = ui.allocate_exact_size(g.size() + vec2(14.0, 6.0), Sense::click());
                ui.painter().rect_filled(r, CornerRadius::same(5), if cr.hovered() { t.hover } else { t.panel_darker });
                ui.painter().galley(r.min + vec2(7.0, 3.0), g, t.text_dim);
                if cr.clicked() {
                    actions.push(Action::ShellAttach(i));
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_keeps_the_end_of_long_output() {
        let mut term = Term::default();
        let line = format!("{}\n", "x".repeat(99));
        term.feed(line.repeat(MAX_CONTEXT / 50).as_bytes());
        term.feed(b"LAST");
        let b = ShellBlock {
            id: 1,
            command: "make".into(),
            cwd: "/w".into(),
            term,
            running: false,
            exit: Some(Ok(Some(2))),
            open: true,
            attach: true,
            login: false,
            urls: vec![],
        };
        let c = b.context();
        assert!(c.contains("$ make") && c.contains("exit code 2") && c.ends_with("LAST") && c.contains("in /w"));
        assert!(c.chars().count() < MAX_CONTEXT + 200);
    }

    #[test]
    fn links_are_found_in_a_sign_ins_output() {
        let out = "Opening browser to sign in…\nIf the browser didn't open, visit: https://claude.com/cai/oauth/authorize?code=true&x=1\nPaste code here if prompted > ";
        assert_eq!(links(out), ["https://claude.com/cai/oauth/authorize?code=true&x=1"]);
        assert_eq!(links("go to <https://a.example/x>, then https://a.example/x."), ["https://a.example/x"]);
        assert!(links("http://insecure.example and https:// alone").is_empty());
    }
}
