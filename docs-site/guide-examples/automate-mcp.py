import json
import os
import subprocess

# What an MCP client does: start `splinx-cli mcp` and talk JSON-RPC 2.0 over stdio.
cli = os.environ.get("SPLINX_CLI", "splinx-cli")
server = subprocess.Popen([cli, "mcp", "--headless"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
next_id = 0


def rpc(method, params=None, notify=False):
    global next_id
    msg = {"jsonrpc": "2.0", "method": method, "params": params or {}}
    if not notify:
        next_id += 1
        msg["id"] = next_id
    server.stdin.write(json.dumps(msg) + "\n")
    server.stdin.flush()
    if notify:
        return None
    while True:                                   # skip notifications until our reply comes
        reply = json.loads(server.stdout.readline())
        if reply.get("id") == next_id:
            return reply["result"]


def tool(name, **arguments):
    result = rpc("tools/call", {"name": name, "arguments": arguments})
    if result.get("isError"):
        raise RuntimeError(result["content"][0]["text"])
    return result


rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                   "clientInfo": {"name": "docs-example", "version": "1"}})
rpc("notifications/initialized", notify=True)
print(len(rpc("tools/list")["tools"]), "tools")

tool("run_command", command="file.new", params={"name": "cell", "width": 320, "height": 200})
tool("draw_shape", shape="ellipse", x=40, y=30, width=240, height=140, fill="#E7F0FF", stroke="#3B5BDB", strokeWidth=2)
tool("draw_shape", shape="ellipse", x=135, y=75, width=60, height=50, fill="#3B5BDB", stroke="none")
tool("draw_path", d="M 60 100 C 90 60 110 140 130 100", stroke="#E8590C", strokeWidth=2.5, fill="none")
tool("add_text", text="nucleus", x=203, y=104, size=12, color="#16143C")
tool("export", path=os.path.abspath("automate-mcp.pdf"))
server.stdin.close()
server.wait()
