'use client';
import { useEffect } from 'react';
import { SOUND_EVENT } from './auto-video';

/** 84 → "1:24". */
function clock(s: number): string {
  const m = Math.floor(s / 60);
  return `${m}:${String(Math.floor(s - m * 60)).padStart(2, '0')}`;
}

/** "84", "84.5" or "1:24" → seconds; anything else → null. */
function seconds(v: string | null): number | null {
  const m = v ? /^(?:(\d+):)?(\d+(?:\.\d+)?)$/.exec(v.trim()) : null;
  return m ? Number(m[1] ?? 0) * 60 + Number(m[2]) : null;
}

/** The video inside the figure `id` (the one shown, if it has a light and a dark version). */
function videoOf(id: string): HTMLVideoElement | null {
  const all = Array.from(document.getElementById(id)?.querySelectorAll('video') ?? []);
  return all.find((v) => v.offsetParent !== null) ?? all[0] ?? null;
}

function seek(v: HTMLVideoElement, t: number) {
  if (v.readyState >= 1) v.currentTime = t;
  else v.addEventListener('loadedmetadata', () => (v.currentTime = t), { once: true });
}

/**
 * A chapter list under a long clip (the figure `target`): each time is a button that plays the clip from there, with
 * sound. A page opened with `?t=84` (or `?t=1:24`) starts the clip at that moment, so other pages can link to a
 * moment in the video.
 */
export function Chapters({ target, items }: { target: string; items: [number, string][] }) {
  useEffect(() => {
    const t = seconds(new URLSearchParams(window.location.search).get('t'));
    const v = videoOf(target);
    if (t !== null && v) seek(v, t);
  }, [target]);
  const play = (t: number) => {
    const v = videoOf(target);
    if (!v) return;
    seek(v, t);
    window.dispatchEvent(new CustomEvent(SOUND_EVENT, { detail: v }));
    v.muted = false;
    v.play().catch(() => {});
    const r = v.getBoundingClientRect();
    if (r.top < 0 || r.bottom > window.innerHeight) v.scrollIntoView({ behavior: 'smooth', block: 'center' });
  };
  return (
    <ol className="sx-chapters" aria-label="Chapters">
      {items.map(([t, title], i) => (
        <li key={t}>
          <button type="button" onClick={() => play(t)} aria-label={`Play from ${clock(t)}: ${title}`}>
            <span className="sx-chapter-time">{clock(t)}</span>
            <span className="sx-chapter-num">{String(i + 1).padStart(2, '0')}</span>
            <span className="sx-chapter-title">{title}</span>
          </button>
        </li>
      ))}
    </ol>
  );
}
