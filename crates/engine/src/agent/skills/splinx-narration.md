---
name: splinx-narration
description: Write, voice and mix professional narration for a Splinx animation (explainer voice-overs, teacher–student dialogues, tightening a script that runs long, captions, pronunciation, music and effects). Use whenever the user asks for narration, a voice-over, a script to be spoken, a dialogue, or to fix how a narrated video sounds.
---

# Narration in Splinx

Narration lives in the document (`narration.*` commands through `run_command`; `list_commands` with filter
`narration` lists them all). The app speaks each line in the background with neural voices, places it on the
timeline and holds the animation where a line runs long. Read `reference.md` in this folder before writing: it
holds the craft (writing for the ear, dialogue, maths, sound) and worked examples.

## Workflow

1. **Read the animation.** `narration.plan {wpm: 165}` (scenes, segments, room in words, what is already
   spoken) and a contact sheet: note what each segment *shows*.
2. **Plan beats:** a hook, one idea per beat, a turn, a recap. Budget ≤ 90 % of each segment's `words`.
3. **Cast.** `narration.voices`. One narrator (`narration.narrator {voice, rate}`), or a teacher and a student
   (e.g. `am_onyx` at 175–182 wpm, `af_sky` at 160). Never two voices at once.
4. **Write the whole script in one call:** `narration.set {lines: [{text, voice?, rate?, pause?, pin}]}`. Pin a
   line to the segment it explains when it fits; when a beat spans several short segments, pin it to the scene
   with an `offset` (`{scene, offset}`). Fill about 75–85 % of the video with speech. Symbols and abbreviations the
   voice misreads get `narration.lexicon.add`; the line's text keeps the written form (captions show it).
5. **Wait for the sounds** (`narration.status` until `making` is 0), then **review**: `narration.review`. Fix every
   issue: tighten a line that overflows (preferred), else `narration.fit {how: extend}`; re-pin overlaps; slow down
   hurried lines. Repeat until `ok` (silence notes may stay when the picture carries the moment).
6. **Sound.** Music 12–20 dB under the voice (`narration.track {track: music, db}`), ducking on
   (`narration.mix`), at most a few effects on scene changes and reveals (`narration.effect.add`), loudness target
   −16 LUFS (`narration.loudness` to check).
7. **Captions.** `narration.status` → `captions[].tooFast`; fix by shortening lines.
8. **Report** what you wrote and why: structure, casting, each review fix, what's left for the user, and the
   numbers (length, held, LUFS).

## Rules

- Write for the ear: short sentences, varied length, contractions, one idea per line, no symbol-by-symbol
  equations ("the noise variance grows", not "sigma squared t").
- The picture and the words agree: say what is on screen *when* it is on screen; never describe what isn't shown.
- Never write a respelling into a line ("D D P M", "alpha bar"): the captions show the text. Use the lexicon.
- Each line carries one concrete idea the picture shows; no bare labels ("Collect terms."), no filler questions.
- Never leave `overflow`, `overlap` or `failed` issues. Never set rates outside 140–190 wpm.
- Always do step 6 and say what you set (music dB, ducking, effects) — or why you kept it.
- Keep the user's own lines (script voiceovers, recorded takes) unless asked; `narration.set` keeps a line's takes
  when you pass its `id`.
