---
name: splinx-slides
description: Figures and animations for slide decks made in Splinx (a static figure for a PDF deck that matches an animation, key frames, web or video versions). Use when the user mentions slides, a deck, a talk, a presentation or a lecture.
---

# Deck figures in Splinx

A deck usually needs the same figure twice: an animation for the talk and static pages for the PDF. Build one
script and derive both, so they match exactly.

## Workflow

1. **Ask** the slide size (16:9 is 960 × 540 pt) and the background (the dark palette background, or white) in one
   card, unless the deck is known.
2. **Build the animation** as a sequence (see `splinx-animation`): one beat per idea, each `label=`ed.
3. **Static version = the end of the animation.** Draw the final picture with the same drawing functions, not a
   redrawn copy, so the static figure is identical to the last frame.
4. **Key frames for the PDF:** one page per beat, each beat's end moment:

```python
seq = sx.sequence(reset=False)      # the sequence the plays above built
seq.prepare(W, H)
for i, s in enumerate(seq.segments, 1):
    sx.single(f"slide-{i}", W, H, lambda s=s: seq.at(s["end"]))
```

5. **Web and video:** 30 fps. `timeline_export` writes MP4 (1080p or 4K), GIF or WebP from the timeline;
   `sx.Anim(...).web()` writes an HTML player.
6. **Check** each page with `screenshot` and `sx.check()`, the animation with `timeline_contact_sheet` and
   `check_animation` (`compare_to` the static page's PNG to prove the end frame matches); text at least ~14 pt on
   a 960 pt wide slide.

## Checklist

- The same palette, fonts and stroke widths on every slide of the deck.
- No titles or captions inside the figure: the slide has its own.
- The static page and the animation's last frame match exactly.
- Nothing important near the edges (keep ~5 % margins).
