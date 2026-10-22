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
4. **Mark the slides:** `sx.slide("label")` where each slide begins (a click in the talk plays it, then it holds
   its last frame); `sx.slide("label", loop=True)` for an idle slide that repeats while shown (end it where it
   began). Bring things in with animations (`sx.FadeIn`…): an `sx.add` right after a mark already shows on the
   slide before.
5. **Every form of the talk from the one script:**

```python
a = sx.Anim("talk", W, H, fps=30)
a.web(slides=True)    # talk.html: offline presentation (arrows, PageUp/PageDown, F full screen, ?slide=3)
a.keyframes()         # talk-keyframes.pdf: one page per slide, the moment it holds
a.beamer("figs")      # figs/talk-1.pdf …, talk-slides.tex with the \janim[\linewidth]{figs/talk}{n}{fps}{keys} call
```

   Without the app: `python -m splinx slides talk.py --html --pdf --beamer figs`. In the app, View › Present (F5)
   plays the slides full screen. Video: `timeline_export` writes MP4 (1080p or 4K), GIF or WebP from the timeline.
6. **Check** each page with `screenshot` and `sx.check()`, the animation with `timeline_contact_sheet` and
   `check_animation` (`compare_to` the static page's PNG to prove the end frame matches); text at least ~14 pt on
   a 960 pt wide slide.

## Brand palette

When slides or figures are for an organisation (a lecture at MIT CSAIL, a talk at Google), search the web for its
official brand colours: prefer brand-guideline pages and cite them. Call `propose_palette` with 2–5 colours
(primary first), the source URLs and the mode; the chat shows the swatch card with hex and RGB. Ask with `ask_user`
("Use this palette?": Yes / Adjust / Try darker / Use default), then build with that palette:
`sx.deck.use("<json path>")`.

- Colours only: never fetch or embed logos automatically.
- Nothing official found: say so and propose a palette inferred from the name, or the default.
- Web search and page fetches may ask the user's permission first (a card in the panel).

## Checklist

- The same palette, fonts and stroke widths on every slide of the deck.
- No titles or captions inside the figure: the slide has its own.
- The static page and the animation's last frame match exactly.
- Nothing important near the edges (keep ~5 % margins).
