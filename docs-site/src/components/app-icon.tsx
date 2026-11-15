import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

/** The app's own icons, read from the repository's `assets/icons` at build time. */
const ICONS = join(process.cwd(), '..', 'assets', 'icons');
const cache = new Map<string, string | null>();

function svg(name: string): string | null {
  if (!cache.has(name)) {
    const file = join(ICONS, `${name}.svg`);
    cache.set(name, existsSync(file) ? readFileSync(file, 'utf8') : null);
  }
  return cache.get(name) ?? null;
}

/** One of Splinx's icons, two-tone as in the app (ink outline, sky fill). Nothing when the name is unknown. */
export function AppIcon({ name, size = 16, className = '' }: { name: string; size?: number; className?: string }) {
  const s = svg(name);
  if (!s) {
    if (process.env.NODE_ENV !== 'production') console.warn(`[app-icon] unknown icon ${name}`);
    return null;
  }
  return (
    <span
      className={`sx-icon ${className}`}
      style={{ width: size, height: size }}
      aria-hidden
      dangerouslySetInnerHTML={{ __html: s }}
    />
  );
}
