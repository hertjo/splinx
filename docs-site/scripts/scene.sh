#!/bin/sh
# Film one scene (docs-site/scenes/<name>.json) and finish it into public/media/<name>.mp4 (+ -dark, posters).
#   scripts/scene.sh <name>          from docs-site/; FILM_BIN: the ui-egui test binary (cargo test --no-run)
set -e
name="$1"
out="${TMPDIR:-/tmp}/sx-film-$name"
SPLINX_SUPPORT_DIR="$(mktemp -d)" SX_SCENES="$PWD/scenes" SX_SCENE="$name" SX_FILM_OUT="$out" \
  "${FILM_BIN:?set FILM_BIN to the ui-egui test binary}" --ignored --exact tests_film::film_scenes --nocapture 2>&1 | grep -E "panicked|nothing labelled|test result" || true
test -f "$out/$name/light/timeline.json" || { echo "scene $name did not film"; exit 1; }
"${PYTHON:-python3}" scripts/film.py "$out" "$name"
