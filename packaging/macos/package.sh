#!/usr/bin/env bash
# Build, sign and (optionally) notarize the macOS release artifacts:
#
#   $DIST/splinx-<version>-macos-<arch>.dmg          Splinx.app on a drag-to-Applications DMG
#   $DIST/splinx-cli-<version>-macos-<arch>.zip      the headless CLI
#
# Usage: packaging/macos/package.sh [--arch universal|aarch64|x86_64] [--skip-build]
#
# Signing (env):
#   MACOS_SIGN_IDENTITY   codesign identity (name or SHA-1). Default "-" = ad-hoc (local testing;
#                         Gatekeeper will reject the result on other Macs). In CI, import-cert.sh sets it.
#   MACOS_KEYCHAIN        keychain holding the identity (optional)
# Notarization (env; all three needed, and a real identity):
#   APPLE_ID, APPLE_PASSWORD (app-specific password), APPLE_TEAM_ID
set -euo pipefail
# shellcheck source=../env.sh
. "$(dirname "${BASH_SOURCE[0]}")/../env.sh"
HERE="$ROOT/packaging/macos"

ARCH=universal
SKIP_BUILD=0
while [ $# -gt 0 ]; do
  case "$1" in
    --arch) ARCH="$2"; shift 2 ;;
    --skip-build) SKIP_BUILD=1; shift ;;
    -h | --help) sed -n '2,16p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
case "$ARCH" in
  universal) TARGETS=(aarch64-apple-darwin x86_64-apple-darwin) ;;
  aarch64) TARGETS=(aarch64-apple-darwin) ;;
  x86_64) TARGETS=(x86_64-apple-darwin) ;;
  *) echo "unknown --arch $ARCH" >&2; exit 2 ;;
esac

# Keep in sync with LSMinimumSystemVersion in Info.plist.in.
export MACOSX_DEPLOYMENT_TARGET=11.0
IDENTITY="${MACOS_SIGN_IDENTITY:--}"
SHORT_VERSION="${VERSION%%-*}"
WORK="$CARGO_TARGET_DIR/macos-package"
APP="$WORK/Splinx.app"
DMG="$DIST/splinx-$VERSION-macos-$ARCH.dmg"
CLI_ZIP="$DIST/splinx-cli-$VERSION-macos-$ARCH.zip"

NOTARIZE=0
if [ "$IDENTITY" = "-" ]; then
  warn "macOS: ad-hoc signing (no MACOS_SIGN_IDENTITY); artifacts are not notarized"
elif [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_PASSWORD:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ]; then
  NOTARIZE=1
else
  warn "macOS: APPLE_ID / APPLE_PASSWORD / APPLE_TEAM_ID incomplete; signed but not notarized"
fi

echo "==> Splinx $VERSION for macOS ($ARCH), identity: $IDENTITY, notarize: $NOTARIZE"

# ---- build -------------------------------------------------------------------------------------
if [ "$SKIP_BUILD" = 0 ]; then
  args=()
  for t in "${TARGETS[@]}"; do args+=(--target "$t"); done
  (cd "$ROOT" && cargo build --release --locked -p splinx -p splinx-cli "${args[@]}")
fi

rm -rf "$WORK"
mkdir -p "$WORK/bin"
for bin in splinx splinx-cli; do
  inputs=()
  for t in "${TARGETS[@]}"; do inputs+=("$CARGO_TARGET_DIR/$t/release/$bin"); done
  lipo -create -output "$WORK/bin/$bin" "${inputs[@]}"
  lipo -info "$WORK/bin/$bin"
done

# ---- signing helpers ---------------------------------------------------------------------------
sign() {
  # Hardened runtime + secure timestamp for a real identity; ad-hoc can't be timestamped.
  local ts=(--timestamp)
  [ "$IDENTITY" = "-" ] && ts=(--timestamp=none)
  local kc=()
  [ -n "${MACOS_KEYCHAIN:-}" ] && kc=(--keychain "$MACOS_KEYCHAIN")
  codesign --force --sign "$IDENTITY" ${kc[@]+"${kc[@]}"} "${ts[@]}" "$@"
}

notarize() {
  local file="$1" out id status
  echo "==> notarizing $(basename "$file") (this can take a few minutes)"
  out="$(xcrun notarytool submit "$file" --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" \
    --team-id "$APPLE_TEAM_ID" --wait --timeout 1h --output-format json)" || true
  echo "$out"
  id="$(printf '%s' "$out" | plutil -extract id raw -o - - 2>/dev/null || true)"
  status="$(printf '%s' "$out" | plutil -extract status raw -o - - 2>/dev/null || true)"
  if [ "$status" != "Accepted" ]; then
    if [ -n "$id" ]; then
      xcrun notarytool log "$id" --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" --team-id "$APPLE_TEAM_ID" || true
    fi
    echo "error: notarization of $(basename "$file") failed (status: ${status:-unknown})" >&2
    exit 1
  fi
}

# ---- Splinx.app ----------------------------------------------------------------------------
echo "==> assembling $APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
# Executable and icon carry the display name (CFBundleExecutable / CFBundleIconFile).
cp "$WORK/bin/splinx" "$APP/Contents/MacOS/Splinx"
# The headless engine beside it: the agent panel's MCP server and video exports run it.
cp "$WORK/bin/splinx-cli" "$APP/Contents/MacOS/splinx-cli"
cp "$ROOT/assets/app-icon/splinx.icns" "$APP/Contents/Resources/Splinx.icns"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@SHORT_VERSION@/$SHORT_VERSION/g" \
  -e "s/@BUILD_SHA@/${SPLINX_BUILD_SHA:-unknown}/g" \
  "$HERE/Info.plist.in" >"$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist"
printf 'APPL????' >"$APP/Contents/PkgInfo"
# The Python package the Script panel imports (found beside the executable, in Resources).
copy_python_package "$APP/Contents/Resources/python"

# Sign inside-out: nested code first, then the bundle itself (no --deep on the final signature).
# No extended attributes (Finder info, provenance): codesign rejects a bundle carrying them.
xattr -cr "$APP"
# The nested code: the bundled splinx-cli, then the main executable.
sign --options runtime --entitlements "$HERE/entitlements.plist" "$APP/Contents/MacOS/splinx-cli"
sign --options runtime --entitlements "$HERE/entitlements.plist" "$APP/Contents/MacOS/Splinx"
sign --options runtime --entitlements "$HERE/entitlements.plist" "$APP"
codesign --verify --strict --deep --verbose=2 "$APP"

if [ "$NOTARIZE" = 1 ]; then
  ditto -c -k --keepParent "$APP" "$WORK/Splinx-notarize.zip"
  notarize "$WORK/Splinx-notarize.zip"
  xcrun stapler staple "$APP"
  xcrun stapler validate "$APP"
  spctl --assess --type execute -vvv "$APP"
fi

# ---- DMG ---------------------------------------------------------------------------------------
echo "==> building $DMG"
STAGE="$WORK/dmg"
mkdir -p "$STAGE"
ditto "$APP" "$STAGE/Splinx.app"
ln -sfn /Applications "$STAGE/Applications"
# A first-run guide beside the app: installing, the tools scripts use, then the README with its pictures (resized
# copies, cached between builds). Without uv, or if that fails: the short guide alone.
if ! { command -v uv >/dev/null &&
  uv run --quiet --no-project --with pillow --with markdown python3 "$ROOT/packaging/start_here.py" \
    "$STAGE/Start Here.html" --cache "$WORK/start-here-cache"; }; then
  warn "macOS: the README page wasn't made; the DMG carries the short guide"
  cp "$HERE/Start Here.html" "$STAGE/Start Here.html"
fi
rm -f "$DMG" "$WORK/raw.dmg"
# The window people see when they open it: a background with the mark and an arrow to Applications, the icons in
# place and the Splinx icon on the volume (dmgbuild writes the layout itself, no Finder scripting). Without
# dmgbuild (or Pillow): a plain DMG with the same files.
DMGBUILD=()
if command -v uv >/dev/null; then
  DMGBUILD=(uv run --quiet --no-project --with dmgbuild --with pillow)
elif python3 -c "import dmgbuild, PIL" 2>/dev/null; then
  DMGBUILD=(env)
fi
built=0
if [ "${#DMGBUILD[@]}" -gt 0 ]; then
  BG="$WORK/dmg-background"
  if "${DMGBUILD[@]}" python3 "$HERE/dmg_background.py" "$BG" &&
    tiffutil -cathidpicheck "$BG.png" "$BG@2x.png" -out "$BG.tiff" &&
    "${DMGBUILD[@]}" python3 -m dmgbuild -s "$HERE/dmg_settings.py" -D app="$STAGE/Splinx.app" \
      -D guide="$STAGE/Start Here.html" -D background="$BG.tiff" -D icon="$ROOT/assets/app-icon/splinx.icns" \
      "Splinx" "$DMG"; then
    built=1
  else
    warn "macOS: dmgbuild failed; building a plain DMG"
    rm -f "$DMG"
  fi
fi
# `create -srcfolder` keeps the files as they are. makehybrid builds the image without attaching a device
# (`create` is flaky on CI runners, "Resource busy", and hangs in sandboxed sessions) but adds Finder info to
# some files, which breaks the signature of the bundled splinx-cli: a fallback only.
if [ "$built" = 0 ] && ! hdiutil create -volname "Splinx" -srcfolder "$STAGE" -ov -format UDZO -imagekey zlib-level=9 "$DMG"; then
  warn "macOS: hdiutil create failed; building the DMG with makehybrid"
  rm -f "$DMG"
  hdiutil makehybrid -hfs -hfs-volume-name "Splinx" -hfs-openfolder "$STAGE" -o "$WORK/raw.dmg" "$STAGE"
  hdiutil convert "$WORK/raw.dmg" -format UDZO -imagekey zlib-level=9 -o "$DMG"
  rm -f "$WORK/raw.dmg"
  xattr -cr "$STAGE"
fi
sign "$DMG"
codesign --verify --strict --verbose=2 "$DMG"
if [ "$NOTARIZE" = 1 ]; then
  notarize "$DMG"
  xcrun stapler staple "$DMG"
  xcrun stapler validate "$DMG"
  spctl --assess --type open --context context:primary-signature -vvv "$DMG"
fi

# ---- CLI ---------------------------------------------------------------------------------------
echo "==> building $CLI_ZIP"
CLI_DIR="$WORK/splinx-cli-$VERSION-macos-$ARCH"
mkdir -p "$CLI_DIR"
cp "$WORK/bin/splinx-cli" "$CLI_DIR/"
copy_docs "$CLI_DIR"
sign --options runtime "$CLI_DIR/splinx-cli"
codesign --verify --strict --verbose=2 "$CLI_DIR/splinx-cli"
rm -f "$CLI_ZIP"
ditto -c -k --keepParent "$CLI_DIR" "$CLI_ZIP"
# A bare Mach-O can't carry a stapled ticket; Gatekeeper looks the notarization up online.
if [ "$NOTARIZE" = 1 ]; then notarize "$CLI_ZIP"; fi

"$WORK/bin/splinx-cli" --version
echo "==> done"
ls -lh "$DMG" "$CLI_ZIP"
