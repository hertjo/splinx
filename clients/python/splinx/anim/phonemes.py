r"""Pronunciation from a recording: a person says a word, and the neural voice learns to say it that way.

:func:`recognise` turns a short recording of a word or name into a phoneme spelling for the neural voice (the
``ipa`` of a pronunciation entry, see :mod:`splinx.anim.lexicon`), so every Kokoro voice, American or British,
female or male, says the word as recorded. ``sx.pronounce("LLaMA", recording="llama.wav")`` does it in a script.

How it works:

1. **Frames.** The recording is made mono at 16 kHz, its leading and trailing silence trimmed, and read by a
   phoneme recogniser, wav2vec2-lv-60-espeak-cv-ft (Apache-2.0, by Meta AI; the 8-bit ONNX export, 318 MB,
   downloaded once into the Splinx cache on first use, see :func:`model_dir`). The network looks at the sound in
   overlapping windows and gives, every 20 ms, a probability for each phoneme and for "blank" (nothing new).
2. **Phonemes.** The most likely symbol of each frame, repeats merged and blanks dropped (CTC decoding), is the
   phoneme string heard; a beam search adds the next most likely strings. Only the sounds of English are
   considered, since the voices speak English.
3. **Candidates.** A real microphone (a Bluetooth headset above all) blurs sounds, the first consonant most, so
   what was heard is not trusted alone. The readings a person may mean by the written word are gathered too: the
   voice's own (as written, in lower case, capitalised), the letters one by one (GPT; kube + C T L), and the word
   as in French, German, Spanish or Italian (names: Hermite as "air-meet"). Each heard string is also moved towards
   each of these one phoneme at a time while a change costs the recording less than 2 nats of likelihood.
4. **Ranking.** Every candidate c is scored by how well it explains the recording x: CTC's forced-alignment
   log-likelihood log p(c | x), summed over every frame path that collapses to c, less the best candidate's. Sounds
   the voices don't tell apart count as one (a vowel long or short, an unstressed schwa heard as an open vowel, an
   "r" not said). Several takes are judged together by averaging the score over them. A reading of the written
   word gets a head start of 12 nats (6 for another language's), so it wins unless the sound clearly says
   otherwise; the best three are offered, at least one heard and one from the written word.
5. **Stress.** A reading of the written word keeps its own stress marks. A heard one keeps the default's when it
   was said with the default's vowels; otherwise the recording decides: the main stress goes on the vowel with the
   most loudness × duration.
6. **English vowels.** In a heard reading, an unstressed open vowel at the end of the word, or one much weaker
   than the stressed vowel, is a schwa (ə, as in "llama"), as is an unstressed "ɛ" before a final "l" ("sequel");
   the recogniser's open "a" is "ɑː" under stress ("father").

:func:`pace` compares how long the word lasts in the recording with how long a voice takes, for a speed factor.

Runs on the computer's own processor (ONNX Runtime, two threads) on macOS, Windows and Linux; a one-second
recording takes about a tenth of a second once the model is loaded. Needs ``splinx[voice]``.
"""
from __future__ import annotations

import hashlib
import json
import os
import sys
import threading

from .. import storage

__all__ = ["recognise", "readings", "fit", "frames", "pace", "model_dir", "model", "ready"]

MODEL = "wav2vec2-lv-60-espeak-cv-ft"
# the 8-bit ONNX export of facebook/wav2vec2-lv-60-espeak-cv-ft (Apache-2.0), pinned to one revision
MODEL_URL = ("https://huggingface.co/onnx-community/wav2vec2-lv-60-espeak-cv-ft-ONNX/resolve/"
             "c69750f5043e5e1f8a71ab95dd3b98338c280c92/")
MODEL_FILES = {
    "onnx/model_int8.onnx": (317_712_780, "74174710e34035bbb7f611601d016c32fc575de7a6f53b1078107dc10a84e7ae"),
    "vocab.json": (4_637, "d732ab2456c0c017930001dc9af0b41b3b93d25b2eb9740bf9d925508d7d87d0"),
}
RATE = 16_000  # samples a second the network reads
HOP = 320  # samples between its frames (20 ms)
PAD = 0.25  # seconds of silence put around the trimmed word before it is read
THREADS = 2

# The sounds of English in the recogniser's alphabet (espeak's IPA): only these, and blank, are considered.
ENGLISH = ("p b t d k ɡ f v θ ð s z ʃ ʒ h m n ŋ l ɹ w j tʃ dʒ ɾ ʔ "
           "i iː ɪ eɪ ɛ æ a aɪ aʊ ɑ ɑː ɒ ɔ ɔː ɔɪ oʊ əʊ ʊ u uː ʌ ə ɚ ɜ ɜː ᵻ ɐ əl ɪɹ ɛɹ ʊɹ ɑːɹ ɔːɹ oːɹ "
           "aɪɚ aɪə iə eə ʊə n̩ l̩").split()
VOWELS = frozenset("i iː ɪ e eɪ ɛ æ a aɪ aʊ ɑ ɑː ɒ ɔ ɔː ɔɪ o oʊ əʊ ʊ u uː ʌ ə ɚ ɜ ɜː ᵻ ɐ əl ɪɹ ɛɹ ʊɹ ɑːɹ ɔːɹ "
                   "oːɹ aɪɚ aɪə iə eə ʊə".split())
# symbols the voice's alphabet writes differently, or that it has no sound for, as the nearest it has
_TO_VOICE = {"oːɹ": "ɔːɹ", "n̩": "ən", "l̩": "əl", "o": "oʊ", "e": "eɪ"}
_TOKENS = sorted(set(ENGLISH) | {"ʤ", "ʧ"}, key=len, reverse=True)
TAU = 2.0  # nats: the most one step towards the default may cost the recording (the heard string is preferred)
# unstressed vowels the recogniser writes for an English schwa, and the open "a" it uses for "ɑː" under stress
_SCHWA_LIKE = {"a", "ɐ", "ʌ", "ɑ"}

_LOCK = threading.Lock()
_SESSION = None
_VOCAB: list[str] | None = None


# ---- the model

def model_dir() -> str:
    """Return the folder the recogniser's files are kept in (``<Splinx cache>/models/phonemes/<model>``)."""
    return os.path.join(storage.cache_dir("models"), "phonemes", MODEL)


def _sha256(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def model(progress=None) -> str:
    """Return the folder holding the recogniser, downloading its files once (318 MB) into :func:`model_dir`. Each
    file is checked by its size and SHA-256. ``progress(done, total)`` is called while downloading."""
    d = model_dir()
    for name, (size, sha) in MODEL_FILES.items():
        path = os.path.join(d, os.path.basename(name))
        if os.path.exists(path) and os.path.getsize(path) == size:
            continue
        import urllib.request
        os.makedirs(d, exist_ok=True)
        print(f"splinx: downloading the phoneme recogniser's {os.path.basename(name)} ({size / 1e6:.0f} MB, once) "
              f"into {d}", file=sys.stderr, flush=True)
        part = f"{path}.{os.getpid()}.part"
        try:
            def hook(blocks, block, total, size=size):
                if progress:
                    progress(min(blocks * block, size), size)
            urllib.request.urlretrieve(MODEL_URL + name, part, hook)
            if os.path.getsize(part) != size or _sha256(part) != sha:
                raise OSError(f"{name} arrived damaged or incomplete; try again")
            os.replace(part, path)
        finally:
            if os.path.exists(part):
                os.remove(part)
    return d


def ready() -> bool:
    """Whether the recogniser is downloaded."""
    d = model_dir()
    return all(os.path.exists(os.path.join(d, os.path.basename(n))) and
               os.path.getsize(os.path.join(d, os.path.basename(n))) == s for n, (s, _) in MODEL_FILES.items())


def _session():
    global _SESSION, _VOCAB
    with _LOCK:
        if _SESSION is None:
            import onnxruntime as ort
            d = model()
            o = ort.SessionOptions()
            o.intra_op_num_threads = int(os.environ.get("SPLINX_PHONEME_THREADS", THREADS))
            o.inter_op_num_threads = 1
            _SESSION = ort.InferenceSession(os.path.join(d, "model_int8.onnx"), o, providers=["CPUExecutionProvider"])
            ids = json.load(open(os.path.join(d, "vocab.json"), encoding="utf-8"))
            _VOCAB = [""] * (max(ids.values()) + 1)
            for k, v in ids.items():
                _VOCAB[v] = k
        return _SESSION, _VOCAB


# ---- sound

def load(path: str):
    """A sound file as mono float32 samples at 16 kHz."""
    import numpy as np
    import soundfile as sf
    x, rate = sf.read(path, dtype="float32", always_2d=True)
    x = x.mean(axis=1)
    if rate != RATE:
        from math import gcd

        from scipy.signal import resample_poly
        g = gcd(int(rate), RATE)
        x = resample_poly(x, RATE // g, int(rate) // g).astype(np.float32)
    return x


def trim(x, db: float = -45.0, pad: float = 0.15):
    """The samples without leading and trailing silence (10 ms frames `db` under the loudest), `pad` seconds kept
    each side; and the index of the first sample kept."""
    import numpy as np
    h = RATE // 100
    n = len(x) // h
    if n == 0:
        return x, 0
    r = np.sqrt((x[: n * h].reshape(n, h) ** 2).mean(1) + 1e-12)
    on = np.flatnonzero(20 * np.log10(r / r.max()) > db)
    if len(on) == 0:
        return x, 0
    a = max(0, on[0] * h - int(pad * RATE))
    b = min(len(x), (on[-1] + 1) * h + int(pad * RATE))
    return x[a:b], a


def sounding(x, db: float = -40.0) -> float:
    """Seconds from the first to the last 10 ms frame within `db` of the loudest."""
    y, _ = trim(x, db, 0.0)
    return len(y) / RATE


# ---- frames → phonemes

def _log_softmax(z):
    import numpy as np
    z = z - z.max(-1, keepdims=True)
    return z - np.log(np.exp(z).sum(-1, keepdims=True))


def frames(path: str) -> dict:
    """What the recogniser hears in the recording at `path`, frame by frame: ``labels`` (blank first, then
    :data:`ENGLISH`), ``logp`` (log-probabilities, one row per 20 ms frame, each row summing to 1 in probability),
    ``t0`` (the file time of frame 0, in seconds), ``samples`` (the 16 kHz samples read, padding included) and
    ``sounding`` (the word's length in seconds)."""
    import numpy as np
    sess, vocab = _session()
    x = load(path)
    y, start = trim(x)
    pad = np.zeros(int(PAD * RATE), np.float32)
    y = np.concatenate([pad, y, pad])
    v = (y - y.mean()) / np.sqrt(y.var() + 1e-7)
    z = sess.run(None, {sess.get_inputs()[0].name: v[None, :].astype(np.float32)})[0][0]
    keep = [0] + [vocab.index(t) for t in ENGLISH if t in vocab]
    return {"labels": [""] + [vocab[i] for i in keep[1:]], "logp": _log_softmax(z[:, keep]),
            "t0": start / RATE - PAD, "samples": y, "sounding": sounding(x)}


def collapse(path_ids) -> list[int]:
    """CTC decoding of a frame-by-frame best path: repeats merged, blanks (0) dropped. (A symbol twice with a blank
    between stays twice; :func:`recognise` merges those too, as English has no long consonants.)"""
    out, prev = [], None
    for i in path_ids:
        i = int(i)
        if i != prev and i != 0:
            out.append(i)
        prev = i
    return out


def ctc_logp(lp, seq) -> float:
    """log p(seq | frames): the CTC forward sum over every frame path that collapses to `seq` (blank = 0)."""
    import numpy as np
    if not seq:
        return float(lp[:, 0].sum())
    ext = np.zeros(2 * len(seq) + 1, int)
    ext[1::2] = seq
    a = np.full(len(ext), -np.inf)
    a[0], a[1] = lp[0, 0], lp[0, ext[1]]
    skip = np.zeros(len(ext), bool)
    skip[2:] = (ext[2:] != 0) & (ext[2:] != ext[:-2])
    for t in range(1, lp.shape[0]):
        b = a.copy()
        b[1:] = np.logaddexp(b[1:], a[:-1])
        b[2:][skip[2:]] = np.logaddexp(b[2:][skip[2:]], a[:-2][skip[2:]])
        a = b + lp[t, ext]
    return float(np.logaddexp(a[-1], a[-2]))


def align(lp, seq) -> list[tuple[int, int]]:
    """The most likely frame span [start, end) of each symbol of `seq` (CTC Viterbi alignment)."""
    import numpy as np
    if not seq:
        return []
    ext = np.zeros(2 * len(seq) + 1, int)
    ext[1::2] = seq
    S, T = len(ext), lp.shape[0]
    D = np.full(S, -np.inf)
    D[0], D[1] = lp[0, 0], lp[0, ext[1]]
    back = np.zeros((T, S), np.int32)
    skip = np.zeros(S, bool)
    skip[2:] = (ext[2:] != 0) & (ext[2:] != ext[:-2])
    idx = np.arange(S)
    for t in range(1, T):
        stay, step = D, np.r_[-np.inf, D[:-1]]
        jump = np.where(skip, np.r_[-np.inf, -np.inf, D[:-2]], -np.inf)
        cand = np.stack([stay, step, jump])
        k = cand.argmax(0)
        back[t] = idx - k
        D = cand.max(0) + lp[t, ext]
    s = S - 1 if D[S - 1] >= D[S - 2] else S - 2
    spans = [[-1, -1] for _ in seq]
    for t in range(T - 1, -1, -1):
        if s % 2 == 1:
            k = s // 2
            if spans[k][1] < 0:
                spans[k][1] = t + 1
            spans[k][0] = t
        s = back[t, s] if t else s
    return [(a, b) for a, b in spans]


def _edits(a, b):
    """The edits (kind, index, symbol) of one shortest way from sequence a to b."""
    n, m = len(a), len(b)
    D = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n + 1):
        D[i][0] = i
    for j in range(m + 1):
        D[0][j] = j
    for i in range(1, n + 1):
        for j in range(1, m + 1):
            D[i][j] = min(D[i - 1][j] + 1, D[i][j - 1] + 1, D[i - 1][j - 1] + (a[i - 1] != b[j - 1]))
    out, i, j = [], n, m
    while i or j:
        if i and j and D[i][j] == D[i - 1][j - 1] + (a[i - 1] != b[j - 1]):
            if a[i - 1] != b[j - 1]:
                out.append(("sub", i - 1, b[j - 1]))
            i, j = i - 1, j - 1
        elif i and D[i][j] == D[i - 1][j] + 1:
            out.append(("del", i - 1, None))
            i -= 1
        else:
            out.append(("ins", i, b[j - 1]))
            j -= 1
    return out


def _apply(a, edit):
    kind, i, s = edit
    a = list(a)
    if kind == "sub":
        a[i] = s
    elif kind == "del":
        del a[i]
    else:
        a.insert(i, s)
    return a


def towards(lp, heard, prior, tau: float = TAU) -> list[int]:
    """`heard` moved towards `prior` one edit at a time, the cheapest first, while an edit lowers log p(· | frames)
    by less than `tau`."""
    cur, score = list(heard), ctc_logp(lp, heard)
    while True:
        best = None
        for e in _edits(cur, prior):
            cand = _apply(cur, e)
            s = ctc_logp(lp, cand)
            if s > score - tau and (best is None or s > best[1]):
                best = (cand, s)
        if best is None:
            return cur
        cur, score = best


# ---- the voice's alphabet

def split(ipa: str) -> list[str]:
    """A phoneme spelling as symbols of :data:`ENGLISH` (longest first), stress marks and spaces kept as their own
    items; the voice's one-letter affricates ʤ ʧ read as dʒ tʃ."""
    out, i = [], 0
    while i < len(ipa):
        c = ipa[i]
        if c in "ˈˌ ":
            out.append(c)
            i += 1
            continue
        for t in _TOKENS:
            if ipa.startswith(t, i):
                out.append({"ʤ": "dʒ", "ʧ": "tʃ"}.get(t, t))
                i += len(t)
                break
        else:
            out.append(c)
            i += 1
    return out


def to_voice(symbols: list[str]) -> str:
    """Recogniser symbols in the voice's alphabet."""
    return "".join(_TO_VOICE.get(s, s) for s in symbols)


def _cost(a: str, b: str) -> int:
    return 0 if a == b else (1 if (a in VOWELS) == (b in VOWELS) else 2)


def _vowel_class(v: str) -> str:
    """A vowel as compared with the default's: length aside, the r-coloured and reduced schwas one."""
    v = v.replace("ː", "")
    return {"ɚ": "ə", "ɐ": "ə", "ᵻ": "ɪ", "ɜ": "ə"}.get(v, v)


def marks(heard: list[str], default: str, loudness: list[float], words: int = 1) -> str:
    """The heard symbols as a spelling for the voice, with stress marks and word spaces: taken from `default` where
    its vowels line up with the heard ones (main stress on the loudest vowel when none does); spaces only when the
    default has one fewer than `words`."""
    plain, mark, space = [], {}, set()
    pending = None
    for t in split(default or ""):
        if t in "ˈˌ":
            pending = t
        elif t == " ":
            if plain:
                space.add(len(plain) - 1)
        else:
            if pending and t in VOWELS:
                mark[len(plain)] = pending
                pending = None
            plain.append(t)
    n, m = len(heard), len(plain)
    D = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n + 1):
        D[i][0] = i
    for j in range(m + 1):
        D[0][j] = j
    for i in range(1, n + 1):
        for j in range(1, m + 1):
            D[i][j] = min(D[i - 1][j] + 1, D[i][j - 1] + 1, D[i - 1][j - 1] + _cost(heard[i - 1], plain[j - 1]))
    pair, i, j = {}, n, m
    while i and j:
        if D[i][j] == D[i - 1][j - 1] + _cost(heard[i - 1], plain[j - 1]):
            pair[i - 1] = j - 1
            i, j = i - 1, j - 1
        elif D[i][j] == D[i - 1][j] + 1:
            i -= 1
        else:
            j -= 1
    vowels = [i for i, t in enumerate(heard) if t in VOWELS]
    dvowels = [j for j, t in enumerate(plain) if t in VOWELS]
    # the default's stress only when the word was said with the default's vowels (the same ones, in order, length
    # and r-colouring aside);
    # otherwise the recording decides: the main stress on the vowel with the most loudness × duration, no others
    if vowels and [_vowel_class(heard[i]) for i in vowels] == [_vowel_class(plain[j]) for j in dvowels]:
        got = {i: mark[j] for i, j in zip(vowels, dvowels) if j in mark}
    else:
        got = {}
    if vowels and "ˈ" not in got.values():
        got = {max(vowels, key=lambda i: loudness[i] if i < len(loudness) else 0.0): "ˈ"}
    heard = list(heard)
    top = next((i for i, m in got.items() if m == "ˈ"), None)
    for i in vowels:
        if heard[i] not in _SCHWA_LIKE or got.get(i):
            continue
        # an unstressed open vowel at the end, or short and quiet beside the stressed one: a schwa
        weak = top is not None and i < len(loudness) and top < len(loudness) and loudness[i] < 0.6 * loudness[top]
        if i == vowels[-1] and (i == len(heard) - 1 or weak) or weak:
            heard[i] = "ə"
    # an unstressed "ɛ" before a word-final "l" is the schwa of English "-el" (sequel, model)
    for i in vowels:
        if heard[i] == "ɛ" and not got.get(i) and i == len(heard) - 2 and heard[-1] == "l":
            heard[i] = "ə"
    # the recogniser's open "a" has no place of its own in the voices' English: "ɑː" when stressed (father)
    for i in vowels:
        if heard[i] == "a":
            heard[i] = "ɑː" if got.get(i) == "ˈ" else "ɑ"
    gaps = {i for i in range(len(heard) - 1) if pair.get(i) in space}
    if len(gaps) != words - 1:
        gaps = set()
    return "".join(got.get(i, "") + _TO_VOICE.get(t, t) + (" " if i in gaps else "") for i, t in enumerate(heard))


def default(written: str, lang: str = "en-us") -> str | None:
    """The neural voice's own phoneme spelling of `written` (None without its package)."""
    try:
        return _g2p(written, lang)
    except ImportError:
        return None


def _single(seq: list[int]) -> list[int]:
    """The same symbol twice in a row once."""
    return [s for i, s in enumerate(seq) if i == 0 or s != seq[i - 1]]


# ---- candidate readings, ranked by how well each explains the recording

# Scoring a reading, each of its symbols stands for the recogniser's symbols the voices don't tell apart or that
# the recogniser mixes up in the same place: a vowel long or short, an unstressed schwa heard as any open or central
# vowel, an "r"-coloured vowel said without the "r" (as most non-American speakers do), "t"/"d" and the flap.
_SAME = {}
for _group in (["i", "iː"], ["u", "uː"], ["a", "ɑ", "ɑː"], ["ɔ", "ɔː", "ɒ"], ["ɜ", "ɜː", "ɚ"], ["oʊ", "əʊ", "o"],
               ["eɪ", "e"], ["ɛɹ", "eə", "ɛ"], ["ɪɹ", "iə", "ɪ"], ["ʊɹ", "ʊə"], ["əl", "l̩"]):
    for _s in _group:
        _SAME[_s] = _group
_SAME.update({"ɛ": ["ɛ"], "ɪ": ["ɪ"], "ə": ["ə", "ɐ", "ʌ", "a", "ɑ", "ɚ", "ᵻ", "ɪ"], "ɚ": ["ɚ", "ə", "ɜ", "ɜː", "ɐ"],
              "ɑːɹ": ["ɑːɹ", "ɑː", "ɑ", "a"], "ɔːɹ": ["ɔːɹ", "oːɹ", "ɔː", "ɔ"], "oːɹ": ["ɔːɹ", "oːɹ", "ɔː", "ɔ"],
              "t": ["t", "ɾ"], "d": ["d", "ɾ"], "ɾ": ["ɾ", "t", "d"]})
# a symbol the recogniser may also hear as two (an "r"-coloured vowel and an "r", a syllabic "l" as "ə l")
_PARTS = {"ɛɹ": ["ɛ", "ɹ"], "ɑːɹ": ["ɑː", "ɹ"], "ɔːɹ": ["ɔː", "ɹ"], "oːɹ": ["ɔː", "ɹ"], "ɪɹ": ["ɪ", "ɹ"],
          "ʊɹ": ["ʊ", "ɹ"], "əl": ["ə", "l"], "l̩": ["ə", "l"], "n̩": ["ə", "n"], "aɪɚ": ["aɪ", "ɚ"], "aɪə": ["aɪ", "ə"]}
BONUS = 12.0  # nats: how much better a reading only heard must fit than the voice's reading of the word, to win
FOREIGN_BONUS = 6.0  # the same for a reading as in another language (less likely meant than the voice's own)
# other languages a name or word may come from: their readings (by the same speech engine as the voice's default)
FOREIGN = {"fr-fr": "French", "de": "German", "es": "Spanish", "it": "Italian"}
# their sounds as the nearest the English voices have
_FOREIGN_SOUNDS = [("ɛ̃", "æn"), ("ɑ̃", "ɑn"), ("ɔ̃", "ɔn"), ("œ̃", "æn"), ("ɐ̃", "ən"), ("ĩ", "in"), ("ũ", "un"),
                   ("̃", ""), ("ʁ", "ɹ"), ("ʀ", "ɹ"), ("r", "ɹ"), ("ɾ", "ɹ"), ("x", "k"), ("ç", "h"), ("ʝ", "j"),
                   ("β", "v"), ("ɣ", "ɡ"), ("ʎ", "lj"), ("ɲ", "nj"), ("ɔø", "ɔɪ"), ("ø", "ɜː"), ("œ", "ɜ"),
                   ("y", "uː"), ("ɨ", "ɪ"), ("ɐ", "ə"), ("ʏ", "ʊ")]
_VOWEL_LETTERS = set("aeiouyAEIOUY")


_TOKENIZER = None


_ENGINES: dict = {}


def _g2p(text: str, lang: str) -> str:
    """`text` as the voice reads it, in phonemes (the speech engine of :func:`default`); another language's engine
    is started once and kept."""
    from kokoro_onnx.tokenizer import Tokenizer
    global _TOKENIZER
    if _TOKENIZER is None:
        _TOKENIZER = Tokenizer()
    if lang in ("en-us", "en-gb"):
        return _TOKENIZER.phonemize(text, lang)
    if lang not in _ENGINES:
        from phonemizer.backend import EspeakBackend
        _ENGINES[lang] = EspeakBackend(lang, preserve_punctuation=True, with_stress=True)
    out = _ENGINES[lang].phonemize([Tokenizer.normalize_text(text)], strip=True)[0]
    return "".join(c for c in out if c in _TOKENIZER.vocab).strip()


def as_one_word(ipa: str) -> str:
    """A reading of several words said as one: no spaces, every main stress but the last a secondary one."""
    n, k, out = ipa.count("ˈ"), 0, []
    for c in ipa:
        if c == " ":
            continue
        if c == "ˈ":
            k += 1
            c = "ˈ" if k == n else "ˌ"
        out.append(c)
    return "".join(out)


def foreign(written: str, lang: str) -> str | None:
    """`written` read as in another language (``"fr-fr"``, ``"de"``, ``"es"``, ``"it"``), in the English voices'
    sounds: ``foreign("Hermite", "fr-fr")`` is ``"ɛɹmˈiːt"``. None when the speech engine doesn't know the language."""
    s = _g2p(written, lang)
    if "(" in s:  # the engine switched to another language for this word
        return None
    for a, b in _FOREIGN_SOUNDS:
        s = s.replace(a, b)
    out: list[str] = []
    for t in split(s):
        if t in "ˈˌ ":
            out.append(t)
            continue
        stressed = bool(out) and out[-1] in "ˈˌ"
        t = {"e": "eɪ" if stressed else "ɛ", "o": "oʊ", "i": "iː", "u": "uː", "a": "ɑː"}.get(t, t)
        if out and out[-1] == t and t not in VOWELS:  # a double consonant is said once (llama)
            continue
        if t in ENGLISH or t in ("ɑː", "iː", "uː", "oʊ", "eɪ"):
            out.append(t)
    return to_voice(out).strip() or None


def readings(written: str, lang: str = "en-us") -> list[tuple[str, str]]:
    """The readings of `written` a person may mean, each as (phoneme spelling, source): the voice's own (as written,
    in lower case and capitalised: ``"default"``), the letters one by one (``"letters"``, for short or capitalised
    words like GPT and LLaMA; and a word with its last consonants spelled, kube + C T L), and as in French, German, Spanish or Italian (for
    names written with a capital and then small letters). No two the same."""
    w = " ".join(written.split())
    out = [(_g2p(w, lang), "default")]
    for v in (w.lower(), w.capitalize()):
        if v != w:
            out.append((_g2p(v, lang), "default"))
    letters = "".join(c for c in w if c.isalpha() and c.isascii())
    if 1 < len(letters) <= 6 and (any(c.isupper() for c in letters[1:]) or len(letters) <= 3
                                  or not set(letters) & _VOWEL_LETTERS):
        out.append((as_one_word(_g2p(" ".join(letters.upper()), lang)), "letters"))
    if " " not in w:
        for i in range(2, len(w) - 1):
            head, tail = w[:i], w[i:]
            if len(tail) >= 2 and tail.isalpha() and not set(tail) & _VOWEL_LETTERS and set(head) & _VOWEL_LETTERS:
                out.append((_g2p(head.lower(), lang) + " " + _g2p(" ".join(tail.upper()), lang), "letters"))
    # a name (a capital, then small letters) may come from another language; reading it so costs the speech engine
    # about half a second a language, once
    if w[:1].isupper() and w[1:].replace(" ", "").islower():
        for code in FOREIGN:
            f = foreign(w, code)
            if f:
                out.append((f, code))
    seen, unique = set(), []
    for ipa, src in out:
        if ipa and ipa not in seen:
            seen.add(ipa)
            unique.append((ipa, src))
    return unique


def _emission(lp, symbol, labels, cache):
    if symbol not in cache:
        import numpy as np
        cols = [labels.index(m) for m in _SAME.get(symbol, [symbol]) if m in labels]
        cache[symbol] = np.logaddexp.reduce(lp[:, cols], axis=1) if cols else np.full(lp.shape[0], -1e9)
    return cache[symbol]


def _soft_logp(lp, symbols, labels, cache) -> float:
    """CTC's log p(symbols | frames), each symbol any of the recogniser's symbols it stands for (:data:`_SAME`)."""
    import numpy as np
    if not symbols:
        return float(lp[:, 0].sum())
    E = np.stack([lp[:, 0]] + [_emission(lp, s, labels, cache) for s in symbols], 1)
    S = 2 * len(symbols) + 1
    col = np.zeros(S, int)
    col[1::2] = np.arange(1, len(symbols) + 1)
    skip = np.zeros(S, bool)
    for k in range(3, S, 2):
        skip[k] = symbols[k // 2] != symbols[k // 2 - 1]
    a = np.full(S, -np.inf)
    a[0], a[1] = E[0, 0], E[0, 1]
    Ec = E[:, col]
    for t in range(1, lp.shape[0]):
        b = a.copy()
        b[1:] = np.logaddexp(b[1:], a[:-1])
        b[2:][skip[2:]] = np.logaddexp(b[2:][skip[2:]], a[:-2][skip[2:]])
        a = b + Ec[t]
    return float(np.logaddexp(a[-1], a[-2]))


def fit(lp, labels, ipa: str, cache=None) -> float:
    """How well the reading `ipa` explains a recording's frames: log p(reading | frames) by CTC's forward sum, each
    symbol standing for the ones the voices don't tell apart (length, an unstressed schwa, a vowel's "r"); a symbol
    the recogniser may hear as two (``ɛɹ`` as ``ɛ ɹ``) taken either way, whichever fits better."""
    import itertools
    cache = {} if cache is None else cache
    symbols = [t for t in split(ipa) if t not in "ˈˌ "]
    two = [i for i, t in enumerate(symbols) if t in _PARTS][:3]
    best = -float("inf")
    for choice in itertools.product((False, True), repeat=len(two)):
        seq: list[str] = []
        for i, t in enumerate(symbols):
            seq += _PARTS[t] if i in two and choice[two.index(i)] else [t]
        best = max(best, _soft_logp(lp, seq, labels, cache))
    return best


def beam(lp, width: int = 12, n: int = 6, floor: float = -8.0) -> list[tuple[float, list[int]]]:
    """The `n` most likely symbol strings (CTC prefix beam search, `width` kept each frame, symbols under `floor` in
    a frame skipped), as (log-probability, symbol indices), the most likely first."""
    import numpy as np
    neg = -np.inf
    beams: dict = {(): (0.0, neg)}  # string → (log p ending in blank, log p ending in its last symbol)
    for t in range(lp.shape[0]):
        row = lp[t]
        nxt: dict = {}

        def add(key, pb, pn, nxt=nxt):
            ob, on = nxt.get(key, (neg, neg))
            nxt[key] = (np.logaddexp(ob, pb), np.logaddexp(on, pn))
        for key, (pb, pn) in beams.items():
            total = np.logaddexp(pb, pn)
            add(key, total + row[0], neg)
            last = key[-1] if key else None
            for k in np.flatnonzero(row > floor):
                k = int(k)
                if k == 0:
                    continue
                if k == last:
                    add(key, neg, pn + row[k])
                    add(key + (k,), neg, pb + row[k])
                else:
                    add(key + (k,), neg, total + row[k])
        beams = dict(sorted(nxt.items(), key=lambda kv: -np.logaddexp(*kv[1]))[:width])
    return sorted(((float(np.logaddexp(*v)), list(k)) for k, v in beams.items()), reverse=True)[:n]


def fold(ipa: str) -> str:
    """A reading without stress marks, spaces and length marks: two readings the same this way sound alike."""
    return "".join(c for c in ipa if c not in "ˈˌ ː")


def _loudness(f, ids):
    import numpy as np
    y, out = f["samples"], []
    for a, b in align(f["logp"], ids):
        seg = y[a * HOP:b * HOP]
        out.append(float(np.sqrt((seg ** 2).mean() + 1e-12)) * (b - a) if len(seg) else 0.0)
    return out


def _heard(f, ids, dflt, words):
    """A heard symbol string as a reading for the voice (stress, schwas: :func:`marks`)."""
    labels = f["labels"]
    return marks([labels[i] for i in ids], dflt or "", _loudness(f, ids), words)


def recognise(path, written: str | None = None, lang: str = "en-us", tau: float = TAU, choices: int = 3,
              bonus: float | None = None) -> dict:
    """The phoneme spelling of the word or name said in the recording at `path`, for the neural voice; `path` may
    be a list of recordings of the same word (several takes), which are then judged together.

    Readings are gathered and ranked by how well they explain the recording: the readings of `written` (the voice's
    own, the letters one by one, as in other languages: :func:`readings`), what the recogniser heard (its most
    likely strings, and each moved towards a reading of `written` while that costs the sound under `tau` nats: see
    the module's notes). Each is scored by CTC's log-likelihood of the reading given the recording, less the best
    reading's, averaged over the takes; a reading of `written` gets `bonus` nats, so it wins unless the sound
    clearly says otherwise.

    `lang` is the voice's language, ``"en-us"`` or ``"en-gb"``. The result: ``ipa`` (the best reading, to store as
    ``{"written": …, "ipa": …}``), ``choices`` (the best `choices` readings as ``{"ipa", "source", "fit"}``:
    ``source`` one of ``default`` ``letters`` ``fr-fr`` ``de`` ``es`` ``it`` ``heard`` ``guided``; ``fit`` the nats
    the reading explains the recording worse than the best fitting one, 0 or less), ``heard`` (the recogniser's own
    reading of the first take, no guide), ``default`` (the voice's reading of `written`, or None), ``phonemes``
    (``[{"phoneme", "start", "end"}]``, each phoneme's segment in the first take, in file seconds) and ``seconds``
    (how long the word lasts in the first take)."""
    paths = [path] if isinstance(path, (str, os.PathLike)) else list(path)
    takes = [frames(str(p)) for p in paths]
    labels = takes[0]["labels"]
    index = {s: i for i, s in enumerate(labels) if i}
    words = len(written.split()) if written else 1
    dflt = default(written, lang) if written else None
    lexical = readings(written, lang) if written and dflt is not None else []
    found: list[tuple[str, str]] = []
    heard0 = None
    for f in takes:
        lp = f["logp"]
        heard = _single(collapse(lp.argmax(-1)))
        heard0 = heard if heard0 is None else heard0
        strings = [heard] + [_single(s) for _, s in beam(lp)]
        for k, s in enumerate(strings):
            if s:
                found.append((_heard(f, s, dflt, words), "heard"))
        for ipa, _ in lexical:
            prior = _single([index[t] for t in split(ipa) if t in index])
            moved = _single(towards(lp, heard, prior, tau))
            if moved:
                found.append((_heard(f, moved, dflt, words), "guided"))
    caches = [{} for _ in takes]
    best: dict[str, dict] = {}
    for ipa, src in lexical + found:
        key = fold(ipa)
        if key in best and (best[key]["source"] not in ("heard", "guided") or src in ("heard", "guided")):
            continue
        best[key] = {"ipa": ipa, "source": src}
    cands = list(best.values())
    for f, cache in zip(takes, caches):
        s = [fit(f["logp"], labels, c["ipa"], cache) for c in cands]
        top = max(s)
        for c, v in zip(cands, s):
            c["fit"] = c.get("fit", 0.0) + (v - top) / len(takes)
    for c in cands:
        c["fit"] = round(c["fit"], 2)
    bonus = BONUS if bonus is None else bonus

    def prior(src):
        return 0.0 if src in ("heard", "guided") else FOREIGN_BONUS if src in FOREIGN else bonus
    cands.sort(key=lambda c: -(c["fit"] + prior(c["source"])))
    # the choices: the best, but at most all but one of one kind (heard, or from the written word), so a reading of
    # the written word is offered even when the sound was unclear, and what was heard even when the word guided
    kept, count = [], {True: 0, False: 0}
    for c in cands:
        kind = c["source"] in ("heard", "guided")
        if count[kind] < max(1, choices - 1) or not any(k["source"] in ("heard", "guided") != kind for k in cands):
            kept.append(c)
            count[kind] += 1
        if len(kept) == choices:
            break
    chosen = cands[0]["ipa"] if cands else ""
    f = takes[0]
    final = [index[t] for t in split(chosen) if t in index]
    spans = align(f["logp"], final)
    step = HOP / RATE
    # CTC places each phoneme as a short peak; its segment runs from halfway after the peak before to halfway
    # before the peak after (the first and last reach 60 ms beyond their peaks)
    cuts = [(spans[k][1] + spans[k + 1][0]) / 2 for k in range(len(spans) - 1)]
    edges = ([max(0.0, spans[0][0] - 3)] + cuts + [spans[-1][1] + 3]) if spans else []
    return {"ipa": chosen, "choices": kept, "heard": to_voice(labels[i] for i in heard0 or []),
            "default": dflt,
            "phonemes": [{"phoneme": labels[s], "start": round(f["t0"] + edges[k] * step, 3),
                          "end": round(f["t0"] + edges[k + 1] * step, 3)} for k, s in enumerate(final)],
            # the word's length: its phonemes' span (a level threshold also counts a real microphone's noise floor)
            "seconds": round((edges[-1] - edges[0]) * step if spans else f["sounding"], 3)}


def pace(seconds: float, ipa: str, voice: str = "af_heart", lo: float = 0.8, hi: float = 1.25) -> float:
    """The speed at which `voice` says `ipa` in `seconds` (its length in the recording, :func:`recognise`'s
    ``seconds``): the voice's own length at speed 1 over `seconds`, kept within [lo, hi] so the voice still sounds
    natural. 1.0 when it can't be measured."""
    if not seconds or seconds <= 0:
        return 1.0
    from . import speech
    k = speech._kokoro()
    audio, _ = k.create(ipa, voice=voice, is_phonemes=True, lang=speech.KOKORO_LANG[voice[0]])
    import numpy as np
    from scipy.signal import resample_poly
    x = resample_poly(np.asarray(audio, np.float32), 2, 3)  # 24 kHz → 16 kHz
    own = sounding(x)
    return round(float(min(hi, max(lo, own / seconds))), 3) if own > 0 else 1.0
