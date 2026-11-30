# Splinx documentation

The documentation site: Next.js with Fumadocs, MDX pages in `content/docs`, KaTeX for maths.

```sh
npm install
npm run dev      # http://localhost:3000/docs
npm run build
```

## Structure

Root folders are the sidebar's tabs: `get-started`, `guide`, `agent`, `automate`, `reference`, `internals`.
Every section and every Guide module has an overview (`index.mdx`) and a page per feature.

## Writing a page

- **An example for every feature:** `<Example title="…">` around the code and its result.
- **Screenshots and clips:** `<Shot name="…" alt="…" />` and `<Clip name="…" />` read `public/media/<name>.png|webp|mp4`
  (and `<name>-dark.*` for the dark theme). Until a scene is filmed they show its name in a placeholder frame.
- **Background:** the end of a module: the methods and maths underneath, explained step by step. Put the
  `## Background` heading inside `<Background>` (maths as `$…$`, `$$…$$`).
- **Click paths:** every UI step in order with the app's own labels and icons:
  `<Click><Ui kind="menu">Window</Ui><Ui icon="sx-cube">3D and Materials</Ui></Click>`. Kinds: button, menu, tab,
  panel, tool, field, option, key, canvas. Icons are the names in `assets/icons`.
- **Wording:** plain and professional; no slogans or taglines.
- `<Steps>`/`<Step>`, `<Tabs>`/`<Tab>`, `<Cards>`/`<Card>`, `<Kbd>⌘Z</Kbd>`; `<Planned>` lists what a page not yet
  written will cover.

## The command reference

`content/docs/reference/commands/` is generated; do not edit it. To update it:

```sh
# the app's menus, tools and commands (from the repository root)
SX_DOCS_OUT=docs-site/data cargo test -p splinx-ui-egui --lib export_for_docs -- --ignored
# the engine's commands, every example run headlessly, the pages written
SPLINX_CLI=target/release/splinx-cli python docs-site/scripts/reference.py --check
```

Examples live in `reference/examples/<area>.py` as data: a fixture to start from (`blank`, `shapes`, `text`, `none`)
and the calls to make. `$name` refers to an id a fixture or an earlier call kept (`("saved:path", cmd, params)` keeps
the result's `path`). The page shows the same calls as Python, the picture they draw and the result.
`--check` fails on a failing example, an example for an unknown command, or a command with no example that is not
in `reference/pending.txt`. That list only shrinks. It also fails on a picture that is almost all one colour or
looks the same as another on its page (`scripts/picture_check.py`): a picture has to show what its command does. A
command that changes nothing visible gets `"picture": False` and shows its result; the pictures still waiting for a
fixture that tells them apart are in `reference/pictures-known.txt`, which only shrinks.

## Shortcuts, preferences and MCP tools

`content/docs/reference/shortcuts.mdx`, `preferences.mdx` and `mcp-tools.mdx` are generated too; do not edit them.

```sh
SPLINX_CLI=target/release/splinx-cli python docs-site/scripts/reference_more.py --check
```

The shortcuts come from `data/app.json` and `data/commands.json` (update those first, as above) plus the keys that
are not commands (`FIXED_KEYS` in the script, read from `crates/ui-egui/src/shortcuts.rs`, `canvas.rs`, `present.rs`
and `deck/mod.rs`). The preferences come from `prefs.list` of a headless engine, with one sentence each in
`MEANINGS`; a preference no shipped code reads yet is marked "Not yet in effect". The MCP page lists what
`splinx-cli mcp --headless` answers to `tools/list`, `resources/list`, `resources/templates/list` and `prompts/list`.
`--check` fails on a stale page, a preference without a sentence, or a sentence for a preference that is gone.

## The Python reference

`content/docs/python/<block>/` is generated from the `splinx` package (module pages and block overviews; a block
overview without the generated marker is kept as written):

```sh
SPLINX_CLI=target/release/splinx-cli python docs-site/scripts/python_reference.py --check
```

Examples are cells in `python/examples/<module>.py` (`draw.py` for `splinx.draw`, `math-calculus.py` for
`splinx.math.calculus`), each starting with `# %% <name>`. A cell runs on its own with a headless engine; the PDF,
image or MP4 it writes is shown under it, with what it prints. A function that only returns data has nothing to
draw: its cell starts `# %% <name>  [no picture]` and the page shows what it prints. `--try <modules>` runs only
those (`--cells a,b`: only those examples of them) and stores their results, so `--pages` writes them;
`SX_TRY_PICTURES=<folder>` puts the pictures there instead and stores nothing. `python/pending.txt` lists the names
still without an example and only shrinks. `--check` also fails on a picture that is almost all one colour or looks
the same as another on its page.

## Clips

Clips are filmed from the app itself, headlessly. A scene in `scenes/<name>.json` sets a document up with commands
and then moves the pointer to controls found by their label, clicks, types and presses keys:

```sh
SX_SCENES=docs-site/scenes SX_FILM_OUT=/tmp/film cargo test -p splinx-ui-egui --lib film_scenes -- --ignored
python docs-site/scripts/film.py /tmp/film          # → public/media/<scene>.mp4, -dark.mp4 and posters
```

`SX_SCENE=<name>` films one scene. The pointer, click ripples and key chips are drawn by `film.py`; each scene is
filmed in the light and the dark theme, and `<Clip name="<scene>">` shows the one that matches the reader's theme.
A scene can answer file dialogs (`"pick"`), fill the clipboard for ⌘V (`"clipboard"`), press keys during a drag
(`{"key": "ArrowUp"}` among its points) and, with `"python": true`, run scripts from the Script panel; the steps are
listed at the top of `crates/ui-egui/src/tests_film.rs`.
