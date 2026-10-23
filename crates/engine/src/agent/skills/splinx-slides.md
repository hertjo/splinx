---
name: splinx-slides
description: Slide decks, talks and lectures made in Splinx, always from the lecture template (sx.deck.new, deck build), with animations as figures in them. Use when the user mentions slides, a deck, a talk, a presentation or a lecture.
---

# Decks in Splinx

## The deck is always the template

For any slide deck, talk or lecture: ALWAYS create it with `sx.deck.new(...)` (CLI `python -m splinx deck new`)
using the default template, which is the owner's lecture template: title slide, band header, logo placement, fonts,
footer, slide numbers. Never draw title slides, headers or footers yourself. Change only content and palette
(`palette_json=` from `propose_palette`, or `palette=…`). Animations go into the deck as figures via
`Anim.beamer(deck/figs, base)` and the `\janim` line, then `python -m splinx deck build DIR` (PDF + web/offline
HTML). For live preview in the Script panel, preview the animation alone.

```python
sx.deck.new("talk", title="…", presenter="…", affiliation="…", palette_json="<propose_palette json>",
            slides=[{"title": "A loxodromic flow", "animation": "spiral.py"}])   # title slide + one frame
sx.deck.add_animation("talk", "more.py", slide_title="On the sphere")          # one more frame later
# then: python -m splinx deck build talk   → build/<slug>.pdf, -handout.pdf, web/, <slug>.html
```

A spec is a title or `{title, body (text or [bullets]), figure, animation (an sx.Anim or its script), section}`.
The script previewed live (ending in `.preview()`) works as it is: `Anim.beamer` renders it.
`Anim.web(slides=True)` is a stand-alone player, not the deck: never send it as the talk.

## The animation

1. **Build it** as a sequence (see `splinx-animation`), one beat per idea, each `label=`ed, with
   `sx.deck.use("talk/palette.json")` first so it is in the deck's colours. No title or caption inside it: the
   frame has its header.
2. **Mark the slides:** `sx.slide("label")` where each click begins; `sx.slide("label", loop=True)` for an idle
   slide (end it where it began). Bring things in with animations (`sx.FadeIn`…).
3. **The static version is its last frame**: the handout shows it; draw it with the same functions.
4. **Check** with `timeline_contact_sheet` and `check_animation`, text at least ~14 pt on a 960 pt wide slide;
   after the build, look at the handout pages.

## Brand palette

When slides or figures are for an organisation (a lecture at MIT CSAIL, a talk at Google), search the web for its
official brand colours: prefer brand-guideline pages and cite them. Call `propose_palette` with 2–5 colours
(primary first, a JSON array of "#RRGGBB"), the source URLs and the mode; the chat shows the swatch card. Ask with
`ask_user` ("Use this palette?": Yes / Adjust / Try darker / Use default), then pass its `json` path as
`palette_json=` to `sx.deck.new`.

- Colours only: never fetch or embed logos automatically.
- Nothing official found: say so and propose a palette inferred from the name, or the default.
- Web search and page fetches may ask the user's permission first (a card in the panel).

## Checklist

- Title slide, headers, logos, fonts and footer come from the template, unchanged.
- The same palette and stroke widths in every figure; nothing important near the edges (~5 % margins).
- Built with `deck build`; report the PDF and HTML paths.
- Review it in the app: `deck_open`, then `deck_sheet`.
