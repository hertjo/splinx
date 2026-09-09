# Splinx app icon

**Idea:** the Sphinx of Giza, the app's namesake, lying on its paws and looking right. Its head, headdress and
forelegs are a rendered surface in shaded blues; its haunch is a mesh grid, the editor's construction view, which
frays at the top and dissolves into flying tiles that drift up and back, shrinking and fading as they go.

**Palette:**

| Colour | Hex | Used for |
|---|---|---|
| Ink | `#11163A` | the tile |
| Blue ramp | `#16205C` `#2B3FC4` `#3B5BDB` `#4A84F0` `#6E84F0` `#5EC3F9` | the Sphinx's shading (linear gradients), the mesh cells and the tiles, dark to light |
| Lavender | `#A9B4F5` | the outlined flying tiles |

`splinx-small.svg` crops on the head and headdress and leaves out the flying tiles: it is used at 48 px and below
(`packaging/icons.sh`), where the full figure turns to noise.

**Tile:** `viewBox="0 0 512 512"`, a rounded square with `rx=112`. The macOS files add Apple's
transparent margin (tile = 824/1024 of the canvas); Windows and Linux use the tile edge to edge.

**Provenance:** the design is the project owner's (Johannes Herter), provided as an image and vectorized in this
repository by `splinx_logo.py`: the image was recoloured to flat tones and traced with vtracer, each traced region
got a linear gradient fitted to the image's pixels, and the flying tiles are drawn procedurally (seeded). The
script needs numpy, Pillow and vtracer (`pip install numpy pillow vtracer`) and the reference image, which is not
committed; its docstring has the details. The SVG masters are the committed source of truth; the PNG, ICNS and ICO
files are renders of them. Licence: see `LICENSE.txt` (MIT OR Apache-2.0).

**Regenerate:** `python3 splinx_logo.py traced.svg totrace.png .` rewrites both masters (only with the reference
image); `packaging/icons.sh` (needs resvg, and iconutil on macOS) renders every PNG size, `splinx.icns`,
`splinx.ico` and the Linux hicolor sizes from them.

## Files

The file names are kept from the upstream project so its packaging scripts keep working.

| File | What |
|---|---|
| `splinx.svg`, `splinx-small.svg` | master vector |
| `splinx-1024.png` | full tile, 1024 px |
| `splinx-macos-512.png` | macOS grid (with margin), 512 px |
| `splinx.icns` | macOS icon (16–1024 px) |
| `splinx.ico` | Windows icon (16–256 px) |
| `hicolor/*/apps/app.splinx.Splinx.{png,svg}` | Linux icon theme sizes |
| `splinx_logo.py` | the vectorizer that wrote the masters |
