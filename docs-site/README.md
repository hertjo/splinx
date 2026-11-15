# Splinx documentation

The documentation site: Next.js with Fumadocs, MDX pages in `content/docs`, KaTeX for maths.

```sh
npm install
npm run dev      # http://localhost:3000/docs
npm run build
```

## Structure

Root folders are the sidebar's tabs: `get-started`, `guide`, `agent`, `automate`, `reference`, `internals`.
Every section and every Guide module has an overview (`index.mdx`) and a page per feature.

## Writing a page

- **An example for every feature:** `<Example title="…">` around the code and its result.
- **Screenshots and clips:** `<Shot name="…" alt="…" />` and `<Clip name="…" />` read `public/media/<name>.png|webp|mp4`
  (and `<name>-dark.*` for the dark theme). Until a scene is filmed they show its name in a placeholder frame.
- **Background:** the end of a module: the methods and maths underneath, explained step by step. Put the
  `## Background` heading inside `<Background>` (maths as `$…$`, `$$…$$`).
- **Click paths:** every UI step in order with the app's own labels and icons:
  `<Click><Ui kind="menu">Window</Ui><Ui icon="sx-cube">3D and Materials</Ui></Click>`. Kinds: button, menu, tab,
  panel, tool, field, option, key, canvas. Icons are the names in `assets/icons`.
- **Wording:** plain and professional; no slogans or taglines.
- `<Steps>`/`<Step>`, `<Tabs>`/`<Tab>`, `<Cards>`/`<Card>`, `<Kbd>⌘Z</Kbd>`; `<Planned>` lists what a page not yet
  written will cover.
