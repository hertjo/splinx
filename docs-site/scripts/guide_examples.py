"""The guide's examples: every script in `guide-examples/` run headlessly, its figure written to
`public/media/guide/<name>.webp` (or `.mp4`), with the layout check, as the Python reference does.

    python scripts/guide_examples.py [--try name,…] [--check]

A page shows one with `<PyExample file="<name>" title="…" />`: the script as written and what it drew.
"""
from __future__ import annotations

import argparse
import concurrent.futures as cf
import json
import os
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import media_audio  # noqa: E402  (which clips have sound)
import python_reference as pr  # noqa: E402  (run_cell, to_webp)

SITE = Path(__file__).resolve().parent.parent
SRC = SITE / "guide-examples"
MEDIA = SITE / "public" / "media" / "guide"
DATA = SITE / "data" / "guide-examples.json"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--try", dest="try_", help="these names only (comma separated); pictures to $SX_TRY_PICTURES")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--jobs", type=int, default=4)
    a = ap.parse_args()
    os.environ.setdefault("SPLINX_CLI", str(SITE.parent / "target" / "release" / "splinx-cli"))
    files = sorted(SRC.glob("*.py"))
    if a.try_:
        want = set(a.try_.split(","))
        files = [f for f in files if f.stem in want]
    results = json.loads(DATA.read_text()) if DATA.exists() and not a.try_ else {}
    bad = []
    with cf.ThreadPoolExecutor(a.jobs) as ex:
        assets = tuple(p for p in (SRC / "assets").glob("*") if p.name != "README.md")
        futs = {ex.submit(pr.run_cell, f.read_text(), 1800, assets): f for f in files}  # a narrated video takes minutes
        for fut in cf.as_completed(futs):
            f = futs[fut]
            r = fut.result()
            if not r["ok"]:
                bad.append(f"FAIL {f.stem}: {r['error']}")
                continue
            if r["issues"]:
                bad.append(f"CLASH {f.stem}: " + "; ".join(r["issues"]))
            dest = (Path(os.environ["SX_TRY_PICTURES"]) if a.try_ and os.environ.get("SX_TRY_PICTURES") else MEDIA) / f.stem
            dest.parent.mkdir(parents=True, exist_ok=True)
            media = None
            if r["video"]:
                shutil.copy(r["video"], dest.with_suffix(".mp4"))
                media = "clip"
            elif r["pdf"] or r["image"]:
                pr.to_webp(r["pdf"] or r["image"], dest.with_suffix(".webp"))
                media = "shot"
            shutil.rmtree(r["dir"], ignore_errors=True)
            results[f.stem] = {"media": media}
            print(f"  ok   {f.stem}  media={media}")
    if not a.try_:
        DATA.parent.mkdir(exist_ok=True)
        DATA.write_text(json.dumps(results, indent=1, sort_keys=True) + "\n")
        media_audio.main()
    for b in bad:
        print(" ", b)
    print(f"{len(files) - len([b for b in bad if b.startswith('FAIL')])}/{len(files)} guide examples run; {len(bad)} problems")
    if bad and (a.check or a.try_):
        sys.exit(1)


if __name__ == "__main__":
    main()
