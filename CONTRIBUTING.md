# Contributing to Splinx

Thanks for helping. Bug reports, small fixes, examples and docs are all welcome. For anything bigger, open an
issue first so we can agree on the shape before you write a lot of code.

## Build

You need stable Rust ([rustup](https://rustup.rs)) and a C toolchain. The platform packages are listed in
[SETUP.md](SETUP.md).

```sh
cargo run --release -p splinx          # the app
cargo build --release -p splinx-cli    # the headless engine, MCP server and batch tools
```

The Python package lives in [`clients/python`](clients/python). It finds `splinx-cli` in this repo's `target/`
folder by itself.

## Check before you push

```sh
cargo fmt --all
cargo xtask ci        # fmt --check, clippy -D warnings, tests, assets, brands, layers, wasm
```

`cargo xtask ci` is what the CI runs. The wasm step needs `rustup target add wasm32-unknown-unknown`.

Python package:

```sh
cd clients/python
uv run --no-project --with numpy --with pillow --with pytest --with pytest-xdist pytest -q -n auto tests
```

Docs site (only when you touch `docs-site/`):

```sh
cd docs-site && npm ci
node scripts/check-mdx.mjs && node scripts/check-math.mjs
```

## Pull requests

- **Small.** One fix or one feature per PR. Several small PRs get reviewed faster than one big one.
- **Tested.** New behaviour comes with a test. A bug fix comes with a test that failed before the fix.
- **Clean.** `cargo fmt` and `cargo clippy -- -D warnings` pass. No new warnings.
- **Cross-platform.** Splinx runs on macOS, Windows, Linux and in the browser. Don't hard-code paths or
  shells, gate desktop-only code with `#[cfg(not(target_arch = "wasm32"))]`, and keep `cargo xtask wasm` green.
- **No panics in shipped code.** No `unwrap()`, `expect()`, `panic!` or unchecked indexing on data from files,
  parameters or messages. Return a `Result` and show the error. Tests may unwrap. Details:
  [docs/development.md](docs/development.md#robustness-splinx-never-crashes).
- **Everything is a command.** A user-visible feature is a command in `crates/engine/src/cmd/` (or
  `UI_COMMANDS` in `crates/ui-egui/src/menus.rs`), so the menus, scripts and the MCP server all reach it.
- **Docs.** If a reader should know about the change, update the page in `docs-site/content/docs` or `docs/`.
- **Assets.** Every new image, icon, font or model gets a row in [ASSETS.md](ASSETS.md) with its author, source
  and licence. Only original work, OSI licences, CC0 or CC licences that allow redistribution.
  `cargo xtask assets` checks it.
- **Clean-room.** Don't copy code, icons, presets or artwork from proprietary apps, and don't copy GPL or AGPL
  code.

Write the PR description in plain words: what changed, why, and how you checked it.

## Where things are

```text
 crates/engine      documents, commands, undo, the command registry
 crates/ui-egui     the app's interface (egui)
 crates/render      document to pixels
 crates/three       3D solids, the ray tracer, glTF
 crates/mcp         the MCP server
 apps/splinx        the desktop app
 apps/splinx-cli    headless engine, MCP, batch runs
 apps/splinx-web    the browser build
 clients/python     the Python package (splinx.draw, splinx.math, ...)
 docs-site          the documentation site
```

Layering between the crates is enforced by `cargo xtask layers`. Nothing below the UI depends on egui.

## Licence

Splinx is MIT licensed. By sending a pull request you agree that your contribution is released under the same
licence.
