import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { AutoVideo } from './auto-video';
import { hasSound } from './media';

/**
 * A figure for an explanation (used inside `<Background>`): the picture or looping animation a guide example
 * renders, without its code, numbered and captioned. `side` floats a small figure beside the text on wide screens.
 */
export function Figure({ file, caption, alt, side = false }: { file: string; caption: string; alt?: string; side?: boolean }) {
  const media = JSON.parse(readFileSync(join(process.cwd(), 'data', 'guide-examples.json'), 'utf8'))[file]?.media;
  const src = `/media/guide/${file}`;
  return (
    <figure className={`sx-fig not-prose${side ? ' sx-fig-side' : ''}`}>
      <div className="sx-fig-frame">
        {media === 'clip' ? (
          <AutoVideo src={`${src}.mp4`} label={alt ?? caption} sound={hasSound(`guide/${file}.mp4`)} />
        ) : (
          // eslint-disable-next-line @next/next/no-img-element
          <img src={`${src}.webp`} alt={alt ?? caption} loading="lazy" />
        )}
      </div>
      <figcaption>{caption}</figcaption>
    </figure>
  );
}
