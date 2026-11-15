import { existsSync } from 'node:fs';
import { join } from 'node:path';
import type { ReactNode } from 'react';
import { AutoVideo } from './auto-video';

/** Does `public/media/<file>` exist? */
const has = (file: string) => existsSync(join(process.cwd(), 'public', 'media', file));

/**
 * A grid of finished results on the home page; each tile links to the page that shows how it was made.
 * `showcase` frames every tile edge to edge at 16:10, for videos and full-bleed renders.
 */
export function Gallery({ children, showcase = false }: { children: ReactNode; showcase?: boolean }) {
  return <div className={`sx-gallery not-prose${showcase ? ' sx-gallery-showcase' : ''}`}>{children}</div>;
}

/**
 * One result: a picture from `public/media/<name>.webp` (or `.png`), its title, and a line on how it was made.
 * With a `<name>.mp4` beside it the tile is a muted loop instead, the picture its poster: it loads nothing until
 * it scrolls into view, plays only while on screen, and stays on the poster for readers who prefer less motion.
 * `wide` lets a broad picture span two columns; `whole` keeps all of a picture in a showcase frame instead of filling
 * it, letterboxed in `bg` (white unless given).
 */
export function Tile({ name, href, title, children, alt, wide = false, whole = false, bg }: {
  name: string; href: string; title: string; children?: ReactNode; alt?: string; wide?: boolean; whole?: boolean;
  bg?: string;
}) {
  const file = ['webp', 'png'].map((x) => `${name}.${x}`).find(has);
  const video = has(`${name}.mp4`);
  return (
    <a className={`sx-tile${wide ? ' sx-tile-wide' : ''}${whole ? ' sx-tile-whole' : ''}`} href={href}>
      <span className="sx-tile-frame" style={bg ? { background: bg } : undefined}>
        {video ? (
          <AutoVideo src={`/media/${name}.mp4`} poster={file ? `/media/${file}` : undefined} label={alt ?? title} sound={false} />
        ) : file ? (
          // eslint-disable-next-line @next/next/no-img-element
          <img src={`/media/${file}`} alt={alt ?? title} loading="lazy" />
        ) : (
          <span className="sx-pending-name">{name}</span>
        )}
      </span>
      <span className="sx-tile-text">
        <span className="sx-tile-title">{title}</span>
        {children && <span className="sx-tile-note">{children}</span>}
      </span>
    </a>
  );
}

/** "Start from your goal": a grid of short reading paths. */
export function Paths({ children }: { children: ReactNode }) {
  return <div className="sx-paths not-prose">{children}</div>;
}

/** One reading path: a goal and the pages to read, in order (an ordered list of links as children). */
export function Path({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="sx-path">
      <div className="sx-path-title">{title}</div>
      <div className="sx-path-body">{children}</div>
    </section>
  );
}
