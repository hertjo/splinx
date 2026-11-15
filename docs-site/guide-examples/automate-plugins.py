from pathlib import Path

import splinx
from splinx import draw as sx

# The example plug-in from a checkout of the repository: an object filter that greys colours.
wasm = Path(splinx.__file__).resolve().parents[3] / "crates/plugins/tests/fixtures/desaturate.wasm"
colours = ["#E03131", "#F08C00", "#2F9E44", "#1971C2", "#9C36B5"]

with sx.doc("automate-plugins", 330, 150):
    s = sx.session()
    info = s.ex("plugin.install", path=str(wasm))
    print(info["id"], info["kind"], info["params"])         # org.splinx.example.desaturate filter …

    top = [sx.circle(35 + 65 * i, 40, 24, fill=c, stroke=None).id for i, c in enumerate(colours)]
    low = [sx.circle(35 + 65 * i, 110, 24, fill=c, stroke=None).id for i, c in enumerate(colours)]
    # the lower row, desaturated by 80 %: one undo step, like Object › Plug-ins › Desaturate…
    s.ex("plugin.run", id=info["id"], ids=low, params={"amount": 80})
