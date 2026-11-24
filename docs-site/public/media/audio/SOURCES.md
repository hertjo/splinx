# Sources of the sound examples

The examples on the explainer-video pages are made by `scripts/audio_examples.py`; their waveforms by
`scripts/audio_peaks.py`. Every processing step is the app's own code (`splinx-cli audio loudness|clean|duck|sfx`,
the neural voice of `splinx.anim.speech`, the respelling of `splinx.anim.lexicon`); the limiter and the K-weighting
filter are line-by-line ports of `crates/audio/src/loudness.rs`.

## Recordings of a person

From the **LJ Speech Dataset 1.1** (Keith Ito and Linda Johnson, 2017), read by Linda Johnson for LibriVox.
Licence: **public domain** ("This dataset is in the public domain in the USA (and likely other countries too)",
https://keithito.com/LJ-Speech-Dataset/). Only the utterances used were fetched, one by one, from the mirror
https://huggingface.co/datasets/flexthink/ljspeech (`wavs/<id>.wav`).

| Utterance | Text | Used in |
| --- | --- | --- |
| LJ001-0161 | "There seems to be no reason why ordinary paper should not be better made," | `denoise-*` |
| LJ001-0151 | "the unit of the book being looked on as the two pages forming an opening." | `trim-*` |
| LJ008-0288 | "The consequences were plainly proved to the inspectors." | `highpass-*` |

The room noise under them is synthesised and added by the script: pink noise and a 60 Hz hum with two harmonics
(`denoise-*`, `trim-*`), and rumble below 55 Hz with a 31 Hz tone (`highpass-*`).

## Neural voice

All other speech, and every sample of the voice table (`../voices/<line>/<voice>.m4a`), is the **Kokoro-82M**
model run offline through `splinx.anim.speech`. Licence: **Apache 2.0**, which allows any use of the audio it makes.

## Music and effects

- The music bed (`kweight-*`, `normalise-*`, `duck-*`, `limiter-*`, `loop-*`) and the soft impact (`limiter-*`) are
  synthesised for the narration demo (an ambient pad, a sub bass and bells, made from oscillators and filters in
  NumPy; no samples or recordings). Original work made for Splinx.
- The ticks (`lufs-peak-ticks`) are the app's built-in tick (`splinx-cli audio sfx tick`), also synthesised.
