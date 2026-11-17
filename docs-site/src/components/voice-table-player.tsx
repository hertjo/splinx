'use client';

import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from 'react';
import { SOUND_EVENT } from './auto-video';

export type VoiceRow = { female?: VoiceCell; male?: VoiceCell } | { group: string };
export type VoiceCell = { id: string; label: string; badges: string[] };
export type VoiceLine = { key: string; name: string; text: ReactNode };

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
 * The voice table's player: a choice of sample line at the top, and in each cell a voice with a small play button.
 * One sound element plays the chosen line in the chosen voice; the cell that plays shows a ring filling as it goes.
 */
export function VoiceTablePlayer({ rows, lines, rate }: { rows: VoiceRow[]; lines: VoiceLine[]; rate: number }) {
  const audio = useRef<HTMLAudioElement>(null);
  const ring = useRef<SVGCircleElement | null>(null);
  const [line, setLine] = useState(0);
  const [voice, setVoice] = useState<string | null>(null);
  const [playing, setPlaying] = useState(false);

  // another sound on the page started: stop
  useEffect(() => {
    const onOther = (e: Event) => {
      if ((e as CustomEvent).detail !== audio.current) {
        audio.current?.pause();
      }
    };
    window.addEventListener(SOUND_EVENT, onOther);
    return () => window.removeEventListener(SOUND_EVENT, onOther);
  }, []);

  // the ring of the playing cell follows the sound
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
  }, [playing, voice]);

  const play = (id: string, l: number) => {
    const a = audio.current;
    if (!a) return;
    const src = `/media/voices/${lines[l].key}/${id}.m4a`;
    if (!a.src.endsWith(src)) a.src = src;
    else a.currentTime = 0;
    window.dispatchEvent(new CustomEvent(SOUND_EVENT, { detail: a }));
    setVoice(id);
    a.play().catch(() => setPlaying(false));
  };

  const press = (id: string) => {
    const a = audio.current;
    if (a && voice === id && playing) a.pause();
    else play(id, line);
  };

  const pick = (l: number) => {
    setLine(l);
    if (voice && playing) play(voice, l);
  };

  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const j = (line + d + lines.length) % lines.length;
    pick(j);
    (e.currentTarget.querySelectorAll('button')[j] as HTMLButtonElement | undefined)?.focus();
  };

  const cell = (c?: VoiceCell) => {
    if (!c) return <td className="sx-vt-empty" />;
    const on = voice === c.id && playing;
    return (
      <td className="sx-vt-cell" data-on={on ? '' : undefined}>
        <button type="button" className="sx-vt-voice" onClick={() => press(c.id)} aria-label={`${on ? 'Pause' : 'Play'} ${c.id}, ${c.label}`} aria-pressed={on}>
          <span className="sx-vt-play" aria-hidden="true">
            {on && (
              <svg className="sx-vt-ring" viewBox="0 0 36 36">
                <circle ref={ring} cx="18" cy="18" r="16" pathLength={100} />
              </svg>
            )}
            <Glyph playing={on} />
          </span>
          <span className="sx-vt-text">
            <span className="sx-vt-id">
              <code>{c.id}</code>
              {c.badges.map((b) => (
                <span key={b} className="sx-vt-badge">
                  {b}
                </span>
              ))}
            </span>
            <span className="sx-vt-label">{c.label}</span>
          </span>
        </button>
      </td>
    );
  };

  return (
    <div className="sx-vt">
      <div className="sx-vt-top not-prose">
        <div className="sx-au-tabs" role="radiogroup" aria-label="Sample line" onKeyDown={onKey}>
          {lines.map((l, i) => (
            <button key={l.key} type="button" role="radio" aria-checked={i === line} tabIndex={i === line ? 0 : -1} className="sx-au-tab" onClick={() => pick(i)}>
              {l.name}
            </button>
          ))}
        </div>
        <span className="sx-vt-rate">{rate} words a minute</span>
      </div>
      <p className="sx-vt-line not-prose">“{lines[line].text}”</p>
      <table className="sx-vt-table">
        <thead>
          <tr>
            <th scope="col">Female</th>
            <th scope="col">Male</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r, i) =>
            'group' in r ? (
              <tr key={i} className="sx-vt-group">
                <th colSpan={2} scope="colgroup">
                  {r.group}
                </th>
              </tr>
            ) : (
              <tr key={i}>
                {cell(r.female)}
                {cell(r.male)}
              </tr>
            ),
          )}
        </tbody>
      </table>
      <audio
        ref={audio}
        preload="none"
        onPlay={() => setPlaying(true)}
        onPause={() => setPlaying(false)}
        onEnded={() => setPlaying(false)}
      />
    </div>
  );
}
