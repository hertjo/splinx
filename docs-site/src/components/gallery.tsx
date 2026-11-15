import { existsSync } from 'node:fs';
import { join } from 'node:path';
import type { ReactNode } from 'react';

/** Does `public/media/<file>` exist? */
const has = (file: string) => existsSync(join(process.cwd(), 'public', 'media', file));

/** A grid of finished results on the home page; each tile links to the page that shows how it was made. */
export function Gallery({ children }: { children: ReactNode }) {
  return <div className="sx-gallery not-prose">{children}</div>;
}

/**
 * One result: a picture from `public/media/<name>.webp` (or `.png`), its title, and a line on how it was made.
 * `wide` lets a broad picture span two columns.
 */
export function Tile({ name, href, title, children, alt, wide = false }: {
  name: string; href: string; title: string; children?: ReactNode; alt?: string; wide?: boolean;
}) {
  const file = ['webp', 'png'].map((x) => `${name}.${x}`).find(has);
  return (
    <a className={`sx-tile${wide ? ' sx-tile-wide' : ''}`} href={href}>
      <span className="sx-tile-frame">
        {file ? (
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
