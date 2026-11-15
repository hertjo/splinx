import base64
import json
import math
import os
import subprocess

# The same JSON-lines protocol a running app speaks on `splinx --control PORT`,
# here on a headless engine of its own (stdin/stdout).
cli = os.environ.get("SPLINX_CLI", "splinx-cli")
engine = subprocess.Popen([cli, "serve", "--stdio"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
next_id = 0


def request(method, **params):
    global next_id
    next_id += 1
    engine.stdin.write(json.dumps({"id": next_id, "method": method, "params": params}) + "\n")
    engine.stdin.flush()
    reply = json.loads(engine.stdout.readline())
    if not reply["ok"]:
        raise RuntimeError(reply["error"])
    return reply["result"]


def ex(command, **params):
    return {"method": "engine.execute", "params": {"command": command, "params": params}}


request("engine.execute", command="file.new", params={"name": "sunflower", "width": 300, "height": 300})

# 600 seeds of a sunflower head (Vogel's model), sent as ONE batch: one request, one undo step
golden = math.pi * (3 - math.sqrt(5))
calls = []
for k in range(1, 601):
    r, a = 6.0 * math.sqrt(k), k * golden
    x, y = 150 + r * math.cos(a), 150 + r * math.sin(a)
    calls.append(ex("shape.ellipse", x=x - 2.6, y=y - 2.6, width=5.2, height=5.2,
                    appearance={"fill": "#E8590C" if k % 21 == 0 else "#3B5BDB", "stroke": None}))
done = request("batch", calls=calls, label="Sunflower")
print(done["completed"], "calls,", sum(1 for r in done["results"] if r["ok"]), "succeeded")

pdf = request("app.export", format="pdf")          # no path: the bytes come back in the reply
with open("automate-control-protocol.pdf", "wb") as f:
    f.write(base64.b64decode(pdf["dataBase64"]))
engine.stdin.close()
engine.wait()
