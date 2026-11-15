from splinx import draw as sx

# How the Agent panel, the agent program and the canvas are connected (as the panel starts a session): the panel
# talks to the agent over ACP on the agent's standard input and output; the session is given `splinx-cli mcp
# --connect 127.0.0.1:<port>`, which the agent talks to over MCP, and which forwards every tool call to the app's
# control channel as JSON lines on a loopback port.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def box(x, y, w, h, title, sub, fill="#EEF1FB", stroke=BLUE):
    sx.rect(x, y, w, h, radius=6, fill=fill, stroke=stroke, width=1.2)
    sx.text(title, x + w / 2, y + h / 2 - 10, 16, INK, anchor="center", valign="middle")
    sx.text(sub, x + w / 2, y + h / 2 + 11, 16, DIM, anchor="center", valign="middle")

with sx.doc("bg-agent-wiring", 680, 300):
    box(60, 14, 216, 62, "agent program", "its own model and tools", fill="#FDF0E7", stroke=ORANGE)
    box(424, 14, 216, 62, "splinx-cli mcp", "Splinx's MCP server")
    sx.rect(20, 178, 640, 116, radius=8, fill=None, stroke=INK, width=1.0)
    box(60, 194, 216, 62, "Agent panel", "chat, cards, approvals")
    box(424, 194, 216, 62, "control channel", "commands and queries")
    sx.text("Splinx desktop app", 36, 278, 16, DIM, valign="middle")
    sx.arrow((168, 194), (168, 76), col=INK, w=1.1, both=True)
    sx.text("ACP", 180, 118, 16, INK, valign="middle")
    sx.text("stdin / stdout", 180, 140, 16, DIM, valign="middle")
    sx.text("message, answer,", 156, 108, 16, DIM, anchor="right", valign="middle")
    sx.text("plan, permission", 156, 130, 16, DIM, anchor="right", valign="middle")
    sx.arrow((276, 45), (424, 45), col=INK, w=1.1, both=True)
    sx.text("MCP", 350, 30, 16, INK, anchor="center", valign="middle")
    sx.text("stdin / stdout", 350, 62, 16, DIM, anchor="center", valign="middle")
    sx.arrow((532, 76), (532, 194), col=INK, w=1.1, both=True)
    sx.text("JSON lines", 544, 118, 16, INK, valign="middle")
    sx.text("127.0.0.1:port", 544, 140, 16, DIM, valign="middle")
