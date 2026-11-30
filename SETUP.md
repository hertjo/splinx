# Setup

Two ways in: use the app, or work from this repo. Drawing by hand needs nothing but the app. Everything else
below is only for what you want to do with it.

## Use the app (macOS)

1. Open `splinx-<version>-macos-aarch64.dmg` (Apple silicon) and drag **Splinx** onto **Applications**.
2. Open it. The first time, macOS says it can't verify the app, because the build isn't notarized yet. Go to
   **System Settings › Privacy & Security**, scroll down, click **Open Anyway** and confirm. Only once.

The DMG also has a short `Start Here.html` with the same steps and a few things to try.

There are no prebuilt downloads on GitHub yet. On Windows and Linux, build from source (below).

### Tools

Install with [Homebrew](https://brew.sh). Splinx finds them on its own, also when opened from the Dock. Restart
it after installing something.

| Tool | Needed for | Install |
|---|---|---|
| uv | Python scripts: the Script panel, the Agent panel, examples. **Needed for anything scripted.** | `brew install uv` |
| tectonic, poppler | Optional: LaTeX equations and labels, slide decks | `brew install tectonic poppler` |
| ffmpeg | Optional: video export (MP4, MOV, WebM), narration and sound | `brew install ffmpeg` |
| node | Optional: the Agent panel (it starts the agent through `npx`) | `brew install node` |

All of them at once:

```sh
brew install uv tectonic poppler ffmpeg node
```

- **uv:** if the Script panel asks which Python to use, click **Use uv**. It brings numpy and Pillow itself.
  Any other Python with numpy and Pillow works too (**Choose Python…**).
- **Agent panel:** pick an agent at the top of the panel and sign in there. It uses your own account with that
  agent.
- **Narration without a recording** uses the Mac's built-in voice (`say`). Nothing to install.

## Work from the repo

### Required

| | macOS | Linux | Windows |
|---|---|---|---|
| Rust 1.95 or newer (stable) | [rustup](https://rustup.rs) | [rustup](https://rustup.rs) | [rustup](https://rustup.rs), the default MSVC toolchain |
| C/C++ toolchain | `xcode-select --install` | build-essential (below) | Visual Studio Build Tools, "Desktop development with C++" |
| CMake | `brew install cmake` | `cmake` (below) | `winget install Kitware.CMake` |
| libclang | comes with the Xcode tools | `libclang-dev` (below) | `winget install LLVM.LLVM` |

CMake and libclang are for `whisper.cpp`, the offline speech-to-text library Splinx uses for dictation.
It's compiled from source as part of the normal build.

Linux (Debian/Ubuntu), the same window, GPU and audio libraries CI installs, plus the build tools:

```sh
sudo apt-get install build-essential pkg-config cmake libclang-dev \
  libxkbcommon-dev libwayland-dev libx11-dev libxrandr-dev libxi-dev libgl1-mesa-dev libasound2-dev
```

Fedora, the same packages under their Fedora names (CI doesn't build on Fedora):

```sh
sudo dnf install gcc-c++ pkgconf-pkg-config cmake clang-devel \
  libxkbcommon-devel wayland-devel libX11-devel libXrandr-devel libXi-devel mesa-libGL-devel alsa-lib-devel
```

On Windows, open a new terminal after the installs so `cmake` is on the PATH. The LLVM installer puts
libclang in `C:\Program Files\LLVM\bin`, where the build finds it; elsewhere, set `LIBCLANG_PATH` to its folder.

### Build and run

```sh
cargo run --release -p splinx                   # the app
cargo build --release -p splinx-cli             # the headless engine (the Python package renders with it)
```

A build from the repo finds the Python package in `clients/python` and the engine in `target/release` by
itself. If you build into another folder (`CARGO_TARGET_DIR`), point `SPLINX_CLI` at the `splinx-cli` binary.

Check the engine with a one-line export:

```sh
target/release/splinx-cli run --in examples/dusk-poster.splinx --export dusk.pdf
```

### Python

```sh
cd clients/python
uv run --no-project --with numpy --with pillow python examples/readme_figures.py
```

Or a virtual environment. The package isn't on PyPI, so install it from the repo:

```sh
python3 -m venv .venv && source .venv/bin/activate     # Windows: .venv\Scripts\activate
pip install -e "clients/python"                        # extras: [voice], [deck], [test]
python clients/python/examples/readme_rose.py          # writes figs/rose.pdf
```

The tools from the table above (tectonic, poppler, ffmpeg) apply here too, for the same things.

Optional, only for special cases:

| Package | Needed for |
|---|---|
| `pikepdf` (`pip install -e "clients/python[deck]"`) | web decks and animated PDFs from `deck build` |
| Kokoro (`pip install -e "clients/python[voice]"`) | the neural narration voice, offline; its model downloads on first use. Python 3.10 to 3.13: the voice package doesn't support 3.14 yet |
| RDKit | chemistry: turning a SMILES string into a 3D molecule offline |

### Tests

```sh
cargo xtask ci                                  # fmt, clippy, Rust tests, layering, wasm (rustup target add wasm32-unknown-unknown)
cd clients/python && uv run --no-project --with numpy --with pillow --with pytest --with pytest-xdist pytest -q -n auto tests
```

Some Python tests skip themselves without ffmpeg, poppler or a speech voice.

### Make the macOS app

```sh
packaging/macos/package.sh --arch aarch64       # dist/release/splinx-<version>-macos-aarch64.dmg
packaging/macos/package.sh --arch universal     # Apple silicon and Intel: rustup target add x86_64-apple-darwin
```

Without signing certificates it signs ad hoc, which is what the DMG above is. Signed and notarized releases for
every platform: [`docs/releasing.md`](docs/releasing.md).

### Good to know

- **Disk:** `target/` grows big, `target/debug` most of all (test builds). `cargo clean` frees it.
- **More:** build options, the agent panel and the internals are in [`docs/development.md`](docs/development.md).
  Where Splinx keeps its caches: [`docs/storage.md`](docs/storage.md).
