import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { ReactNode } from 'react';
import { AutoVideo } from './auto-video';
import { Chapters } from './chapters';

/** Does `public/media/<file>` exist (media are filmed by the capture tool, `docs/scenes`)? */
const has = (file: string) => existsSync(join(process.cwd(), 'public', 'media', file));

/**
 * Does `public/media/<file>` have an audio track? `data/media-audio.json` lists the clips that do (written by
 * `scripts/media_audio.py` with ffprobe); a clip it doesn't know yet is left to the browser to tell.
 */
export function hasSound(file: string): boolean | undefined {
  try {
    const d = JSON.parse(readFileSync(join(process.cwd(), 'data', 'media-audio.json'), 'utf8')) as { checked: string[]; sound: string[] };
    return d.sound.includes(file) ? true : d.checked.includes(file) ? false : undefined;
  } catch {
    return undefined;
  }
}

/** What a page will show once its scene is filmed: the scene's name, framed like the media it stands for. */
function Pending({ kind, name, caption }: { kind: 'clip' | 'shot'; name: string; caption?: string }) {
  return (
    <figure className="sx-media not-prose">
      <div className="sx-pending">
        <span className="sx-pending-name">{name}</span>
        <span className="sx-pending-note">{kind === 'clip' ? 'clip' : 'screenshot'} filmed by the capture tool</span>
      </div>
      {caption && <figcaption>{caption}</figcaption>}
    </figure>
  );
}

/**
 * A short looping clip of Splinx (`<name>.mp4`, `<name>-dark.mp4`, posters `.webp`), paused off-screen; it starts
 * muted, and a clip with sound gets a button to unmute it. A long clip can list its `chapters` (`[seconds, title]`)
 * under it, each playing the clip from there; it then needs an `id`, which `?t=seconds` links use to start it there.
 */
export function Clip({ name, caption, alt, id, chapters }: { name: string; caption?: string; alt?: string; id?: string; chapters?: [number, string][] }) {
  if (!has(`${name}.mp4`)) return <Pending kind="clip" name={name} caption={caption} />;
  const dark = has(`${name}-dark.mp4`);
  return (
    <figure className="sx-media not-prose" id={id}>
      <AutoVideo src={`/media/${name}.mp4`} poster={has(`${name}.webp`) ? `/media/${name}.webp` : undefined} label={alt ?? caption ?? name} className={dark ? 'sx-light' : ''} sound={hasSound(`${name}.mp4`)} />
      {dark && <AutoVideo src={`/media/${name}-dark.mp4`} poster={has(`${name}-dark.webp`) ? `/media/${name}-dark.webp` : undefined} label={alt ?? caption ?? name} className="sx-dark" sound={hasSound(`${name}-dark.mp4`)} />}
      {caption && <figcaption>{caption}</figcaption>}
      {chapters && id && <Chapters target={id} items={chapters} />}
    </figure>
  );
}

/** The home page's lead animation (`<name>.mp4`, poster `<name>.webp`): full width, muted, looping, with a caption
 * that may hold links. A reader who prefers less motion sees the poster. */
export function Hero({ name, alt, children }: { name: string; alt: string; children?: ReactNode }) {
  if (!has(`${name}.mp4`)) return <Pending kind="clip" name={name} />;
  return (
    <figure className="sx-media sx-hero not-prose">
      <AutoVideo src={`/media/${name}.mp4`} poster={has(`${name}.webp`) ? `/media/${name}.webp` : undefined} label={alt} sound={hasSound(`${name}.mp4`)} eager />
      {children && <figcaption>{children}</figcaption>}
    </figure>
  );
}

/** A screenshot of Splinx (`<name>.png`, and `<name>-dark.png` for the dark theme). */
export function Shot({ name, caption, alt, small = false }: { name: string; caption?: string; alt: string; small?: boolean }) {
  const file = ['webp', 'png'].map((x) => `${name}.${x}`).find(has);
  if (!file) return <Pending kind="shot" name={name} caption={caption} />;
  const darkFile = ['webp', 'png'].map((x) => `${name}-dark.${x}`).find(has);
  return (
    <figure className={`sx-media not-prose ${small ? 'sx-media-small' : ''}`}>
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
