from splinx import draw as sx

# How the Agent panel, the agent program and the canvas are connected (as the panel starts a session): the panel
# talks to the agent over ACP on the agent's standard input and output; the session is given `splinx-cli mcp
# --connect 127.0.0.1:<port>`, which the agent talks to over MCP, and which forwards every tool call to the app's
# control channel as JSON lines on a loopback port.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def box(x, y, w, h, title, sub, fill="#EEF1FB", stroke=BLUE):
    sx.rect(x, y, w, h, radius=6, fill=fill, stroke=stroke, width=1.2)
    sx.text(title, x + w / 2, y + h / 2 - 8, 13, INK, anchor="center", valign="middle")
    sx.text(sub, x + w / 2, y + h / 2 + 10, 13, DIM, anchor="center", valign="middle")

with sx.doc("bg-agent-wiring", 680, 276):
    box(70, 20, 200, 54, "agent program", "its own model and tools", fill="#FDF0E7", stroke=ORANGE)
    box(400, 20, 200, 54, "splinx-cli mcp", "Splinx's MCP server")
    sx.rect(30, 158, 620, 106, radius=8, fill=None, stroke=INK, width=1.0)
    sx.text("Splinx desktop app", 46, 250, 13, DIM, valign="middle")
    box(70, 176, 200, 54, "Agent panel", "chat, cards, approvals")
    box(400, 176, 200, 54, "control channel", "runs commands, queries")
    sx.arrow((150, 176), (150, 74), col=INK, w=1.1, both=True)
    sx.text("ACP", 160, 112, 13, INK, valign="middle")
    sx.text("stdin / stdout", 160, 130, 13, DIM, valign="middle")
    sx.arrow((270, 47), (400, 47), col=INK, w=1.1, both=True)
    sx.text("MCP", 335, 33, 13, INK, anchor="center", valign="middle")
    sx.text("stdin / stdout", 335, 63, 13, DIM, anchor="center", valign="middle")
    sx.arrow((500, 74), (500, 176), col=INK, w=1.1, both=True)
    sx.text("JSON lines", 510, 112, 13, INK, valign="middle")
    sx.text("127.0.0.1:port", 510, 130, 13, DIM, valign="middle")
    sx.text("message, answer,", 140, 104, 13, DIM, anchor="right", valign="middle")
    sx.text("plan, permission", 140, 122, 13, DIM, anchor="right", valign="middle")
