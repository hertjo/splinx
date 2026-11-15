# Examples for splinx.storage. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% cache_root
import os
from splinx import draw as sx
from splinx import storage

home = os.path.expanduser("~")
with sx.doc("storage-cache-root", 520, 120):
    sx.text("caches on this system live under", 20, 30, 10, color="#6C6A8E")
    sx.text(storage.cache_root().replace(home, "~"), 20, 52, 11, maxw=480)
    for i, plat in enumerate(("darwin", "win32", "linux")):
        root = storage.cache_root(plat, env={"HOME": "/home/ada", "LOCALAPPDATA": r"C:\Users\ada\AppData\Local"})
        sx.text(f"{plat}: {root}", 20, 78 + 14 * i, 8, color="#6C6A8E")

# %% cache_dir
import os
from splinx import draw as sx
from splinx import storage

home = os.path.expanduser("~")
with sx.doc("storage-cache-dir", 520, 100):
    for i, kind in enumerate((storage.TEX, storage.CHEM, storage.COMPUTE)):
        sx.text(kind, 20, 30 + 24 * i, 11, weight="semibold")
        sx.text(storage.cache_dir(kind).replace(home, "~"), 90, 30 + 24 * i, 9, color="#6C6A8E", maxw=410)

# %% cap
from splinx import draw as sx
from splinx import storage

caps = {k: storage.cap(k) / storage.MB for k in (storage.TEX, storage.CHEM, storage.COMPUTE)}
with sx.doc("storage-cap", 320, 140):
    top = max(caps.values())
    for i, (k, mb) in enumerate(caps.items()):
        w = 170 * mb / top
        sx.rect(80, 25 + 35 * i, w, 22, fill="#3B5BDB", stroke=None)
        sx.text(k, 70, 41 + 35 * i, 10, anchor="right")
        sx.text(f"{mb:.0f} MB", 86 + w, 41 + 35 * i, 9, color="#6C6A8E")

# %% folder_size
import os
from splinx import draw as sx
from splinx import storage

os.makedirs("demo", exist_ok=True)
sizes = []
for i in range(5):
    with open(f"demo/entry-{i}.bin", "wb") as f:
        f.write(b"\0" * 20_000)
    sizes.append(storage.folder_size("demo"))          # bytes under the folder
with sx.doc("storage-folder-size", 320, 150):
    for i, n in enumerate(sizes):
        h = 100 * n / sizes[-1]
        sx.rect(40 + 55 * i, 120 - h, 35, h, fill="#3B5BDB", stroke=None)
        sx.text(f"{n // 1000} kB", 57 + 55 * i, 115 - h, 8, anchor="center", color="#6C6A8E")
        sx.text(f"{i + 1} file{'s' if i else ''}", 57 + 55 * i, 136, 8, anchor="center")

# %% evict
import os
import time
from splinx import draw as sx
from splinx import storage

os.makedirs("cache", exist_ok=True)
now = time.time()
for i in range(8):                                     # entry 0 is the least recently used
    p = f"cache/e{i}.bin"
    with open(p, "wb") as f:
        f.write(b"\0" * 10_000)
    os.utime(p, (now, now - 86400 * (8 - i)))
done = storage.evict("cache", 50_000)                  # bring 80 kB under a 50 kB cap
with sx.doc("storage-evict", 340, 130):
    for i in range(8):
        kept = os.path.exists(f"cache/e{i}.bin")
        sx.rect(20 + 38 * i, 30, 30, 40, radius=4, fill="#3B5BDB" if kept else "#F5F5FA",
                stroke=None if kept else "#9AA0B5", dash=None if kept else [3, 2])
        sx.text(f"{8 - i} d", 35 + 38 * i, 86, 8, anchor="center", color="#6C6A8E")
    sx.text(f"removed {done['removed']} oldest, freed {done['freed'] // 1000} kB of {done['total'] // 1000} kB", 20, 115, 10)

# %% touch
import os
import time
from splinx import draw as sx
from splinx import storage

with open("entry.bin", "wb") as f:
    f.write(b"cached")
os.utime("entry.bin", (time.time(), time.time() - 3 * 86400))     # last used three days ago
before = (time.time() - os.stat("entry.bin").st_mtime) / 86400
storage.touch("entry.bin")                                        # a cache hit: marked used now
after = (time.time() - os.stat("entry.bin").st_mtime) / 86400
with sx.doc("storage-touch", 320, 110):
    for i, (label, age) in enumerate((("before touch", before), ("after touch", after))):
        sx.text(label, 20, 40 + 35 * i, 10)
        sx.rect(110, 28 + 35 * i, max(2, 30 * age), 16, fill="#E8862A" if i == 0 else "#2E9E5B", stroke=None)
        sx.text(f"last used {age:.1f} days ago", 120 + 30 * age, 40 + 35 * i, 9, color="#6C6A8E")

# %% note_write
import os
import threading
import time
from splinx import draw as sx
from splinx import storage

os.makedirs("cache", exist_ok=True)
old = time.time() - 7 * 86400
for i in range(6):
    p = f"cache/old-{i}.bin"
    with open(p, "wb") as f:
        f.write(b"\0" * 10_000)
    os.utime(p, (old, old + i))
before = storage.folder_size("cache")
storage.note_write("cache", 30_000)          # the first write of a process starts a sweep in the background
for t in threading.enumerate():
    if t.name == "splinx-cache-evict":
        t.join()
after = storage.folder_size("cache")
with sx.doc("storage-note-write", 320, 120):
    for i, (label, n) in enumerate((("before", before), ("after the sweep", after))):
        sx.rect(120, 25 + 35 * i, 180 * n / before, 20, fill="#3B5BDB", stroke=None)
        sx.text(label, 110, 39 + 35 * i, 10, anchor="right")
        sx.text(f"{n // 1000} kB", 125, 39 + 35 * i, 9, color="#FFFFFF")
    sx.text("cap 30 kB: least recently used entries removed", 20, 108, 9, color="#6C6A8E")
