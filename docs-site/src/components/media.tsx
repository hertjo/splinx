import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { Clapperboard, ImageIcon } from 'lucide-react';
import { AutoVideo } from './auto-video';

/** Does `public/media/<file>` exist (media are filmed by the capture tool, `docs/scenes`)? */
const has = (file: string) => existsSync(join(process.cwd(), 'public', 'media', file));

/** What a page will show once its scene is filmed: the scene's name, framed like the media it stands for. */
function Pending({ kind, name, caption }: { kind: 'clip' | 'shot'; name: string; caption?: string }) {
  const Icon = kind === 'clip' ? Clapperboard : ImageIcon;
  return (
    <figure className="sx-media not-prose">
      <div className="sx-pending">
        <Icon size={22} strokeWidth={1.5} aria-hidden />
        <span className="sx-pending-name">{name}</span>
        <span className="sx-pending-note">{kind === 'clip' ? 'clip' : 'screenshot'} filmed by the capture tool</span>
      </div>
      {caption && <figcaption>{caption}</figcaption>}
    </figure>
  );
}

/** A short looping clip of Splinx (`<name>.mp4`, `<name>-dark.mp4`, posters `.webp`), muted, paused off-screen. */
export function Clip({ name, caption, alt }: { name: string; caption?: string; alt?: string }) {
  if (!has(`${name}.mp4`)) return <Pending kind="clip" name={name} caption={caption} />;
  const dark = has(`${name}-dark.mp4`);
  return (
    <figure className="sx-media not-prose">
      <AutoVideo src={`/media/${name}.mp4`} poster={has(`${name}.webp`) ? `/media/${name}.webp` : undefined} label={alt ?? caption ?? name} className={dark ? 'sx-light' : ''} />
      {dark && <AutoVideo src={`/media/${name}-dark.mp4`} poster={has(`${name}-dark.webp`) ? `/media/${name}-dark.webp` : undefined} label={alt ?? caption ?? name} className="sx-dark" />}
      {caption && <figcaption>{caption}</figcaption>}
    </figure>
  );
}

/** A screenshot of Splinx (`<name>.png`, and `<name>-dark.png` for the dark theme). */
export function Shot({ name, caption, alt }: { name: string; caption?: string; alt: string }) {
  const file = ['webp', 'png'].map((x) => `${name}.${x}`).find(has);
  if (!file) return <Pending kind="shot" name={name} caption={caption} />;
  const darkFile = ['webp', 'png'].map((x) => `${name}-dark.${x}`).find(has);
  return (
    <figure className="sx-media not-prose">
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src={`/media/${file}`} alt={alt} loading="lazy" className={darkFile ? 'sx-light' : ''} />
      {darkFile && (
        // eslint-disable-next-line @next/next/no-img-element
        <img src={`/media/${darkFile}`} alt="" aria-hidden loading="lazy" className="sx-dark" />
      )}
      {caption && <figcaption>{caption}</figcaption>}
    </figure>
  );
}
