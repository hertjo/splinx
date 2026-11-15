'use client';

import { useEffect, useState } from 'react';
import { SOUND_EVENT } from './auto-video';

type Item = { kind: 'img'; src: string; alt: string } | { kind: 'video'; src: string; poster?: string; alt: string; at: number };

/** Areas whose pictures and clips open large on a click (a tile that links somewhere keeps its link). */
const AREAS = '.sx-media, .sx-fig, .sx-example, .sx-pyexample, .sx-gallery';

/** The visible one of a light/dark pair, else the element itself. */
function shown(el: HTMLElement): HTMLElement {
  return el.offsetParent === null && el.parentElement
    ? ((Array.from(el.parentElement.children).find((c) => c.tagName === el.tagName && (c as HTMLElement).offsetParent !== null) as HTMLElement) ?? el)
    : el;
}

/**
 * Click a figure, screenshot or clip in a page and it opens large in the middle of the window, over a dimmed page;
 * a click anywhere, or Esc, closes it. Mounted once for all docs pages.
 */
export function Lightbox() {
  const [item, setItem] = useState<Item | null>(null);
  useEffect(() => {
    const onClick = (e: MouseEvent) => {
      const t = e.target as HTMLElement | null;
      if (!t || e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey) return;
      if (t.closest('a, button, [role="button"], summary') || !t.closest(AREAS)) return;
      const el = t.closest('img, video') as HTMLElement | null;
      if (!el) return;
      const m = shown(el);
      e.preventDefault();
      if (m instanceof HTMLVideoElement) {
        // the page's videos fall silent: the enlarged one plays with sound, from the same moment
        window.dispatchEvent(new CustomEvent(SOUND_EVENT, { detail: null }));
        setItem({ kind: 'video', src: m.currentSrc || m.src, poster: m.poster || undefined, alt: m.getAttribute('aria-label') ?? '', at: m.currentTime });
      } else if (m instanceof HTMLImageElement) {
        setItem({ kind: 'img', src: m.currentSrc || m.src, alt: m.alt });
      }
    };
    document.addEventListener('click', onClick);
    return () => document.removeEventListener('click', onClick);
  }, []);
  useEffect(() => {
    if (!item) return;
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && setItem(null);
    document.addEventListener('keydown', onKey);
    const overflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => {
      document.removeEventListener('keydown', onKey);
      document.body.style.overflow = overflow;
    };
  }, [item]);
  if (!item) return null;
  return (
    <div className="sx-lightbox" role="dialog" aria-modal="true" aria-label={item.alt || 'Enlarged view'} onClick={() => setItem(null)}>
      {item.kind === 'img' ? (
        // eslint-disable-next-line @next/next/no-img-element
        <img src={item.src} alt={item.alt} />
      ) : (
        <video src={item.src} poster={item.poster} autoPlay loop playsInline controls onClick={(e) => e.stopPropagation()}
          onLoadedMetadata={(e) => { e.currentTarget.currentTime = item.at; }} />
      )}
      <button type="button" className="sx-lightbox-close" aria-label="Close" onClick={() => setItem(null)}>
        <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
          <path d="M3.5 3.5l9 9M12.5 3.5l-9 9" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
        </svg>
      </button>
    </div>
  );
}
