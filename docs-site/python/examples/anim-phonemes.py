# Examples for splinx.anim.phonemes. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown. A recording is made by a person; here a voice of the neural engine stands in for one, told to say
# "Nguyen" as "win" with a phoneme entry, so the cells run anywhere.

# %% recognise  [no picture]
from splinx.anim import phonemes, speech

said = speech.speak("Nguyen", "bm_george", engine="kokoro", lexicon=[{"written": "Nguyen", "ipa": "wˈɪn"}])
heard = phonemes.recognise(said, "Nguyen")               # readings ranked by how well they explain the sound
print("default ", heard["default"])                      # how the voices read it without an entry
print("heard   ", heard["heard"])                        # the recogniser alone
print("ipa     ", heard["ipa"])                          # what to store: {"written": "Nguyen", "ipa": …}
for c in heard["choices"]:                               # the best three, as the review offers them
    print("choice  ", c["ipa"], c["source"], c["fit"])
print("phonemes", [(p["phoneme"], p["start"], p["end"]) for p in heard["phonemes"]])

# %% frames
import numpy as np
from splinx import draw as sx
from splinx.anim import phonemes, speech

said = speech.speak("Kubernetes", "af_heart", engine="kokoro")
f = phonemes.frames(said)                                # one row of probabilities every 20 ms
p = np.exp(f["logp"])
best = p.argmax(1)
used = [k for k in dict.fromkeys(phonemes.collapse(best))]   # the phonemes heard, in order
rows = [0] + used                                        # blank first
T, cw, ch, x0 = p.shape[0], 9, 16, 60
with sx.doc("phonemes-frames", x0 + T * cw + 20, 30 + ch * len(rows) + 40):
    for r, k in enumerate(rows):
        y = 20 + r * ch
        sx.text(f["labels"][k] or "blank", x0 - 8, y + ch * 0.7, 10, "#62667E", anchor="right")
        for t in range(T):
            v = float(p[t, k])
            if v > 0.02:                                 # darker = more likely
                sx.rect(x0 + t * cw, y + 1, cw - 1, ch - 2, fill="#3B5BDB", stroke=None, opacity=100 * v)
    y = 20 + ch * len(rows) + 16
    for t in range(0, T, 25):
        sx.text(f"{t * 0.02:.1f} s", x0 + t * cw, y, 9.5, "#62667E", anchor="center")

# %% readings  [no picture]
from splinx.anim import phonemes

for word in ["GPT", "kubectl", "Hermite"]:               # what a person may mean by the written word
    print(word, phonemes.readings(word))

# %% fit  [no picture]
from splinx.anim import phonemes, speech

said = speech.speak("Hermite", "bm_george", engine="kokoro", lexicon=[{"written": "Hermite", "ipa": "ɛɹmˈiːt"}])
f = phonemes.frames(said)
for ipa in ["ɛɹmˈiːt", "ɛmˈiːt", "hˈɜːmaɪt"]:             # log p(reading | recording): higher fits better
    print(ipa, round(phonemes.fit(f["logp"], f["labels"], ipa), 1))

# %% pace  [no picture]
from splinx.anim import phonemes, speech

said = speech.speak("Kubernetes", "bm_george", engine="kokoro")
heard = phonemes.recognise(said, "Kubernetes")
print(heard["ipa"], round(heard["seconds"], 2), "s")
print("af_heart at", phonemes.pace(heard["seconds"], heard["ipa"], "af_heart"))   # speed to match the recording

# %% model_dir  [no picture]
import os
from splinx.anim import phonemes

print(os.path.relpath(phonemes.model_dir(), os.path.dirname(os.path.dirname(phonemes.model_dir()))))

# %% model  [no picture]
import os
from splinx.anim import phonemes

print(sorted(os.listdir(phonemes.model())))              # downloaded once, checked by size and SHA-256

# %% ready  [no picture]
from splinx.anim import phonemes

print(phonemes.ready())
