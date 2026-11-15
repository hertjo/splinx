from splinx import draw as sx

# How the MCP server schedules a stream of tool calls: calls that change a document, the timeline or the app run
# one at a time in arrival order (top lane); reads and lookups in the concurrent list run at once on a backend of
# their own (bottom lane). Times are illustrative; the order rules are the server's.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
X0, U = 170, 62     # page x of t = 0, pt per second

calls = [  # (arrives, lasts, name, changes?)
    (0.0, 5.6, "script_run", True),
    (1.0, 0.5, "script_status", False),
    (1.6, 0.8, "draw_shape", True),
    (2.9, 0.6, "screenshot", False),
    (4.7, 0.4, "list_commands", False),
]

with sx.doc("bg-mcp-lanes", 680, 220):
    sx.text("changes, in order", X0 - 14, 52, 13, INK, anchor="right", valign="middle")
    sx.text("reads, at once", X0 - 14, 134, 13, INK, anchor="right", valign="middle")
    busy = 0.0
    for t, d, name, change in calls:
        if change:
            start = max(t, busy)
            busy = start + d
            y, col, fill = 40, BLUE, "#EEF1FB"
        else:
            start, y, col, fill = t, 122, ORANGE, "#FDF0E7"
        sx.dot(X0 + U * t, 196, 2.6, col=col)
        if start > t:
            sx.line(X0 + U * t, y + 36, X0 + U * start, y + 36, stroke=DIM, width=0.9, dash=[2, 2])
            sx.line(X0 + U * t, y + 31, X0 + U * t, y + 41, stroke=DIM, width=0.9)
            sx.text(f"{name} waits", X0 + U * (t + start) / 2, y + 54, 13, DIM, anchor="center", valign="middle")
        sx.rect(X0 + U * start, y, U * d, 24, radius=3, fill=fill, stroke=col, width=1.1)
        if d > 2:
            sx.text(name, X0 + U * (start + d / 2), y + 12, 13, INK, anchor="center", valign="middle")
        elif change:
            sx.text(name, X0 + U * (start + d / 2), y - 12, 13, INK, anchor="center", valign="middle")
        else:
            sx.text(name, X0 + U * (start + d / 2), y + 38, 13, INK, anchor="center", valign="middle")
    sx.line(X0, 196, X0 + U * 7.6, 196, stroke=INK, width=0.9)
    sx.text("calls arrive", X0 - 14, 196, 13, DIM, anchor="right", valign="middle")
