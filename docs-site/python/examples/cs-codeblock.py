# Examples for splinx.cs.codeblock. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% code
from splinx import draw as sx

SRC = '''def fib(n):
    """The n-th Fibonacci number."""
    a, b = 0, 1
    for _ in range(n):
        a, b = b, a + b  # step
    return a


print(fib(10))
'''
with sx.doc("cs-codeblock-code", 300, 160):
    x0, y0, x1, y1 = sx.code(SRC, 12, 12, 9)      # returns the block's box
    sx.text("→ 55", x1 + 10, y1 - 14, 10, "#3B5BDB")

# %% tokens
from splinx import draw as sx
from splinx.cs.codeblock import THEME, tokens

src = 'for k in range(3):\n    print(k)  # loop'
toks = [(k, t) for k, t in tokens(src) if k not in ("space", "newline")]   # [(kind, text)]
half = (len(toks) + 1) // 2
with sx.doc("cs-codeblock-tokens", 360, 70 + 15 * half):
    sx.code(src, 10, 10, 9, numbers=False)
    for i, (kind, text) in enumerate(toks):           # each token and its kind, in two columns
        x, y = 14 + 175 * (i // half), 66 + 15 * (i % half)
        sx.text(repr(text), x, y, 9, THEME.get(kind, "#16143C"))
        sx.text(kind, x + 80, y, 9, "#6C6A8E")
