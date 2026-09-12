#!/usr/bin/env bash
# Regenerate every app icon from assets/app-icon/splinx.svg (the canonical artwork).
#
# Needs: resvg (brew install resvg / cargo install resvg). On macOS, iconutil also writes the
# .icns. The outputs are committed, so building and packaging never need these tools.
#
#   packaging/icons.sh
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIR="$ROOT/assets/app-icon"
SVG="$DIR/splinx.svg"
SMALL="$DIR/splinx-small.svg"  # the simplified artwork, used at 48 px and below
ID="app.splinx.Splinx"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

command -v resvg >/dev/null || { echo "error: resvg not found (brew install resvg)" >&2; exit 1; }

# The SVG is a full-bleed 512 tile, used as-is on Windows and Linux. macOS icons follow Apple's grid:
# the tile is 824/1024 of the canvas with a transparent margin, so widen the viewBox around it.
MAC="$TMP/mac.svg"
MAC_SMALL="$TMP/mac-small.svg"
sed 's/viewBox="0 0 512 512"/viewBox="-62.136 -62.136 636.272 636.272"/' "$SVG" >"$MAC"
sed 's/viewBox="0 0 512 512"/viewBox="-62.136 -62.136 636.272 636.272"/' "$SMALL" >"$MAC_SMALL"
grep -q 'viewBox="-62.136' "$MAC" || { echo "error: $SVG has no 512 viewBox" >&2; exit 1; }

render() { resvg -w "$2" -h "$2" "$1" "$3" </dev/null; }
# The artwork for a size: the detailed one above 48 px, the simplified one at 48 px and below.
art() { if [ "$1" -le 48 ]; then echo "$SMALL"; else echo "$SVG"; fi; }
mac_art() { if [ "$1" -le 48 ]; then echo "$MAC_SMALL"; else echo "$MAC"; fi; }

render "$SVG" 1024 "$DIR/splinx-1024.png"
# Runtime window/Dock icon on macOS (embedded by apps/splinx/src/main.rs).
render "$MAC" 512 "$DIR/splinx-macos-512.png"

# Linux hicolor theme (the 256 one is also the runtime icon on Windows and Linux).
for s in 16 24 32 48 64 128 256 512; do
  mkdir -p "$DIR/hicolor/${s}x${s}/apps"
  render "$(art "$s")" "$s" "$DIR/hicolor/${s}x${s}/apps/$ID.png"
done
mkdir -p "$DIR/hicolor/scalable/apps"
cp "$DIR/splinx-small.svg" "$DIR/hicolor/scalable/apps/$ID.svg"

# Windows .ico.
ICO_PNGS=()
for s in 16 20 24 32 40 48 64 128 256; do
  render "$(art "$s")" "$s" "$TMP/ico-$s.png"
  ICO_PNGS+=("$TMP/ico-$s.png")
done
(cd "$ROOT" && cargo run -q -p xtask -- ico "$DIR/splinx.ico" "${ICO_PNGS[@]}")

# macOS .icns.
if command -v iconutil >/dev/null; then
  SET="$TMP/splinx.iconset"
  mkdir -p "$SET"
  for s in 16 32 128 256 512; do
    render "$(mac_art "$s")" "$s" "$SET/icon_${s}x${s}.png"
    render "$(mac_art $((s * 2)))" $((s * 2)) "$SET/icon_${s}x${s}@2x.png"
  done
  iconutil -c icns -o "$DIR/splinx.icns" "$SET"
else
  echo "warning: iconutil not found (macOS only); splinx.icns not regenerated" >&2
fi
render "$SMALL" 128 "$DIR/splinx-mark-128.png"  # the in-app brand mark (crates/ui-egui/src/brand.rs)
echo "icons written to $DIR"
