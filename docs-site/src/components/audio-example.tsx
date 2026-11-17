import { readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import type { ReactNode } from 'react';
import { AudioPlayer, type Bar, type Mark, type Variant } from './audio-player';

/** One file's summary in `data/audio-peaks.json` (written by `scripts/audio_peaks.py`): in 1/10000 of full scale. */
type Peaks = { duration: number; peaks: number[]; rms: number[]; words?: [string, number, number][] };

/** How many bars a waveform has across the player, whatever the length of the sound. */
const BARS = 150;

let cache: { mtime: number; data: Record<string, Peaks> } | null = null;
function peaks(name: string): Peaks {
  // read again whenever the file changes, so new waveforms show up without restarting the server
  const file = join(process.cwd(), 'data', 'audio-peaks.json');
  const mtime = statSync(file).mtimeMs;
  if (!cache || cache.mtime !== mtime) cache = { mtime, data: JSON.parse(readFileSync(file, 'utf8')) as Record<string, Peaks> };
  const data = cache.data;
  const p = data[name];
  if (!p) throw new Error(`no waveform for public/media/audio/${name}: run scripts/audio_peaks.py`);
  return p;
}

/**
 * The bars of one sound placed on a timeline of `total` seconds from `offset`: in each bar the largest peak and the
 * RMS of the buckets under it, scaled by `top` (the loudest peak of the example) with the app's display curve,
 * (|a|/P)^0.6, so loud and quiet passages both read.
 */
function bars(p: Peaks, offset: number, total: number, top: number): Bar[] {
  const n = p.peaks.length;
  const perSecond = n / p.duration;
  const curve = (a: number) => Math.min(a / top, 1) ** 0.6;
  return Array.from({ length: BARS }, (_, i) => {
    const t0 = (i / BARS) * total - offset;
    const t1 = ((i + 1) / BARS) * total - offset;
    if (t1 <= 0 || t0 >= p.duration) return null;
    const a = Math.max(0, Math.floor(t0 * perSecond));
    const b = Math.min(n, Math.max(a + 1, Math.ceil(t1 * perSecond)));
    let pk = 0;
    let sq = 0;
    for (let k = a; k < b; k++) {
      pk = Math.max(pk, p.peaks[k]);
      sq += p.rms[k] * p.rms[k];
    }
    return [Math.round(curve(pk) * 1000) / 1000, Math.round(curve(Math.sqrt(sq / (b - a))) * 1000) / 1000];
  });
}

type VariantProps = { src: string; label: string; meta?: string; offset?: number; marks?: Mark[] };

function build(list: VariantProps[]) {
  const data = list.map((v) => peaks(v.src));
  const total = Math.max(...list.map((v, i) => (v.offset ?? 0) + data[i].duration));
  const top = Math.max(...data.map((d) => Math.max(...d.peaks)), 1);
  const variants: Variant[] = list.map((v, i) => ({
    src: `/media/audio/${v.src}.m4a`,
    label: v.label,
    meta: v.meta,
    offset: v.offset ?? 0,
    duration: data[i].duration,
    bars: bars(data[i], v.offset ?? 0, total, top),
    marks: v.marks,
  }));
  return { variants, total, words: data[0].words };
}

function Caption({ caption, children }: { caption?: string; children?: ReactNode }) {
  if (!caption && !children) return null;
  return <figcaption>{caption ?? children}</figcaption>;
}

/**
 * A sound example in a page: the waveform of `public/media/audio/<src>.m4a` with a play button, numbered and
 * captioned like a figure ("Audio 1."). The caption is `caption`, or the element's children when it holds maths.
 * `words` shows the line's words under the waveform, lit as they are spoken (from `<src>.words.json`).
 */
export function AudioExample({ src, caption, label, words = false, marks, children }: { src: string; caption?: string; label?: string; words?: boolean; marks?: Mark[]; children?: ReactNode }) {
  const { variants, total, words: times } = build([{ src, label: label ?? 'the example', marks }]);
  return (
    <figure className="sx-au not-prose">
      <AudioPlayer variants={variants} total={total} words={words ? times : undefined} label={label ?? caption ?? src} />
      <Caption caption={caption}>{children}</Caption>
    </figure>
  );
}

/**
 * Two or more versions of one sound to compare (before and after, three strengths…): one play button and one
 * timeline; switching version while it plays keeps the position, so the difference is heard at once. Each variant
 * is `{src, label, meta?, offset?, marks?}`; `sync="fraction"` carries the position by fraction instead of time.
 */
export function AudioCompare({ variants, caption, label, sync = 'time', children }: { variants: VariantProps[]; caption?: string; label?: string; sync?: 'time' | 'fraction'; children?: ReactNode }) {
  const built = build(variants);
  return (
    <figure className="sx-au not-prose">
      <AudioPlayer variants={built.variants} total={built.total} sync={sync} label={label ?? 'the comparison'} />
      <Caption caption={caption}>{children}</Caption>
    </figure>
  );
}
