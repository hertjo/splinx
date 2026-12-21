# Development

## Web build

`apps/splinx-web` runs the same `SplinxApp` in the browser through eframe's web runner. The renderer is wgpu: WebGPU where the browser has it, WebGL2 otherwise. It is Rust only; the only JavaScript is the glue wasm-bindgen generates.

```sh
brew install trunk                 # or: cargo install trunk --locked
rustup target add wasm32-unknown-unknown
cd apps/splinx-web
trunk build --release              # writes ../../dist/web (index.html, .js glue, .wasm)
trunk serve --release              # dev server on http://127.0.0.1:8766
```

Any static file server works for `dist/web`, for example `python3 -m http.server 8766` inside that directory. The release `.wasm` is about 17.5 MB, or 7.1 MB gzipped, so serve it with compression.

URL flag: `?webgl` forces the WebGL2 backend.

How the web shell (`apps/splinx-web/src/web.rs`) differs from desktop:

- **Open** sets `Services::open_async`, which shows `rfd::AsyncFileDialog`. The bytes arrive in `Services::inbox`, which the app drains every frame.
- **Save / Save As / Export** go through `Services::download`: a Blob, an object URL and a temporary `<a download>`, all created from Rust. There is no save dialog, so the suggested name becomes the download name.
- **Drag-and-drop:** `WebShell` takes the frame's `dropped_files` before the app sees them, reads each with `DroppedFile::bytes_async` and pushes the bytes into the inbox. (The app's synchronous drop path is compiled out on wasm32.)
- **No control server:** browsers can't listen on TCP. To automate the web build, drive headless Chrome with `--remote-debugging-port`.
- Quick smoke test: `"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --enable-unsafe-webgpu --screenshot=web.png --window-size=1440,900 --virtual-time-budget=15000 http://127.0.0.1:8766/` (headless Chrome on macOS gets a real WebGPU adapter).

## Script panel

The Script tab of the Inspector (Window › Script, `window.panel {panel: "script"}`) is a Python code editor for the
figure-drawing package in `clients/python` that runs the script against the app itself, so the figure appears in a
document of its own and updates in place on every run.

- **Editor** (`crates/ui-egui/src/code_editor.rs`): an `egui::TextEdit` with a layouter that colours a small
  hand-written Python tokenizer (keywords, built-ins, strings in every quote style with f-string fields as code,
  numbers, comments, decorators, names after `def`/`class` and called names). Hovering a colour literal (`#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, in a string or not) shows a tooltip with its swatch (a checkerboard behind translucent ones) and its hex and rgb values; only the hovered line is read. Colours are `theme::Tokens`
  (`code_bg`, `code_gutter`, `code_line`, `syn_*`, readable at 4.5:1 or better in both palettes, tested). Line
  numbers in a gutter that stays put while long lines scroll sideways, the current line banded. Tab inserts four
  spaces (indents every selected line), Shift+Tab dedents, Enter keeps the indentation (one level more after a `:`,
  one less after `return`/`pass`/…), ⌘/ toggles comments, ⌘↩ runs, ⌘S saves the script; undo is the text edit's.
- **Which Python** (desktop only, `apps/splinx/src/python_finder.rs`, through `Services::find_python`):
  `$SPLINX_PYTHON` wins; Preferences › Performance & Storage › Script Panel › Python Interpreter (`scriptPython`)
  names one (a path or a command on the PATH), or `uv`, which runs scripts as
  `uv run --no-project --with numpy --with pillow python <script>` (uv provides the packages itself). Empty (Auto,
  the default; `python3`, the default of earlier versions, counts as Auto) picks the first suitable candidate: an
  active virtualenv (`$VIRTUAL_ENV/bin/python3`), `~/.cache/splinx-venv/bin/python3`, uv (on the PATH, or in
  `~/.local/bin`, `~/.cargo/bin`, `/opt/homebrew/bin`, `/usr/local/bin`), `python3` on the PATH, then
  `/opt/homebrew/bin/python3`, `/usr/local/bin/python3`, `/usr/bin/python3` ("the PATH" is the extended one below). A Python is suitable when `python -c "import numpy, PIL"` exits 0 within 8 s; when none is, the first one
  that exists runs scripts anyway. The search runs on a thread of its own, once (again when the preference changes),
  when the panel or Preferences first shows or a run needs it; a run asked for meanwhile starts when it ends
  (`script.status` state `findingPython`). The Run button's tooltip and the output's status line say which Python
  runs (`Python: ~/.cache/splinx-venv (numpy ✓)`), and so does the note under Python Interpreter (an "Auto"
  placeholder when it is empty); `script.status` has it as `python {kind, program, label, ready, source, uv}`.
- **Running** (desktop only, `apps/splinx/src/scripts.rs`, through `Services::run_script`): that Python runs
  on the script's file, or on a copy in the temporary folder while it has unsaved changes, in the script's folder
  (else the home folder). The environment has `SPLINX_PORT` (the app's control port), `SPLINX_LIVE=1` and a
  `PYTHONPATH` with the package folder (`scriptPythonPath`; empty: `clients/python` two folders above the binary,
  else the repository the app was built from) and the script's folder. Without `--control` the app starts its
  control server when the first script runs, on a free port of 127.0.0.1 (`Services::start_control`), and remembers
  it (`SplinxApp::control_port`). Output streams into the console line by line; ■ Stop kills the process.
- **PATH** (`crates/engine/src/search_path.rs`): an app opened from the Finder, the Dock or `open` inherits
  `/usr/bin:/bin:/usr/sbin:/sbin`, so a script calling `sx.tex(...)` couldn't find Homebrew's `tectonic`. Scripts,
  the Python search and the app's own tectonic/pdftocairo runs get `search_path::child_path()`: the inherited PATH
  (order kept, each folder once), then the active Node of the usual version managers (`search_path::node_dirs`:
  nvm's default alias resolved to `~/.nvm/versions/node/<newest match>/bin`, else its newest install; fnm's
  `aliases/default/bin`; `~/.volta/bin`; `~/.asdf/shims`; `~/.local/share/mise/shims`; `$N_PREFIX/bin` and n's
  newest cached version; their `*_DIR`/`*_HOME` variables count), then whichever of `/opt/homebrew/bin`, `/opt/homebrew/sbin`, `/usr/local/bin`,
  `~/.cargo/bin`, `~/.local/bin` and `/Library/TeX/texbin` exist (Linux: `/usr/local/bin`, `~/.cargo/bin`,
  `~/.local/bin`, Linuxbrew, `/usr/local/texlive/bin`; Windows: only `%USERPROFILE%\.cargo\bin`), then the folders
  of the user's shell PATH. The app asks the user's login shell for it (the user database's shell via getpwuid,
  else `$SHELL`, else `/bin/sh`; `SPLINX_LOGIN_SHELL` names another, for tests) as `<shell> -l -c` (a login
  shell, not an interactive one: without a terminal an interactive shell can wait for one for good, and the
  app once collected hundreds of such shells), once per app session, on a thread of its own at startup (marked
  output, so startup noise is skipped; 3 s timeout, remembered; `SPLINX_NO_LOGIN_PATH=1` skips it, Windows never
  asks); until it answers it is simply left out. Folders added only in `.zshrc`/`.bashrc` aren't seen. Processes
  the app starts (scripts, the agent and its MCP server, the agent's shell commands, the Python probes) get
  `search_path::child_env()`: its PATH and `SPLINX_NO_LOGIN_PATH=1`, so `splinx-cli` and the MCP server never
  ask again. A process with a controlling terminal never asks: its PATH is the terminal shell's already. The shell runs in a process group of its
  own, started through `/bin/sh` with a watchdog beside it that kills the whole group one second after the timeout,
  so neither the shell nor anything its startup files started outlives a short CLI run that exits first; the asking
  process also kills the group as soon as the shell answers or times out. The shell writes into an unlinked temporary
  file, not a pipe: with a pipe whose reader has exited, zsh's printf raises SIGPIPE and its exit hooks, run from the
  signal handler, can deadlock a forked hook on the stdio lock for good.
  **Live** runs on save and ~0.8 s after typing pauses. On the web the panel says scripts run in the desktop app.
- **Errors** (`crates/ui-egui/src/script_output.rs`): traceback frames (`File "…", line N`), the package's errors
  (`… failed at <file>:<line>: …`) and `sx.check()` report lines (`(<file>:<line>; …)`) that name the script are links
  to that line; the gutter marks the line that failed (red) and the lines layout reports name (amber). A failed
  import (`ModuleNotFoundError: No module named 'X'`) adds a note under the output: the module isn't installed for
  that Python, with the command that installs it (`<python> -m pip install <package>`, import names mapped to their
  packages: `PIL` → `pillow`, `cv2` → `opencv-python`, `sklearn` → `scikit-learn`, `yaml` → `pyyaml`…) and buttons:
  Copy command (pip never runs by itself), Use uv (when uv is installed: sets `scriptPython` to `uv` and runs
  again) and Choose Python… (`edit.preferences {focus: "scriptPython"}` opens Preferences at that field).
  `script.status` has it as `missingModule {module, package, command}`. The parsers read untrusted text: unit tests
  and proptests.
- **Script tabs** (`crates/ui-egui/src/script_tabs.rs`) let the panel switch between two Python files.
  The selected buffer uses the existing editor and runtime. Preferences keep the other buffer under
  `script_partner`. Switching exchanges the two editor states, runtimes and track views, so the
  recording and visual comparison stay with the file that produced them. Distinct result documents
  also select their scripts when the user switches document tabs.
- **Commands** (`UI_COMMANDS`): `script.tabs`, `script.switch {index}`, `script.closeTab`, `script.new`, `script.open {path?, tab?}`, `script.save {path?}`, `script.run` (⌘↩, only
  while the panel shows or its editor has the keyboard), `script.stop`, `script.live {on?}`, `script.goto {line}`,
  `script.setText {text}`, `script.text` (the script), `script.python` (how scripts' Python runs), `script.clearOutput`, `script.status` (state, exit code, output, markers),
  `script.params`, `script.param.set {name, value}`, `script.param.reset {name?}`, `script.timeline.*` (below), `script.sourceOf`, `script.objectsOf` (Click to source). New
  and Open ask before replacing unsaved changes (`discard: true` skips the question).
- **What changed between runs** (`crates/ui-egui/src/script_diff.rs`, `script_changes.rs`): while a script runs,
  the first control request it sends with a document active snapshots that document before the request runs (its
  layer list: shared `Arc`s, no copy of the art). Live mode activates the figure's document before it deletes and
  redraws it, so the snapshot is the previous run's figure, whichever document the script draws into; nothing is
  needed on the Python side. When the run ends, the snapshots of documents whose revision moved are compared with
  their art (the active one wins; an empty snapshot, a figure's first run, shows nothing). Objects get new ids on
  every redraw, so they are matched by content: each object under the layers (a group, compound path or text is one)
  has fingerprints of its geometry (anchors quantized to 0.01 pt), appearance, structure and size (to 0.5 pt, so a
  label moved by a script that rounds its coordinates still matches) and text. Identical fingerprints are unchanged
  (a multiset match, duplicates counted); the rest pair as changed by geometry (recoloured), text, structure and look
  (moved), look among close objects (reshaped), then kind among mostly overlapping ones (few left only); what is left
  was added or removed. Everything is hashed into buckets, so tens of thousands of objects cost one pass; every pair
  in a bucket is weighed only while the bucket is small. The canvas outlines added objects in `diff_added`, changed
  ones in `diff_changed` (a ring around a stroke, their old outline dashed beside them) and removed ones as dashed
  ghosts in `diff_removed` (theme tokens, both palettes), with a summary pill over the canvas. It holds a second and
  fades out by 2.5 s, repainting only meanwhile; the Changes pill (`script.showChanges {on?}`) keeps it until the next
  run. At most 5,000 objects are outlined (the summary counts the rest). Holding the toolbar's Previous button (or
  `script.compare {on?}`) draws the art as the run found it instead (a cached copy of the document with the
  snapshot's layers; the document, its undo history and its saved state are untouched). The output's status line
  reads `0.4 s · 12 unchanged · 3 changed · 1 added · 2 removed` (or `No visual changes`), and `script.status` has
  `changes {document, unchanged, changed, added, removed, summary, outlined, more}`, `showChanges` and `comparing`.
- **Parameters** (`crates/ui-egui/src/script_params.rs`, `clients/python/splinx/params.py`): `sx.slider(name, lo,
  hi, default, step)`, `sx.checkbox(name, default)`, `sx.param(name, default, lo, hi, step)` and `sx.color(name, hex)` declare values a figure reads. In a normal run they are their
  defaults, or what `$SPLINX_PARAMS` (a JSON object `{name: value}`, or the path of a file holding one) gives them
  (clamped into a slider's range, rounded for an int, ignored when of the wrong type). In live mode the package
  reports the declared parameters with the UI command `script.params {params: [{name, kind, value, default, min?,
  max?, step?, options?, label?}]}`, sent right before the script's next request (declaring several costs one round
  trip), or at exit; an app without the command ignores it. The panel shows a Parameters strip above the output (at
  most ~40 % of the editor's height, collapsible, with Reset): a slider with its value for `number` and `int`, a
  switch for `bool`, a dropdown for `choice`, a colour well for `color` (theme tokens). Moving a control runs
  `script.param.set {name, value}`: the value is kept per script (its file, else `untitled.py`) with the UI
  preferences, and the script runs again with the values set in `SPLINX_PARAMS` (the runner never passes an
  inherited one on). Re-runs are throttled: at most one start per 100 ms (~10 runs a second), always with the latest
  values; a run under way is cancelled for new values unless the script is quick (its last run took ≤ 0.5 s), which
  is let finish so every step shows. These runs don't outline what changed (it would flash at every step).
  `script.param.reset {name?}` forgets the values and runs again. A clean run that declares nothing removes the strip;
  a failed run keeps it. The report is untrusted input: validated and capped (64 parameters, 100 options, names of
  64 characters), unit tests and proptests. `script.status` has `params` (each with the value its control shows).
- **Timeline** (`crates/ui-egui/src/script_timeline.rs`, `Anim.preview` in `clients/python/splinx/anim/export.py`): in live
  mode an `sx.Anim` draws every frame (default `duration × fps`, at most 5400; frames share the objects that stay the same from one to the next) into the app's document named after
  it, one batch per frame: the scene's commands, then `script.timeline.frame {frame, clear}`, which keeps the
  document's layers as that frame (shared `Arc`s, no copy of the art) and empties the document for the next one;
  `script.timeline.begin {name, frames, fps, duration, loop}` comes first and `script.timeline.end` last (an app
  without the commands: the script runs on without a timeline). `frames()`, `mp4()` and `web()` preview once first.
  The panel shows a Timeline strip above the output: play / pause, loop, a scrubber, `frame / frames` and the time.
  Showing a frame swaps its kept layers into the document (no undo step, the selection cleared, a document without
  unsaved changes stays so), so scrubbing never re-runs the script; playback steps at the animation's frame rate
  and wraps when Loop is on (it starts as the animation's `loop`; a frame's time follows `sx.Anim.t`). A re-run of
  the same animation (an edit, a parameter) records into a second recording while the first stays: the strip, its
  segments, playback and scrubbing keep working on the old frames and the document keeps showing the frame shown
  (each new frame is drawn over it and taken off again; the new frame of the moment shown replaces it as soon as it
  is drawn); the new recording takes over complete, at the same moment, and a run stopped half way leaves the old
  one (`begin` answers `rerecording: true`, so `sx.Anim.preview` doesn't empty the document first; `script.status`
  has `timeline.rerecording {recorded, frames}`). A re-run keeps the moment shown and the Loop choice; a clean run that records nothing removes the strip;
  animation runs don't outline what changed. A sequence (`sx.Sequence`) also sends `segments: [{label, start,
  end}]` (its plays and waits, in seconds); they show as labelled spans under the scrubber, lined up with it, the
  one holding the frame shown outlined, and clicking one shows its first frame. `script.timeline.seek {frame? | t? |
  segment?}`, `script.timeline.play {on?}`, `script.timeline.loop {on?}`, `script.timeline.speed {speed}` (0.05–8 × real
  time, the strip's speed menu: 0.1× to 4×; faster skips frames to keep time, slower holds them, a change goes on
  from the moment shown; kept with the preferences); `script.status` has `timeline` (with
  `segments` and the current `segment`). Slides (`sx.slide`) come as `slides: [{label, start, end, loop?}]`: ticks
  over the scrubber mark where each ends (a click shows it, `script.timeline.seek {slide}`).
- **Present mode** (`crates/ui-egui/src/present.rs`): View › Present (F5, `script.present {on?, slide?, step?}`)
  shows the timeline's animation full screen on black with the panels hidden, one slide at a time: → / Space /
  PageDown / Enter / a click play the next slide (a slide still playing finishes at once) and it holds its last frame
  (a `loop` slide plays its span while held); ← / PageUp / Backspace / a right click jump back to the previous
  slide's end, Home to the first slide's start, End to the last slide's end, digits + Enter to that slide; B blanks
  the screen, Esc or F5 leave. Every key is the presentation's while it runs (no tool or shortcut behind it). An
  animation without slides is one slide. `script.status`'s `timeline` has `slide` and `presenting {slide, slides,
  phase, blank}`.
- **Export** (`crates/ui-egui/src/script_export.rs`, `Anim.export` in `clients/python/splinx/anim/export.py`, the
  `timeline_export` MCP tool in `crates/mcp/src/export_tool.rs`): the strip's Export… and File › Export Animation…
  open a dialog (MP4 1080p / 4K = 3840 px wide, GIF, WebP 1080p, PNG frames; the frame rate, default the
  animation's; background document / transparent (WebP, PNG frames) / a colour; the file, default
  `~/Desktop/<name>.<ext>`). Nothing edits the script: the panel's current script runs again in the background
  with `SPLINX_EXPORT={format, width, fps, bg, path, name}` and without `SPLINX_PORT` / `SPLINX_LIVE`, and
  `Anim.preview()` of the animation named `name` renders the export headless at full frame rate and resolution
  (scale = width / the animation's width, parallel workers, the existing mp4 / gif / webp code) while the
  script's own `mp4()` / `gif()` / `webp()` / `frames()` / `web()` write nothing. It reports `@@splinx-export
  {total | frame | done}` lines on stdout; the status bar and the strip show the progress, a click on the strip's
  button cancels. `script.export {format?, preset?, width?, fps?, bg?, path?}`, `script.export.status {id?}`,
  `script.export.cancel`, `script.export.dialog`; the agents' `timeline_export` tool starts one and waits for the
  file (an id to keep waiting on for clients that cancel slow tools), asking first like every tool that writes.
- **Click to source** (`crates/ui-egui/src/script_source.rs`): every object a run draws keeps the script line that
  drew it, the script's lines that called that code and the run's number (`source` on its create request, see
  `docs/control-protocol.md`; runtime only). Only the last run's objects link to the editor (its text is what that
  run ran). Selecting one, with the panel showing, bands its line in the editor (the lines that called it fainter, an
  accent bar in the gutter) and scrolls to it without moving the cursor or the keyboard; Show Source Line
  (`script.sourceOf {id?, goto?}`, ⌘⌥L, the canvas context menu, Window › Script) does so for the selection and shows
  the panel. Holding ⌥ over an object with a Selection tool shows `line 9 ← 12` by the pointer.
  The other way, the line under the pointer in the editor (else the cursor's line while the editor has the keyboard)
  outlines on the canvas every object of the last run it drew, or that code called from it drew (accent halo, at
  most 5,000 outlines, worked out again only when the line or the document changes); `script.objectsOf {line?,
  select?}` lists or selects them.
  The gutter counts the objects each line drew in the active document (any line of their call chain, `99+` past 99;
  counted again only when the document or the run changes); clicking a count selects them.
- The script, its file, Live, the console's height and the parameter values are kept with the UI preferences; the
  first Script panel shows a starter figure.

## Agent panel

A chat with a coding agent, docked at the window's right edge (resizable, 280–900 pt) or floating
(`agent.float`); ⌘E, Window › Agent or the command palette open it (`agent.panel`). Desktop only: the
runtime is compiled out of the web build, where the commands say so.

- **Agents** (`crates/agent`, `splinx-agent`, L6; ui-egui depends on it off wasm only): an Agent Client
  Protocol client built on the official `agent-client-protocol` crate (protocol v1, `process` feature, a
  futures executor on a thread of its own). The header's picker chooses Claude Code
  (`npx -y @agentclientprotocol/claude-agent-acp@latest`), Codex (`npx -y @agentclientprotocol/codex-acp@latest`)
  or a custom command (`agent.use {agent, command?}`). The adapters are fetched by npx on first use and are never
  vendored; they use the agents' own logins, and Splinx never sees or stores credentials. The program is resolved on
  the extended PATH (Script panel › PATH) so an app opened from the Finder finds `npx`; `npx` and `node` must be
  found (the picker's Settings › *Node.js (npx) path*, `agent.nodePath {path?}`, checked; else `$SPLINX_NPX`; else the
  extended PATH), start by their absolute path and put their folder first on the agent's PATH, so the `node` npx runs
  is its own. When Node.js isn't found the chat says where it looked and to install it or set the path. The session works in the
  folder the composer's chip shows (`workingDir`: chosen, else the active document's folder, else home).
- **Protocol:** initialize, `session/new` (cwd, MCP servers), `session/prompt`, streamed `session/update`
  (answers, reasoning, tool calls and updates, plans, modes, options), `session/request_permission`,
  `elicitation/create` (form mode; the client advertises `elicitation.form`, which is what makes the Claude Code
  adapter offer its structured question tool and forward it),
  `session/cancel` (Stop), `session/set_mode` (`agent.mode`) and `session/set_config_option` for the model
  option (`agent.model`, remembered per agent). The crate exposes plain types (`Event`, `Command`, `ToolCall`…)
  and caps the agent's text. An in-process mock agent (`splinx_agent::mock`) drives the tests.
- **Speed:** the UI only drains events (at most 2,000 a frame) and is woken by the session thread. The chat is
  virtualized: entries far from the view only take their measured height (a 1,500-entry chat draws in
  ~0.15 ms; `long_chat_frame_time`, ignored, measures it). Markdown is parsed once per change (at most every
  60 ms while an answer streams), diffs once per tool update, formulas once per size and colour.
- **Rendering** (`agent/markdown.rs`, `md_view.rs`, `view.rs`): pulldown-cmark → blocks: headings, lists and
  task lists, quotes, tables, rules, fenced code (Python coloured with the Script panel's tokenizer, Copy),
  inline styles and links. `$…$` and `$$…$$` are typeset by the Live equations pipeline (`TexJobs`, the
  `Typesetter` memo) on worker threads and drawn as textures in the text colour; until then, without LaTeX or
  on an error, their source shows. Tool calls are cards (status, kind, `+n −m`, input, output, unified
  diffs with three lines of context); plans, reasoning and permission requests have their own cards.
- **Tool activity** (`agent/activity.rs`): tool calls, answered permission requests, reasoning and answered
  question cards between two agent messages form a group. The group the agent works on stays open; once the
  agent writes again or the turn ends it folds into one row (`▸ 7 tool calls · 2 edits · 1 approval · 4.2 s`,
  small icons, the edited files and tool names on hover) that opens it with a 0.16 s clipped animation (the
  scroll area stays anchored at the newest message). Open permission requests, open question cards and failed
  calls (`1 failed` in red on the row) stay visible under it; the user's `!command` blocks never join a group
  and shrink to their header row once the next message goes out. The header's ⋯ menu has Expand All /
  Collapse All (`agent.expandAll {on?}`); `agent.group {index, open?}` opens or closes one group. Which groups
  are open is kept with the chat; tool calls keep their start and end times for the row's duration. Folded
  entries are never laid out (a 1,500-entry chat draws in ~0.2 ms folded or expanded).
- **Permissions** (`agent/permission.rs`, policy in `splinx_engine::agent_permissions`): every request is
  judged before a card shows. Reading, Splinx's own commands on the open documents and the agent's reads
  and edits inside its working folder run at once; a file outside it, a shell command, Python, the network,
  a plug-in install or a change to the agent's own settings (`.claude/`, `CLAUDE.md`…) shows one card with a
  sentence, the exact path, command or address, and Allow once / Allow for this workspace / Deny
  (`agent.permission`). "This workspace" is kept per working folder in `agent-permissions.json` in the
  support folder, keyed by the exact resource (`agent.permissions {forget?}` lists or clears it); a denial
  holds for the rest of the turn, so a retry is denied without a second card. The panel's own commands
  (`agent.*`) are refused to the agent, and synthetic keys and clicks are refused while a card waits. The
  agent is always answered "once", so no rule persists in its own settings. Every MCP tool declares a
  permission class in `TOOL_CLASSES` (a test in `splinx-mcp` fails otherwise).
- **Questions** (`agent/question.rs`): a form elicitation becomes a question card: per question a header chip,
  the text, its options as rows with descriptions (radio buttons for one choice, checkboxes for several) and an
  "Other…" field when the form has one (the adapter's `question_<n>_custom` fields, or a field titled Other);
  boolean fields are Yes / No, number fields free text. Submit (⌘↵, also from an empty composer) answers
  `accept` with the fields, Skip `decline` (the agent goes on without), Stop `cancel`; a turn that ends first
  voids the card. Answered cards collapse to "You chose: …". Keys while a card is open and no field has the
  keyboard (taken before the canvas shortcuts): ↑ / ↓ rows, Space / Return pick (or type in Other…), 1–9 pick
  an option of the focused question. The tool call that asked (Claude Code's) shows only as its card.
  `agent.answer {id?, answers?, skip?}` answers from the control channel; `agent.status` lists the cards.
  Agents whose adapter doesn't forward a question tool (Codex drops its own) get Splinx's `ask_user` MCP tool
  (`crates/mcp/src/ask_tool.rs`): it shows the same card through `agent.ask` (1–4 questions, 2–6 options, every
  question with Other…, a timeout, default 10 min) and polls `agent.askStatus` until it is answered, skipped,
  stopped (Stop) or expired. The session's MCP server gets `SPLINX_AGENT=<agent id>`; for agents other than
  Claude Code one call waits at most 50 s (Codex cancels MCP calls after 60 s) and hands back a `wait_id`.
  The guide makes asking a rule: before non-trivial work with real choices open (style, palette, layout, which
  document, static or animated, scope, duration, file output), ask with a structured question tool (2–4 options,
  the recommendation first and marked "(Recommended)", related questions batched, nothing with an obvious
  default), then go on without asking again; when blocked, ask instead of working around it. The first message
  repeats it, and `ask_user`'s description says the same. While a card is open the chat says "Waiting for your
  answer" instead of "Thinking".
- **Canvas** (`agent/canvas.rs`): every session gets Splinx's MCP server, `splinx-cli mcp --connect
  127.0.0.1:<port>` (the CLI next to the app binary, else on the PATH; the control server starts on demand,
  localhost only; `agent.canvas {on?}` turns it off). Splinx's read-only tools run without asking; the
  others ask. Context chips (the composer's @ menu, `@document`, `@selection`, `@script` in a message,
  `agent.attach`) attach `document.inspect`, the selected objects or the Script panel's script.
  What the agent's tools change shows at once: after handling control requests the app asks for
  another pass (it never waits for the next input event), and a document they make, make active or
  change comes out from under the Home screen (a new one is the active tab, fitted to the window).
  The Script panel's MCP tools (`script_run`, `script_status`, `script_get`, `timeline_control`,
  `python_help`; `crates/mcp/src/script_tools.rs`) let the agent write a figure or an animation
  as a script the user sees in the panel, run it there (its timeline plays in the app) and read
  the package's help from the Python scripts run with (`script.python`); running a script and
  driving the timeline ask first, reading doesn't. Two read-only tools review an animation without
  playing it (`crates/ui-egui/src/script_review.rs`): `timeline_contact_sheet` (`script.timeline.sheet`:
  evenly spaced or listed recorded frames rendered off screen into one image, each under its frame
  number and time) and `check_animation` (`script.timeline.review`: the layout check's issues per frame
  range, which `Anim.preview()` collects while recording and sends with `script.timeline.end {check}`,
  about 0.1 ms a frame; one-frame flicker, a frame whose 8-pixel tiles differ from both neighbours
  far more than the neighbours differ from each other, on ~128 px renders; and with `compare_to` the last frame against a PNG/JPEG or
  another frame: max / mean difference, the share of pixels that differ and a difference image). The
  guide and the skills make a review pass with both a rule before an animation is called done.
  `script_profile {count?, frames?, scale?, raster?}` times the panel's script headless with the
  scripts' Python (`python -m splinx profile`: python / engine / raster per frame, shapes, the
  slowest frames), on its saved file when it has no unsaved changes, else on a temporary copy.
  Example search (`crates/mcp/src/example_tools.rs`, read-only, with or without the app):
  `find_examples {query, pack?, limit?}` ranks the package's example scripts (`clients/python/examples`,
  found next to the package the app's scripts run with, `$SPLINX_EXAMPLES`, or this repository's) by
  the query's words in their file names, docstrings, a small hand-written tag map (`TAGS`) and the pack
  and API names they use, and returns the best (default 3, at most 5) with their path, a one-line
  description, their packs and their first 60 lines; `get_example {path}` returns one in full (paths
  inside the folder only). The guide and the skills say to start from the closest example.
  Every session gets a short guide to working in Splinx (`crates/engine/src/agent_guide.md`,
  `splinx_engine::AGENT_GUIDE`): draw simple static things with the tools; animations, sliders,
  data-driven and iterative figures as `splinx` scripts run with `script_run`, whose timeline plays
  in the app (never frames rendered elsewhere or a browser). It is the MCP server's instructions
  with the desktop app, and `session/new` asks to append it to the system prompt
  (`_meta.systemPrompt.append`, read by adapters that support it, ignored by others); the first
  message points at it. A `list_commands` search for animation words (`anim`, `timeline`, `gif`,
  `video`…) or script words (`slider`, `python`…) answers with a hint and the `script.timeline.*`
  or `script.*` commands.
- **Workspace, skills and house style** (`crates/engine/src/agent_workspace.rs`, `agent/workspace.rs`,
  `agent/style_prefs.rs`): unless the user picks a folder (the composer's chip; right-click › Use the Agent
  Workspace or `agent.workingDir {path: null}` goes back), sessions and `!` commands work in the agent workspace,
  `Agent Workspace/` in the support folder (`~/Library/Application Support/Splinx` on macOS;
  `$SPLINX_SUPPORT_DIR` puts the support folder elsewhere, for test runs). When a session starts the folder is
  created and its generated files are rewritten when they changed: `CLAUDE.md` and `AGENTS.md` (what Splinx is,
  the workflow, the packs with their entry points, the quality checklist and the house style) and the Agent
  Skills, `.claude/skills/{splinx-figures,splinx-animation,splinx-motion,splinx-chemistry,splinx-math,splinx-math-prob,splinx-math-motion,splinx-slides,splinx-3d,splinx-narration}/SKILL.md`
  (`crates/engine/src/agent/`), which the Claude Code adapter loads from its working folder. Other agents, or
  another folder, get the files' paths in the first message. The house style is `style.json` in the support folder
  (named palette colours and backgrounds, fonts, what to avoid, rules; written with the default on first use),
  edited in Preferences › Agent Style (OK writes it when it changed; the next session's `CLAUDE.md` shows it) and
  read by scripts with `sx.style_profile()` / `sx.Palette.profile()`. `clients/python/tests/test_agent_docs.py`
  checks that every `sx.<name>` and `chem.<name>` the files and the guide mention exists, so they can't rot.
- **`!command`** (`agent/shell.rs`, `ansi.rs`, `splinx_agent::shell`): input starting with `!` runs `$SHELL -c`
  in a pseudo-terminal (portable-pty; `TERM=xterm-256color`, pagers off) in the working folder. Its output
  streams into a terminal block (16/256/24-bit colours, `\r` redraws, erase-line, cursor moves; capped),
  Stop kills it, and the command with its output goes with the next message as context (the block's chip
  toggles that). `agent.shell {command}`, `agent.shell.stop {id?}`.
- **History** (`agent/history.rs`): chats are saved next to the preferences in `Agent Chats/` (one JSON file
  per chat and an index; `SPLINX_AGENT_CHATS` puts them elsewhere, runs without preferences keep none) on a
  background thread after each turn. The header's History menu reopens, deletes or clears them; the first
  message in a reopened chat starts a new session with the earlier conversation attached.
- **Sign-in** (`agent.account {mode?}`, the header's Account / API key badge, the picker's *Sign in with*):
  by default the adapters use the agents' own logins: `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN` (Codex:
  `OPENAI_API_KEY`, `CODEX_API_KEY`) are removed from their environment (`env -u` on Unix), so an API key
  exported in a shell profile is never billed by accident. API key mode passes the inherited variable through.
  Splinx never stores or shows a key. Kept per agent with the preferences; switching restarts the session.
  Signing in (`agent/signin.rs`, `splinx_agent::auth`): when the panel shows, or the agent, its sign-in mode or
  command changes, the agent is started in the background and initialized (Splinx advertises
  `clientCapabilities.auth.terminal`): its `authMethods` are kept and the Claude Code and Codex adapters push
  who is signed in (`_auth/status_update`: a kind, a label and an email at most). The header's badge shows it
  (the email, API key, Not signed in, Checking…) with Sign in / Sign out / Use my account / Use API key; signed
  out, a banner over the input offers Sign in before anything is sent (`agent.authStatus {refresh?}`). Sign in
  (`agent.signIn {method?}`) uses the agent's own way: an `agent` method goes through ACP `authenticate` (Codex
  `chat-gpt`: the adapter opens the browser and waits); a `terminal` method (Claude Code `claude-ai-login`: the
  adapter's command with `--cli auth login --claudeai`) runs in a terminal block of the panel, whose first link
  opens in the browser unless the program says it opened it, and while it runs the input sends what is typed
  (a code from the sign-in page) to it, never to the chat, the history or the ↑ list; its output is cleared
  when it ends and never saved. Without a usable method the CLI login runs there (`claude auth login`, `codex
  login`, through npx when not installed). Once signed in (authenticate answered, or the terminal exited 0)
  the badge asks again and the message that hit the missing login is sent again on a new session.
  `agent.signIn {terminal: true}` opens Terminal with the login as a last resort; `{cancel: true}` stops a
  sign-in. `agent.signOut` runs the agent's ACP `logout`. When a turn fails for a missing login (ACP
  `auth_required`, "Invalid API key", "/login"…) the chat shows a sign-in card instead of an error: Sign in with
  Claude / ChatGPT, Use API key instead (disabled with the reason when the variable isn't in Splinx's
  environment; Use my account instead in API key mode), Retry (`agent.retry`) and the Terminal link. Typing
  `/login` in the chat, or `claude` / `codex login` while signed out, starts the sign-in instead of sending it.
- **Marks:** the agents' logos (`assets/brands/`, trademarks used under their owners' guidelines, see
  ASSETS.md) are drawn as one-colour glyphs in the text colour, the same optical size.
- **Commands:** `agent.panel`, `agent.float`, `agent.new`, `agent.setInput`, `agent.send`, `agent.stop`,
  `agent.status` (the whole chat as JSON), `agent.use`, `agent.model`, `agent.mode`, `agent.permission`, `agent.answer`,
  `agent.attach`, `agent.canvas`, `agent.ask`, `agent.askStatus`, `agent.signIn`, `agent.signOut`, `agent.authStatus`, `agent.retry`, `agent.nodePath`, `agent.workingDir`, `agent.shell`, `agent.shell.stop`, `agent.history*`, `agent.group`, `agent.expandAll`, `agent.demo` (a sample
  conversation for previews). `SPLINX_PREVIEW_DIR=dir cargo test -p splinx-ui-egui previews -- --ignored`
  renders the panel at three widths in both themes without a window.

## Writing a pack (Python package)

The drawing package (`clients/python/splinx`) is a core plus packs. A pack is a subpackage for one domain
(`splinx.anim`, `.plot`, `.geo`, `.three`, `.cs`, `.physics`, `.chem`; later e.g. protein structures). Make one
when a domain has three features or more.

- **Code:** `splinx/<pack>/` with an `__init__.py` whose docstring says what the pack is for and that re-exports its
  public names (`from .module import *`, each module with an `__all__`). Name modules so that no exported name
  equals a module's name (`anim.morphs`, not `anim.morph`, since `morph` is a function), or the name hides the
  module. Import the core relatively (`from .. import draw as _draw`); draw through the core's primitives or
  `session().queue(...)` so captures, the layout check and click-to-source keep working.
- **sx names:** add the pack's names to `draw.__all__` and to `_PACK_NAMES` at the end of `draw.py` (name → module):
  they become `sx.<name>` and the pack is imported only when one is first used. Add the pack to
  `splinx.PACKS`. Keep `import splinx.draw` free of pack imports (a test checks a fresh interpreter).
- **Heavy dependencies** (beyond numpy and Pillow) are allowed per pack: import them inside the functions that need
  them, and raise an `ImportError` that names the package to install (`pip install <name>`).
- **Help:** a sheet in `PACK_SHEETS` in `splinx/help.py` (under 70 lines) and a line in the core sheet's `PACKS`
  list; the help test requires every `draw.__all__` name to appear in some sheet.
- **Tests:** `clients/python/tests/test_<pack or feature>.py`, against a headless engine or captured drawings
  (`splinx.anim.morphs.capture`); `tests/test_packs.py` checks the pack's names are on `sx` and its modules are
  reachable.
- **Docs and examples:** a row in the Packs table of `clients/python/README.md` and a section with a short example;
  runnable examples in `clients/python/examples/<pack>/` (images they make for the README get an `ASSETS.md`
  row).
- Moving code between modules keeps old import paths working: leave a module at the old path that replaces itself
  with the moved one (`sys.modules[__name__] = …`, see `splinx/transitions.py`).

## Live equations

Equations (`crates/doc/src/equation.rs`, `crates/engine/src/tex.rs`, `crates/engine/src/cmd/equation.rs`,
`crates/ui-egui/src/equations.rs`) are paths carrying `Node::equation`: the LaTeX source, size, anchor, the preamble
they were typeset with, TeX's box and a frame that transforms move. The document's `tex` settings (font preset and
extra preamble lines) build the preamble new equations get.

- **Typesetting** is the Python package's pipeline: tectonic compiles a standalone page at 10 pt, scaled up ten
  times (`\scalebox{10}`, adding `graphicx` to a preamble without it), pdftocairo makes SVG, `tex::parse_svg` reads
  its glyphs (and turns stroked rules into rectangles) and they are scaled back: pdftocairo hints glyphs to its unit
  grid, which at 1 unit = 1 pt moved and resized them by up to half a point, so the same glyph differed between
  labels. `TectonicRunner` caches the SVG in
  `$SPLINX_TEX_CACHE` (default `tex` in the cache folder, `storage::cache_dir`; [`storage.md`](storage.md)) under `sha1("preamble|10.0|x10|source")[:16]`, the package's names,
  and finds the tools with `search_path::find_tool`: `$SPLINX_TECTONIC` / `$SPLINX_PDFTOCAIRO`, else on the extended
  PATH (Script panel › PATH), which also is the PATH they run with. A missing tool's error names it and every folder
  looked in. `Typesetter` memoizes results (LaTeX errors too) and is shared with worker threads.
- **Never on the UI thread:** the app sets `Session::tex_blocking` off, so an equation command whose source isn't
  typeset yet fails instead of waiting. `Session::tex_needs` says what a command will need; the app typesets that on
  two worker threads (`equations::TexJobs`) before it runs the command: control requests wait in order
  (`equations::park`), the editor typesets ~0.35 s after typing pauses and previews each result in one interaction,
  Equation Settings typesets every equation first and then applies them as one undo step. Headless sessions
  (`splinx-cli`, MCP, tests) typeset inside the command.
- **The Edit Equation window** (`equations::show_window`) is a second view of the same editor: one text, one
  interaction, so the inline field and the window stay in step. Its preview renders the typeset outlines of what the
  canvas shows into a texture with the canvas renderer (a one-path document), cached by source and pixel size.
  `UiState::equation_live` (Live preview) gates the debounce; Render / ⌘↩ set `Editor::render`.
- **Tests** use `splinx_testkit::fixtures::BoxTypesetter` (fixture sessions install it): one box per character, `\bad`
  fails like a LaTeX error, `stix2` in the preamble doubles the advance. `tex::tests::tectonic_typesets_when_installed`
  runs the real tools when they are there.
- Font presets other than Latin Modern and Computer Modern are fetched by tectonic on first use; offline they fail like
  any LaTeX error and the equations keep their look.

## Desktop graphics processor

The canvas is rasterized on the CPU (`splinx-render`, vello_cpu); the GPU (wgpu, through eframe) only composites the canvas texture and draws the UI. The desktop app (`apps/splinx/src/main.rs`) therefore asks wgpu for the **power-saving** adapter by default, which is the integrated GPU on hybrid-graphics laptops. Presenting frames rendered on a discrete GPU through the integrated one made the window flicker on some laptops (#306). A machine with one GPU gets that GPU either way.

- **Preferences › Performance › Graphics Processor** (`gpuPreference`: `powerSaving` or `highPerformance`) picks the other one. The adapter is chosen when the window opens, so a change applies after a restart.
- The `WGPU_POWER_PREF` environment variable (`low`, `high` or `none`) overrides the preference.
- Help › About and the control channel's `ui.inspect` (`graphicsAdapter`) show the adapter in use, and the app logs it at startup.

## Fonts

The bundled fonts (the Latin UI and document fonts in `assets/fonts/`) are listed in
[`ASSETS.md`](../ASSETS.md); never commit other font files. Chinese, Japanese and Korean text, in
documents and in the UI, uses the installed system fonts: they join the font database after the
bundled fonts, and `ui_fonts.rs` adds an installed font covering a script the UI fonts lack as a
fallback the first time it is drawn. The web build has no system fonts and no CJK font, so such
characters show as missing-glyph boxes there.

## Localisation

The interface is English only for now. The translation machinery stays in place so a language can
come back without code changes: strings in code stay English and are the default lookup keys, and
`crates/ui-egui/src/i18n` would map them to display text at render time from one catalog per language
(`i18n/<code>.tsv`; the format is documented in `i18n/mod.rs`). Command ids, menu paths used for logic,
`ui.menu.list`, the control channel, the CLI and MCP always use the English ids and labels, so agents
and scripts never see translated text.

- `tl!("…")` translates a literal into the language the UI is drawn in; `i18n::t(s)` is the same for a
  `&str`. `tr(lang, s)` takes the language; `tr_ctx` when one English word needs different translations;
  `tr_id(lang, command_id, label)` for menu items (keyed by command id, English label as the fallback);
  `tn` / `trn(lang, n, one, other)` for plurals; `fmt` fills `{name}` placeholders, which a translation may
  reorder. Keep using them in new UI code; while English is the only language, new strings need no
  catalog rows.
- The shared widgets (`widgets::check`, `dropdown`, `menu_item`, the buttons, `label_row`, tooltips of
  `icon_button`…), the menus, the dock, the toolbar, the dialog frame and `panels::empty_state` translate
  the text they are given.
- The language is the `interfaceLanguage` preference (`auto` or a language code), also set by the
  `app.language` UI command (`{lang: auto|<code>}`). `auto` follows the system locale (`SPLINX_LOCALE`,
  then `LC_ALL`/`LC_MESSAGES`/`LANG`/`LANGUAGE`, the macOS preferred languages, the Windows user
  locale) and falls back to English. Edit › Preferences › User Interface shows a Language row once
  more than one language is registered.
- To add a language: drop `<code>.tsv` next to `i18n/mod.rs` and register it with one row in
  `i18n::LANGUAGES` (code, native name, catalog, plural rule). The Preferences row, locale matching and
  the catalog tests (well-formed, no duplicates, placeholders and ellipses agree, command ids exist,
  every row of a partial catalog is a string the UI shows, the UI fonts have every glyph) pick it up.
  Set `complete_menus` once every menu string and `tl!` literal is translated; `i18n::tests` then
  enforce it (`SPLINX_I18N_DUMP=strings.txt cargo test -p splinx-ui-egui dump_source_strings` lists
  them). A Splinx › Language submenu can come back with it.
- Tests: a test-only pseudo-language (`qps`, `i18n/pseudo.tsv`, a handful of bracketed strings such as
  `Layers` → `[Layers]`) is registered under `cfg(test)` only, so the lookups, plurals, contexts and the
  translate-or-not decisions (generated names vs. user names) stay tested. Tests that need a translated
  string use `Lang::from_code("qps")` and a string that exists in `pseudo.tsv`.
- Translations are clean-room: written from the meaning of the English text in ordinary vocabulary, never
  from another product's localisation resources. Product and technology names stay in Latin letters.
- Not translated on purpose: status-bar messages and errors (agents and tests read them), names that are
  user data (layers, swatches, fonts, documents), the tab title's colour mode.

## Vendor names gate

`cargo xtask brands` (part of `cargo xtask ci`) fails when user-visible text names another vendor's products or company: string literals in Rust sources (command labels and params docs, menus, panels, MCP tool definitions), `Cargo.toml` descriptions and packaging files. Comments and test code are not checked. Say "the reference app" or name the feature itself. A line that must keep an old name, such as an alias that files or preferences from earlier versions still use, carries a `brand-ok` comment.

## Robustness: Splinx never crashes

A crash takes the user's unsaved work with it, and much of what the app reads is untrusted: SVG,
PDF, `.ai` and `.splinx` files, pasted data, MCP and control-channel messages, command
parameters. Shipped code therefore never panics. Anything that can fail returns `Result` (or
`Option`), the caller handles or propagates it, and the user sees an error message.

### Enforced by lints

`Cargo.toml` denies these clippy lints for the whole workspace, and `cargo xtask ci` runs clippy with
`-D warnings`:

| Banned in shipped code | Use instead |
|---|---|
| `x.unwrap()`, `x.expect("…")` | `x?`, `x.ok_or(err)?`, `let Some(v) = x else { return … }`, `if let`, `unwrap_or` / `unwrap_or_default` / `unwrap_or_else` |
| `v.last().unwrap()`, `v.pop().unwrap()` | `if let Some(l) = v.last_mut()`, `let Some((last, rest)) = v.split_last() else { … }` |
| `panic!`, `unreachable!()` in a match arm | return an error (`EngineError::Other`, `bad(C, "…")`) or a sensible default |
| `todo!`, `unimplemented!` | don't merge unfinished paths; return an error that says what isn't supported |

`clippy.toml` allows `unwrap`, `expect` and `panic` inside `#[test]` and `#[cfg(test)]` code.
Integration-test files under `tests/` and `examples/`, and the `testkit` crate, opt out with
`#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`. Tests use `panic!("…")`
instead of `unreachable!()`.

### Not caught by lints: avoid implicit panics too

- **Indexing and slicing:** `v[i]` and `&s[a..b]` panic when out of range. When the index comes from
  data (a file, a parameter, another document), use `v.get(i)` / `s.get(a..b)`. Slicing a `&str` also
  panics off a UTF-8 boundary.
- **Arithmetic:** integer division or `%` by zero, `usize` subtraction that can go below zero (write
  `i + 1 == n` instead of `i == n - 1`, or use `saturating_sub`), and `as` casts from non-finite floats.
- **Unbounded work:** cap counts, sizes and allocations read from input. Image dimensions, repeat
  counts, line breaks and recursion depth all need a limit.
- **Encoders and decoders:** propagate their errors. Writing an empty file is a silent failure, not a fix.

Don't silence the lint by discarding errors. `let _ = …` and `.ok()` are for failures that really
don't matter, with a comment saying why.

### The safety net

`splinx_engine::guard::catch_panic` wraps every entry point:

- `Session::execute` restores the active document, selection and interaction as they were before
  the top-level command and returns `EngineError::Internal`.
- Tool events (`Session::pointer`, `tool_key`, `tool_text`) reset the tool and cancel its drag.
- The MCP server answers the request with a JSON-RPC internal error and keeps serving.
- `SplinxApp::logic` and `ui` lose one frame and show the error in the status bar; each
  control-channel request is guarded on its own.

The net exists for bugs, not as a substitute for `Result`. On wasm a panic aborts the app, so the
web build has no net at all.

### Fuzzing

Untrusted input has property tests that must never panic:

- `crates/engine/tests/import_fuzz.rs`: garbage, hostile and mutated SVG and PDF, and swatch
  (`.sxswatches`, `.gpl`), graphic style (`.sxstyles`) and flattener preset (`.sxflattener`)
  libraries, loaded and used, then rendered and exported.
- `crates/engine/tests/command_sweep.rs`: every command with junk parameters.
- `crates/format/tests/prop_format.rs`: garbage and mutated `.splinx` files.
- `crates/mcp/tests/protocol_props.rs`: malformed MCP messages.

CI runs a few dozen cases each. Before touching an importer, run a deeper search, e.g.
`PROPTEST_CASES=20000 cargo test --release -p splinx-engine --test import_fuzz`. When it finds a
panic, fix the code and add the input as a regular test.
