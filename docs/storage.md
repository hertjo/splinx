# Storage

What Splinx writes to disk besides the files you save and export, where, and how much of it stays.

## Folders

| Folder | macOS | Windows | Linux |
|---|---|---|---|
| Cache (can be deleted any time) | `~/Library/Caches/Splinx` | `%LOCALAPPDATA%\Splinx\cache` | `$XDG_CACHE_HOME/splinx`, else `~/.cache/splinx` |
| Support (preferences, recovery, agent) | `~/Library/Application Support/Splinx` | `%APPDATA%\Splinx` | `$XDG_CONFIG_HOME/splinx`, else `~/.config/splinx` |
| Temporary | `$TMPDIR` | `%TEMP%` | `$TMPDIR`, else `/tmp` |

`$SPLINX_CACHE_DIR` replaces the cache folder, `$SPLINX_TEX_CACHE` / `$SPLINX_CHEM_CACHE` one cache each, and
`$SPLINX_SUPPORT_DIR` the support folder. The app (`crates/engine/src/storage.rs`) and the Python package
(`clients/python/splinx/storage.py`) resolve the same folders, so a label a script typeset is ready in the app.

Older versions kept the caches in `~/.cache/splinx`. The first time the app or a script asks for a cache, its old
folder is moved to the new place (one rename; when both exist, only what the new one lacks is moved). When the move
fails (another volume, no permission), the old folder stays in use, so nothing cached is lost.

## What is stored

### Cache folder

| What | Where | Written by | Cap |
|---|---|---|---|
| LaTeX labels (SVG pages) | `tex/<sha1>.svg` | app (live equations), `sx.tex` | 256 MB (`$SPLINX_TEX_CACHE_MB`) |
| Molecules (PubChem) | `chem/*.sdf` | `chem.molecule` | 512 MB with the proteins (`$SPLINX_CHEM_CACHE_MB`) |
| Proteins (RCSB) | `chem/pdb/<ID>.cif` | `chem.protein` | counted in the `chem` cap |

Over its cap, a cache loses its least recently used entries (down to 90% of the cap); they are typeset or fetched
again when needed. Nothing on the hit path looks at the folder: a hit marks its entry used (its modified time, at
most once a day), and the size is checked on a background thread at the first write of a process, every 64th write,
and once per app launch. Files modified within the last hour (a writer may still use them) and files in use
(Windows) are left for next time.

### Support folder

| What | Where | Growth |
|---|---|---|
| Preferences, window layout, recent files | `ui.json` | bounded (30 recent files, 64 scripts' parameters) |
| House style | `style.json` | one file |
| Data Recovery copies | `Data Recovery/` (or the `recoveryFolder` preference) | removed on save/close; after a crash kept up to `recoveryKeepDays` (7) and `recoveryMaxSize` (2 GB) |
| Agent chats | `Agent Chats/` | at most 200 chats |
| Agent workspace | `Agent Workspace/` | the agent's default working folder: what agents write there stays |

### Temporary folder

| What | Where | Growth |
|---|---|---|
| Script panel copies of unsaved scripts | `splinx-scripts-<pid>/<n>/` | the last 8 runs per app; the folder stays after the app quits |
| Print jobs | `splinx-print/` | removed after printing, else after an hour |
| Save for Web browser preview | `Splinx Save for Web/` | overwritten per document |
| MCP window capture, profile copy | `splinx-window-<pid>.png`, `splinx-profile-<pid>.py` | removed after use |
| Agent sign-in helper (macOS) | `splinx-sign-in-<agent>-<pid>.command` | one per agent per launch |
| Python export frames (mp4, gif, webp, mov, webm, sheets, profiles) | `tmp*/` | removed when the export ends; left when the process is killed (Stop, Cancel) |

### Python package outputs

`sx.doc`, `sx.Anim(...).mp4()` and the other exports write to `figs/` in the working folder by default (`sx.OUT`);
the Script panel's working folder is the script's folder, else the home folder. `python -m splinx render` writes
`<script>-sheet.png` in the working folder; `profile` writes nothing.

### Not ours

LaTeX (tectonic) keeps its package bundle in its own cache (`~/Library/Caches/Tectonic`, `~/.cache/Tectonic`), uv
its packages, npx the agent adapter. A Python environment made for scripts as the docs suggest
(`~/.cache/splinx-venv`, about 400 MB) is yours to keep or delete; Splinx only finds it.
