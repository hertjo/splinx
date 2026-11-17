"""Examples for the narration.* commands. Narration is sound and timing, so no example draws a picture; the results
show the script, the timing and the settings. The engine keeps the script; the app makes each line's sound (and
fills in the timeline and measured lengths that `segments`, `scenes` and `lengths` stand for here)."""

# The animation's timeline as the app passes it: three segments (plays and waits) in two scenes.
SEGMENTS = [{"label": "intro", "start": 0, "end": 3}, {"label": "spread", "start": 3, "end": 6},
            {"label": "end", "start": 6, "end": 8}]
SCENES = [{"label": "circle", "start": 0, "end": 6}, {"label": "result", "start": 6, "end": 8}]

FIXTURES = {
    "narration-script": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("intro", "narration.add", {"text": "Start with a circle of radius r.", "pin": {"segment": "intro"}}),
        ("spread", "narration.add", {"text": "Its area grows with the square of the radius.",
                                     "pin": {"segment": "spread"}}),
        ("last", "narration.add", {"text": "Doubling r makes the disc four times as large."}),
    ],
    "narration-take": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("line", "narration.add", {"text": "Start with a circle of radius r.", "file": "vo/01-circle.wav"}),
    ],
    "narration-effect": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("whoosh", "narration.effect.add", {"sound": "builtin:whoosh", "start": 2.5}),
    ],
    "narration-chapter": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("chapter", "narration.chapter.add", {"t": 0, "title": "The circle"}),
    ],
    "narration-lexicon": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "narration.lexicon.add", {"written": "DDPM", "spoken": "D D P M"}),
        (None, "narration.lexicon.add", {"written": "Kokoro", "ipa": "kˈOkəɹO"}),
    ],
}
FIXTURE_NOTES = {
    "narration-script": "a document whose narration has three lines, the first two pinned to the segments "
                        "“intro” and “spread”",
    "narration-take": "a document with one narration line and a recorded take of it",
    "narration-effect": "a document with a whoosh on the Sound track at 2.5 s",
    "narration-chapter": "a document with a chapter “The circle” at the start",
    "narration-lexicon": "a document that says DDPM letter by letter and Kokoro by its phonemes",
}

# One cue of the first line, as the app passes it to the caption commands: the line starts at 0 s.
CUE = [{"start": 0.0, "end": 2.4, "text": "Start with a circle\nof radius r.", "words": [
    {"text": "Start", "start": 0.0, "end": 0.35}, {"text": "with", "start": 0.4, "end": 0.6},
    {"text": "a", "start": 0.65, "end": 0.7}, {"text": "circle", "start": 0.75, "end": 1.2},
    {"text": "of", "start": 1.3, "end": 1.4}, {"text": "radius", "start": 1.45, "end": 1.9},
    {"text": "r.", "start": 2.0, "end": 2.4}]}]
TWO_CUES = [{"start": 0.0, "end": 1.2, "text": "Start with a circle", "words": CUE[0]["words"][:4]},
            {"start": 1.3, "end": 2.4, "text": "of radius r.", "words": CUE[0]["words"][4:]}]

N = {"picture": False}

EXAMPLES = {
    # ------------------------------------------------------------ the script
    "narration.add": {**N, "title": "Add a line pinned to a segment", "calls": [
        ("narration.add", {"text": "Start with a circle of radius r.", "voice": "bm_george", "rate": 155,
                           "pin": {"segment": "intro"}})]},
    "narration.list": {**N, "title": "Read the script", "fixture": "narration-script", "calls": [
        ("narration.list", {})]},
    "narration.edit": {**N, "title": "Tighten a line and slow it down", "fixture": "narration-script", "calls": [
        ("narration.edit", {"id": "$spread", "text": "Its area grows as r squared.", "rate": 140, "pause": 0.8})]},
    "narration.remove": {**N, "title": "Delete the last line", "fixture": "narration-script", "calls": [
        ("narration.remove", {"ids": ["$last"]})]},
    "narration.move": {**N, "title": "Make the last line the first", "fixture": "narration-script", "calls": [
        ("narration.move", {"id": "$last", "to": 0})]},
    "narration.set": {**N, "title": "Write the whole script at once", "calls": [
        ("narration.set", {"lines": [
            {"text": "A random walk takes one step at a time.", "pin": {"scene": "walk"}},
            {"text": "After n steps it is about the square root of n from the start.", "pause": 0.6},
            {"text": "That is diffusion.", "rate": 140}]})]},
    "narration.narrator": {**N, "title": "A British voice at a calm pace", "calls": [
        ("narration.narrator", {"voice": "bf_emma", "rate": 155})]},
    # ------------------------------------------------------------ timing
    "narration.pin": {**N, "title": "Start a line a second into a segment", "fixture": "narration-script", "calls": [
        ("narration.pin", {"id": "$last", "segment": "end", "offset": 1})]},
    "narration.layout": {**N, "title": "Where each line plays", "fixture": "narration-script", "calls": [
        ("narration.layout", {"segments": SEGMENTS, "scenes": SCENES, "lengths": {"1": 2.4, "2": 4.2, "3": 3.1}})]},
    "narration.hold": {**N, "title": "Hold the first segment for a second", "fixture": "narration-script", "calls": [
        ("narration.hold", {"segment": "intro", "seconds": 1})]},
    "narration.retime": {**N, "title": "Drag a pinned line later", "fixture": "narration-script", "calls": [
        ("narration.retime", {"id": "$spread", "start": 4, "segments": SEGMENTS, "scenes": SCENES,
                              "lengths": {"1": 2.4, "2": 2.8, "3": 3.1}})]},
    "narration.fit": {**N, "title": "Hold the segment until the line ends", "fixture": "narration-script", "calls": [
        ("narration.fit", {"id": "$spread", "how": "extend", "segments": SEGMENTS, "scenes": SCENES,
                           "lengths": {"1": 2.4, "2": 4.2, "3": 3.1}})]},
    "narration.anchor": {**N, "title": "Reach the segment on the word “square”", "fixture": "narration-script",
                         "calls": [("narration.anchor", {"id": "$spread", "word": "square"})]},
    # ------------------------------------------------------------ pronunciation
    "narration.lexicon.add": {**N, "title": "Spell out an abbreviation", "calls": [
        ("narration.lexicon.add", {"written": "DDPM", "spoken": "D D P M"})]},
    "narration.lexicon.remove": {**N, "title": "Remove a pronunciation", "fixture": "narration-lexicon", "calls": [
        ("narration.lexicon.remove", {"written": "Kokoro"})]},
    "narration.lexicon.list": {**N, "title": "The document's pronunciations", "fixture": "narration-lexicon",
                               "calls": [("narration.lexicon.list", {})]},
    # ------------------------------------------------------------ captions
    "narration.caption.style": {**N, "title": "Subtitles with the spoken word highlighted", "calls": [
        ("narration.caption.style", {"mode": "popOn", "placement": "subtitle", "highlight": "word",
                                     "highlightColor": "#FFD43B", "plate": True, "maxCps": 17})]},
    "narration.caption.edit": {**N, "title": "Correct a caption's text", "fixture": "narration-take", "calls": [
        ("narration.caption.edit", {"line": "$line", "current": CUE, "origin": 0, "cue": 0,
                                    "text": "Start with a circle\nof radius r"})]},
    "narration.caption.split": {**N, "title": "Split a caption before “of”", "fixture": "narration-take", "calls": [
        ("narration.caption.split", {"line": "$line", "current": CUE, "origin": 0, "cue": 0, "at": 5})]},
    "narration.caption.merge": {**N, "title": "Merge two captions", "fixture": "narration-take", "calls": [
        ("narration.caption.merge", {"line": "$line", "current": TWO_CUES, "origin": 0, "cue": 0})]},
    "narration.caption.reflow": {**N, "title": "Drop the hand edits", "fixture": "narration-take", "calls": [
        ("narration.caption.split", {"line": "$line", "current": CUE, "origin": 0, "cue": 0, "at": 5}),
        ("narration.caption.reflow", {"line": "$line"})]},
    # ------------------------------------------------------------ recorded takes
    "narration.take.add": {**N, "title": "Import a second take", "fixture": "narration-take", "calls": [
        ("narration.take.add", {"id": "$line", "file": "vo/01-circle-b.wav", "name": "Slower"})]},
    "narration.take.activate": {**N, "title": "Go back to the voice", "fixture": "narration-take", "calls": [
        ("narration.take.activate", {"id": "$line", "take": None})]},
    "narration.take.rename": {**N, "title": "Name a take", "fixture": "narration-take", "calls": [
        ("take:take", "narration.take.add", {"id": "$line", "file": "vo/01-circle-b.wav"}),
        ("narration.take.rename", {"id": "$line", "take": "$take", "name": "Warmer"})]},
    "narration.take.remove": {**N, "title": "Forget a take", "fixture": "narration-take", "calls": [
        ("take:take", "narration.take.add", {"id": "$line", "file": "vo/01-circle-b.wav"}),
        ("narration.take.remove", {"id": "$line", "take": "$take"})]},
    "narration.clean": {**N, "title": "Clean up a room recording", "fixture": "narration-take", "calls": [
        ("narration.clean", {"id": "$line", "highpass": True, "plosives": True, "denoise": True, "strength": 0.5,
                             "trim": True, "margin": 0.2})]},
    # ------------------------------------------------------------ the mix
    "narration.track": {**N, "title": "Put the music bed 16 dB under the voice", "calls": [
        ("narration.track", {"track": "music", "db": -16})]},
    "narration.mix": {**N, "title": "Web loudness with ducking", "calls": [
        ("narration.mix", {"normalize": True, "target": -16, "ceiling": -1, "duck": {"on": True, "depth": 10}})]},
    "narration.music": {**N, "title": "Loop the music bed", "calls": [
        ("narration.music", {"loop": True, "crossfade": 2, "fadeOut": 4})]},
    "narration.envelope": {**N, "title": "Fade the music down under the first line", "calls": [
        ("narration.envelope", {"target": "music", "points": [[0, 0], [1.5, -12], [6, -12], [7.5, 0]]})]},
    # ------------------------------------------------------------ sound effects
    "narration.effect.add": {**N, "title": "A whoosh as the circle appears", "calls": [
        ("narration.effect.add", {"sound": "builtin:whoosh", "start": 2.5, "db": -8, "label": "circle in"})]},
    "narration.effect.edit": {**N, "title": "Swap the whoosh for a chime", "fixture": "narration-effect", "calls": [
        ("narration.effect.edit", {"id": "$whoosh", "sound": "builtin:chime", "start": 6, "db": -6})]},
    "narration.effect.remove": {**N, "title": "Delete a sound effect", "fixture": "narration-effect", "calls": [
        ("narration.effect.remove", {"id": "$whoosh"})]},
    # ------------------------------------------------------------ chapters
    "narration.chapter.add": {**N, "title": "A chapter at a scene", "calls": [
        ("narration.chapter.add", {"scene": "result", "title": "The result"})]},
    "narration.chapter.edit": {**N, "title": "Rename and move a chapter", "fixture": "narration-chapter", "calls": [
        ("narration.chapter.edit", {"id": "$chapter", "t": 1.5, "title": "A circle of radius r"})]},
    "narration.chapter.remove": {**N, "title": "Delete every chapter", "fixture": "narration-chapter", "calls": [
        ("narration.chapter.remove", {"all": True})]},
}
