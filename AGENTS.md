# Splinx: notes for coding agents

Splinx is an open-source, Rust-native vector app for maths figures and explainer videos. It runs on macOS,
Windows and Linux, and in the browser via WASM. Human contributors: [CONTRIBUTING.md](CONTRIBUTING.md) is the
short version of this file.

## Start here
1. Read [`ROADMAP.md`](ROADMAP.md) for where things stand and what's next. Unless you were given a task, pick work
   from its "Next" list. Vector-editor gaps are listed area by area in [`docs/parity.md`](docs/parity.md).
2. Maintainers may keep local notes in the gitignored `plan/` folder. Read `plan/STATUS.md` when it exists.
3. Work in small steps: plan, implement with tests, verify (look at the result), then commit.

## Non-negotiables
- **Clean-room.** Never read, disassemble or copy anything from proprietary apps. Never copy their icons, artwork, presets or wording beyond feature names. Behaviour comes from public docs and black-box observation with synthetic documents only; reference screenshots are never committed. Never copy GPL/AGPL code (Inkscape, lib2geom…).
- **Assets: no Adobe iconography or images — ever (absolute rule, from the project owner).**
  - Never add, copy, trace, redraw-from, embed or ship any icon, image, artwork, cursor, preset, swatch/brush/symbol/pattern/style library, ICC profile or screenshot from Adobe products or from any other source whose licence doesn't allow it.
  - Every image, icon, font or other asset must be one of:
    - original work created for Splinx by a contributor (who licenses it MIT);
    - OSI open source;
    - public domain / CC0;
    - Creative Commons with redistribution allowed.
  - **Every asset file must have a row in [`ASSETS.md`](ASSETS.md)** (path, author, source URL, licence, notes). Put licence texts next to the assets (e.g. `assets/fonts/OFL-*.txt`) and summarize them in `NOTICE`.
  - `cargo xtask assets` (run by `cargo xtask ci`) fails on any unattributed asset.
  - **Never commit a font file beyond the bundled fonts listed in [`ASSETS.md`](ASSETS.md).** Chinese, Japanese and Korean text (documents and UI) uses the installed system fonts. Details: `docs/development.md` › Fonts.
  - Code and original assets are MIT (`LICENSE-MIT`, `NOTICE`).
  - Prefer art generated in code for defaults (swatches, brushes, symbols, patterns, cursors). If the provenance of an asset is unclear, don't add it.
- **Never crash: no panics in shipped code.** A crash loses the user's unsaved work. Files, pasted data, MCP and control messages, and command params are all untrusted input.
  - Fallible work returns `Result` (or `Option`); callers handle it or propagate it with `?`. Failures reach the user as an error message (`EngineError` for commands, the crate's own error type or `String` below the engine), never as an abort.
  - Workspace clippy lints ban these outside tests, so `cargo xtask ci` fails on them: `unwrap()`, `expect()`, `panic!`, `unreachable!`, `todo!`, `unimplemented!`. Use instead: `?`, `.ok_or(…)?`, `let … else { return … }`, `if let`, `unwrap_or` / `unwrap_or_default` / `unwrap_or_else`, `.first()` / `.last()` / `.split_last()`, and a real error for a match arm you believe is impossible.
  - Don't panic implicitly either: use `.get(i)` instead of `v[i]` or `&s[a..b]` when the index comes from data. Don't divide integers by something that can be zero, cap sizes and counts read from input (allocations, images, loops), and check that floats are finite before casting them or looping on them.
  - Don't silence errors just to satisfy the lint: use `let _ =` or `.ok()` only where ignoring the failure is the right behaviour, with a comment saying why.
  - Tests may unwrap and panic (`#[test]`, `#[cfg(test)]`, `tests/`, `testkit`). Integration-test files start with an `#![allow(…)]` for that.
  - `splinx_engine::guard` is the last line of defence. Every entry point (commands, tool events, MCP requests, the UI frame, control requests) catches a panic, rolls the document back and reports an internal error. It exists for bugs and doesn't replace `Result`: wasm aborts on panic, so the web app has no safety net.
  - Untrusted input is fuzzed (`engine/tests/import_fuzz.rs`, `engine/tests/command_sweep.rs`, `format/tests/prop_format.rs`, `mcp/tests/protocol_props.rs`). Extend these when you add an importer, a parser or a protocol method.
- **Everything is a command.** User-visible behaviour = a command in `crates/engine/src/cmd/*` (id, label, menu path, shortcut, params doc, `enabled`, `run`) + tests. Tools emit commands (Begin/Preview/Commit). UI-only commands live in `crates/ui-egui/src/menus.rs` (`UI_COMMANDS`). The control channel and MCP reach all of them.
- **Layering** is enforced by `cargo xtask layers`. Nothing below L6 depends on egui/eframe/winit/rfd.
- **The UI is thin**: panels read engine state and act through `app.run(id, params)`. Colours come from `theme::Tokens`.
- **Rust only** (no handwritten JS/TS). **Never break wasm** (`cargo xtask wasm`). Exception: `clients/python` is the Python client and figure-drawing package (not part of the app); keep it in step with the control protocol.
- **Test corpora.** Never commit large binary fixtures to this repo; fetch them pinned by commit and sha256-verified (`cargo xtask corpus`).
- **Quality gates** before every commit: `cargo xtask ci` (fmt, clippy -D warnings including the no-panic lints, tests, assets, brands, layers, wasm). Small PRs, one change each, with a plain description of what changed and how it was checked.
- **Cross-platform.** Every feature works on macOS, Windows and Linux; desktop-only code sits behind `#[cfg(not(target_arch = "wasm32"))]`.
- **Docs.** When a change affects what a reader should know, update `docs-site/content/docs` (and `docs/` for internals) in the same PR.

## Running and looking at the app
- `cargo run --release -p splinx -- --control 7979 [file.svg|file.splinx]` (sibling apps' agents use the same default port: if the log says it failed to bind, pick another port — otherwise your requests reach a different app).
- Drive it: JSON lines on `127.0.0.1:7979`, e.g. `{"id":1,"method":"engine.execute","params":{"command":"shape.rectangle","params":{"x":10,"y":10,"width":100,"height":50}}}` then `{"id":2,"method":"ui.screenshot","params":{"path":"/tmp/shot.png"}}`. Methods: `crates/ui-egui/src/control.rs`.
- **For UI work, look at the result** (take `ui.screenshot`, read the PNG). `ui.screenshot` needs a presented frame: if it errors (screen locked), check the art with `ui.render` / `splinx-cli run … --export x.png`, and cover panels with a headless egui frame test (see `panels/transparency.rs` tests).
- **Performance:** `splinx-cli perf` checks the budgets (render/pan/zoom, hit test, save/open, SVG, Pathfinder) on a synthetic 50k-path document; `splinx-cli bench FILE` times one file. Run them before and after renderer, format or geometry changes, on an idle machine (the report warns when the load average makes timings noise).
- MCP: `splinx-cli mcp` (see `docs/mcp.md`).
- Parallel agents: separate `CARGO_TARGET_DIR` per agent; edit only the crates you own; write manifests atomically. Each target dir grows to ~30 GB: delete yours when you finish (a full disk fails links with `errno=28`).

## Roadmap
[`ROADMAP.md`](ROADMAP.md) is the short public picture; [`docs/parity.md`](docs/parity.md) holds the detailed vector-editor tracking (by dimension, the gap list, milestones, the parity table).
- When a task lands, update the ROADMAP table if it moves an area forward, and in `docs/parity.md` the milestone row, the parity-table row (score, missing items, hours), "Shipped so far" and the gap list.
- Grade by behaviour, not by whether a menu item exists. Scores are self-assessed, so err low.
