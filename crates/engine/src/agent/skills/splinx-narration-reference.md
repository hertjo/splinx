# Narration craft for Splinx explainers

## Writing for the ear

- **Hook first.** The first line makes the viewer want the answer: a question, a surprise, a stake. "A diffusion
  model learns to turn noise into data — by learning to undo noise." Not "In this video we will discuss…".
- **One idea per line.** A line is a breath: 8–20 words. Vary the length; a short line after two long ones lands.
- **Signpost.** "First…", "Now watch…", "Here's the trick:", "So…". The viewer can't scroll back.
- **Contractions and plain words.** "it's", "we'll", "doesn't". Prefer "shrinks" to "is diminished".
- **Say it once, show it once.** Point at what appears ("this curve", "the bright dots") at the moment it appears.
- **Recap at the end** in one sentence that names the idea, then stop. No "thanks for watching".
- **Read it aloud in your head at speed.** If you stumble, the voice will too.

## Maths out loud

- Say what a formula *means*, not its symbols: "the mean shrinks by alpha t" is fine for a symbol on screen; a
  whole equation is "each step keeps most of the point and adds a little noise".
- Symbols the voice reads badly get a pronunciation entry: `narration.lexicon.add {written: "DDPM", spoken: "D D P M"}`,
  `{written: "ᾱ", spoken: "alpha bar"}`. The reading table already reads common LaTeX and Greek; captions keep the
  written form.
- Numbers: "a hundred steps", "one half"; avoid long decimals.

## Dialogue (teacher and student)

- The student asks what the viewer is thinking, right before the animation answers it. Short questions (6–12 words).
- The teacher answers in one or two lines, then the picture does the rest.
- Alternate; never two student lines in a row; let the teacher carry 60–70 % of the words.
- Voices: teacher `am_onyx` (175–182 wpm) or `bm_george`; student `af_sky` or `af_bella` (155–165 wpm).
  Give the narrator the teacher's voice (`narration.narrator`) and set `voice` on the student's lines.
- Pauses: 0.15–0.3 s between a question and its answer; 0.5–0.8 s before a reveal.

## Timing

- `narration.plan` gives each segment's room in words at the rate. Use about 80–90 %: speech that fills a segment
  to the last frame feels rushed.
- Pin each line to the segment it explains. A line a little longer than its segment is fine: the animation holds
  its last frame until the line ends (`held` in the plan). More than ~30 % held reads as a slideshow: tighten.
- Anchor a line on a word when an animation should start *on* that word: `narration.anchor {id, word}`.
- Tightening a script that runs long: cut adjectives and throat-clearing first ("basically", "in other words",
  "what we can see here is"), then merge two lines into one, then move detail to the picture. Keep whole,
  natural sentences: "Shrink, then add noise." is a caption, not narration; "Each step shrinks the cloud a
  little, then adds fresh noise." is narration. Aim for holds under about 10 % of the video, not zero, and keep
  every idea the picture needs explained.
- Captions read too fast (`tooFast` in `narration.status`) are fixed by shortening those lines.

## Sound

- Music: a bed under speech, 12–20 dB below the voice, ducked (on by default: −8 dB under speech).
- Effects: a whoosh into a scene change, a soft impact on a title, a chime on a result. Two to four per minute at
  most, at −6 to −10 dB. `narration.effects` lists them.
- Loudness: the mix is brought to −16 LUFS (web) automatically; `narration.loudness` reports it.

## Review loop (what "done" means)

1. `narration.status`: every line `made`, no `overflow`, wpm 140–190, no `lost`.
2. `narration.review`: `ok: true` (or only `silence` notes you chose to keep).
3. Captions: no `tooFast` cues.
4. Listen to the first line and the densest line (`narration.play {line}`).
5. Report the numbers: length, held seconds, LUFS, and the decisions you made.

## Worked example (a 30-second explainer of exponential decay)

Plan: segments `intro` 4 s (11 words at 165 wpm), `decays begin` 8 s (22), `the curve` 10 s (27), `half-life` 8 s (22).

```json
{"lines": [
  {"text": "Every one of these atoms will decay. But when?", "pin": {"segment": "intro"}},
  {"text": "Nobody can say for one atom. Watch the crowd instead: they go at a steady rate.", "pin": {"segment": "decays begin"}},
  {"text": "Count the survivors and you get this curve. Each second, the same share disappears.", "pin": {"segment": "the curve"}},
  {"text": "So there's a fixed time for half to go: the half-life. Wait again, and half of the rest.", "pin": {"segment": "half-life"}}
]}
```
