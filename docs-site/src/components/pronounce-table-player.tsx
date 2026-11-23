'use client';

import { useEffect, useRef, useState } from 'react';
import { SOUND_EVENT } from './auto-video';

export type PronounceRow = { key: string; term: string; line: string; before: string | null; after: string | null; recorded: boolean };
type Part = 'before' | 'recording' | 'after';

function Glyph({ playing }: { playing: boolean }) {
  return playing ? (
    <svg viewBox="0 0 20 20" width="12" height="12" aria-hidden="true">
      <rect x="5" y="4" width="3.4" height="12" rx="1" fill="currentColor" />
      <rect x="11.6" y="4" width="3.4" height="12" rx="1" fill="currentColor" />
    </svg>
  ) : (
    <svg viewBox="0 0 20 20" width="12" height="12" aria-hidden="true">
      <path d="M6.5 4.6v10.8a.9.9 0 0 0 1.37.77l8.6-5.4a.9.9 0 0 0 0-1.54l-8.6-5.4A.9.9 0 0 0 6.5 4.6z" fill="currentColor" />
    </svg>
  );
}

/**
 * The pronunciation table's player: in each sound cell a small play button (a ring fills as it plays) and, under
 * Before and After, the phonemes the voice reads. One sound element plays one cell at a time.
 */
export function PronounceTablePlayer({ rows, voice }: { rows: PronounceRow[]; voice: string }) {
  const audio = useRef<HTMLAudioElement>(null);
  const ring = useRef<SVGCircleElement | null>(null);
  const [on, setOn] = useState<string | null>(null);
  const [playing, setPlaying] = useState(false);

  useEffect(() => {
    const onOther = (e: Event) => {
      if ((e as CustomEvent).detail !== audio.current) audio.current?.pause();
    };
    window.addEventListener(SOUND_EVENT, onOther);
    return () => window.removeEventListener(SOUND_EVENT, onOther);
  }, []);

  useEffect(() => {
    if (!playing) return;
    let id = 0;
    const tick = () => {
      const a = audio.current;
      if (a && ring.current && a.duration > 0) ring.current.style.strokeDashoffset = String(100 - (a.currentTime / a.duration) * 100);
      id = requestAnimationFrame(tick);
    };
    id = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(id);
  }, [playing, on]);

  const press = (id: string, src: string) => {
    const a = audio.current;
    if (!a) return;
    if (on === id && playing) {
      a.pause();
      return;
    }
    if (!a.src.endsWith(src)) a.src = src;
    else a.currentTime = 0;
    window.dispatchEvent(new CustomEvent(SOUND_EVENT, { detail: a }));
    setOn(id);
    a.play().catch(() => setPlaying(false));
  };

  const cell = (r: PronounceRow, part: Part, label: string, phonemes?: string | null) => {
    const missing = part !== 'before' && !r.recorded;
    if (missing) {
      return (
        <td className="sx-pt-cell sx-pt-missing">
          <span>not recorded yet</span>
        </td>
      );
    }
    const id = `${r.key}/${part}`;
    const live = on === id && playing;
    return (
      <td className="sx-vt-cell sx-pt-cell" data-on={live ? '' : undefined}>
        <button type="button" className="sx-vt-voice" onClick={() => press(id, `/media/pronounce/${id}.m4a`)} aria-label={`${live ? 'Pause' : 'Play'} ${r.term}, ${label}`} aria-pressed={live}>
          <span className="sx-vt-play" aria-hidden="true">
            {live && (
              <svg className="sx-vt-ring" viewBox="0 0 36 36">
                <circle ref={ring} cx="18" cy="18" r="16" pathLength={100} />
              </svg>
            )}
            <Glyph playing={live} />
          </span>
          {phonemes ? <code className="sx-pt-ipa">{phonemes}</code> : <span className="sx-vt-label">{label}</span>}
        </button>
      </td>
    );
  };

  return (
    <div className="sx-vt sx-pt">
      <table className="sx-pt-table">
        <thead>
          <tr>
            <th scope="col">Word</th>
            <th scope="col">Before</th>
            <th scope="col">Recording</th>
            <th scope="col">After</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.key}>
              <th scope="row">
                <span className="sx-pt-term">{r.term}</span>
                <span className="sx-pt-line">“{r.line}”</span>
              </th>
              {cell(r, 'before', 'default', r.before)}
              {cell(r, 'recording', 'the word alone')}
              {cell(r, 'after', 'learned', r.after)}
            </tr>
          ))}
        </tbody>
      </table>
      <p className="sx-vt-rate not-prose">Voice {voice}, sentences at 160 words a minute.</p>
      <audio ref={audio} preload="none" onPlay={() => setPlaying(true)} onPause={() => setPlaying(false)} onEnded={() => setPlaying(false)} />
    </div>
  );
}
