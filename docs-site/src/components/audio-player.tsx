'use client';

import { type KeyboardEvent, type PointerEvent, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { SOUND_EVENT } from './auto-video';

/** A bar of the waveform: the peak and the RMS height, each 0 to 1 after the display curve. */
export type Bar = [number, number] | null;
/** A moment on the timeline (`at`) or a span (`from`, `to`), drawn over the waveform with an optional label. */
export type Mark = { at?: number; from?: number; to?: number; label?: string };
export type Variant = {
  src: string;
  label: string;
  /** a short reading shown while the variant is chosen, such as "−16.0 LUFS" */
  meta?: string;
  /** where the variant starts on the shared timeline, in seconds */
  offset: number;
  duration: number;
  bars: Bar[];
  marks?: Mark[];
};

/** m:ss, or s.s under ten seconds of a short clip */
function clock(s: number): string {
  const t = Math.max(0, s);
  const m = Math.floor(t / 60);
  const r = t - m * 60;
  return `${m}:${r < 10 ? '0' : ''}${r.toFixed(1)}`;
}

function Icon({ playing }: { playing: boolean }) {
  return playing ? (
    <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true">
      <rect x="5" y="4" width="3.4" height="12" rx="1.1" fill="currentColor" />
      <rect x="11.6" y="4" width="3.4" height="12" rx="1.1" fill="currentColor" />
    </svg>
  ) : (
    <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true">
      <path d="M6.5 4.6v10.8a.9.9 0 0 0 1.37.77l8.6-5.4a.9.9 0 0 0 0-1.54l-8.6-5.4A.9.9 0 0 0 6.5 4.6z" fill="currentColor" />
    </svg>
  );
}

/** The waveform's bars as an SVG, peaks light and RMS strong, mirrored about the middle (the app's drawing). */
function Wave({ bars, className }: { bars: Bar[]; className: string }) {
  const n = bars.length;
  return (
    <svg className={className} viewBox={`0 0 ${n} 100`} preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <g className="sx-au-peak">
        {bars.map((b, i) =>
          b ? <line key={i} x1={i + 0.5} x2={i + 0.5} y1={50 - Math.max(b[0], 0.012) * 44} y2={50 + Math.max(b[0], 0.012) * 44} vectorEffect="non-scaling-stroke" /> : null,
        )}
      </g>
      <g className="sx-au-rms">
        {bars.map((b, i) =>
          b && b[1] > 0.02 ? <line key={i} x1={i + 0.5} x2={i + 0.5} y1={50 - b[1] * 44} y2={50 + b[1] * 44} vectorEffect="non-scaling-stroke" /> : null,
        )}
      </g>
    </svg>
  );
}

/**
 * A sound example: its waveform with a play button, elapsed and total time, a click on the waveform to seek; with
 * several variants, a switch between them on one shared timeline that keeps the position while it plays. `sync`
 * says how the position carries over: the same time (`time`, minus each variant's `offset`) or the same fraction of
 * each variant (`fraction`, for the same line at different speeds). Only one sound on the page plays at a time.
 */
export function AudioPlayer({
  variants,
  total,
  sync = 'time',
  words,
  label,
}: {
  variants: Variant[];
  total: number;
  sync?: 'time' | 'fraction';
  words?: [string, number, number][];
  label: string;
}) {
  const refs = useRef<(HTMLAudioElement | null)[]>([]);
  const wave = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [pos, setPos] = useState(0); // the position in the active variant, seconds
  const posRef = useRef(0);
  const activeRef = useRef(0);
  const v = variants[active];
  const many = variants.length > 1;

  const setPosition = useCallback((p: number) => {
    posRef.current = p;
    setPos(p);
  }, []);

  // follow the sound while it plays, every frame
  useEffect(() => {
    if (!playing) return;
    let id = 0;
    const tick = () => {
      const el = refs.current[activeRef.current];
      if (el) setPosition(el.currentTime);
      id = requestAnimationFrame(tick);
    };
    id = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(id);
  }, [playing, setPosition]);

  // another sound on the page started (a player, the voice table, a video's sound): stop this one
  useEffect(() => {
    const onOther = (e: Event) => {
      const who = (e as CustomEvent).detail;
      if (!refs.current.includes(who)) {
        refs.current.forEach((a) => a?.pause());
        setPlaying(false);
      }
    };
    window.addEventListener(SOUND_EVENT, onOther);
    return () => window.removeEventListener(SOUND_EVENT, onOther);
  }, []);

  const start = useCallback(
    (i: number, at: number) => {
      const el = refs.current[i];
      if (!el) return;
      // the other variants load too once one plays, so a switch is heard at once
      refs.current.forEach((a) => {
        if (a && a.preload !== 'auto') a.preload = 'auto';
      });
      window.dispatchEvent(new CustomEvent(SOUND_EVENT, { detail: el }));
      const go = () => {
        try {
          el.currentTime = Math.min(Math.max(at, 0), Math.max(variants[i].duration - 0.02, 0));
        } catch {
          /* not seekable yet */
        }
        el.play().then(() => setPlaying(true)).catch(() => setPlaying(false));
      };
      if (el.readyState >= 1) go();
      else {
        el.addEventListener('loadedmetadata', go, { once: true });
        el.load();
        // iOS starts loading only inside the gesture: ask to play now, the seek follows with the metadata
        el.play().then(() => setPlaying(true)).catch(() => {});
      }
    },
    [variants],
  );

  const toggle = () => {
    const el = refs.current[active];
    if (!el) return;
    if (playing) {
      el.pause();
      setPlaying(false);
    } else start(active, posRef.current >= v.duration - 0.05 ? 0 : posRef.current);
  };

  /** the position in variant `j` that matches position `p` of variant `i` */
  const carry = (i: number, j: number, p: number) => {
    const a = variants[i];
    const b = variants[j];
    const q = sync === 'fraction' ? (p / a.duration) * b.duration : p + a.offset - b.offset;
    return Math.min(Math.max(q, 0), b.duration);
  };

  const choose = (j: number) => {
    if (j === active) return;
    const p = carry(active, j, posRef.current);
    const was = playing;
    refs.current[active]?.pause();
    activeRef.current = j;
    setActive(j);
    setPosition(p);
    if (was) start(j, p);
  };

  /** a point on the shared timeline (seconds) as a position in the active variant */
  const toVariant = (t: number) => Math.min(Math.max(t - v.offset, 0), v.duration);

  const seekTo = (p: number, play: boolean) => {
    setPosition(p);
    const el = refs.current[active];
    if (play || playing) start(active, p);
    else if (el && el.readyState >= 1) el.currentTime = p;
  };

  const onPointer = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    const box = wave.current?.getBoundingClientRect();
    if (!box) return;
    const f = Math.min(Math.max((e.clientX - box.left) / box.width, 0), 1);
    seekTo(toVariant(f * total), true);
  };

  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.shiftKey ? 2 : 0.5;
    let p: number | null = null;
    if (e.key === 'ArrowRight' || e.key === 'ArrowUp') p = posRef.current + step;
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') p = posRef.current - step;
    else if (e.key === 'Home') p = 0;
    else if (e.key === 'End') p = v.duration;
    else if (e.key === ' ' || e.key === 'Enter') {
      e.preventDefault();
      toggle();
      return;
    }
    if (p === null) return;
    e.preventDefault();
    seekTo(Math.min(Math.max(p, 0), v.duration), false);
  };

  const onTabsKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const j = (active + d + variants.length) % variants.length;
    choose(j);
    (e.currentTarget.querySelectorAll('button')[j] as HTMLButtonElement | undefined)?.focus();
  };

  // the played part on the shared axis, in percent
  const at = v.offset + pos;
  const played = total > 0 ? Math.min(100, (at / total) * 100) : 0;
  const waves = useMemo(
    () =>
      variants.map((x, i) => (
        <div key={i} className="sx-au-layer" data-on={i === active ? '' : undefined}>
          <Wave bars={x.bars} className="sx-au-base" />
        </div>
      )),
    [variants, active],
  );
  const progress = useMemo(() => <Wave bars={v.bars} className="sx-au-played" />, [v]);
  const word = words ? words.findIndex(([, a, b]) => pos >= a - 0.02 && pos < b + 0.06) : -1;
  const pct = (t: number) => `${(t / total) * 100}%`;

  return (
    <div className="sx-au-frame" data-playing={playing ? '' : undefined} data-labels={variants.some((x) => x.marks?.some((m) => m.label)) ? '' : undefined}>
      {many && (
        <div className="sx-au-head">
          <div className="sx-au-tabs" role="radiogroup" aria-label={`Versions of ${label}`} onKeyDown={onTabsKey}>
            {variants.map((x, i) => (
              <button
                key={x.src}
                type="button"
                role="radio"
                aria-checked={i === active}
                tabIndex={i === active ? 0 : -1}
                className="sx-au-tab"
                onClick={() => choose(i)}
              >
                {x.label}
              </button>
            ))}
          </div>
          {variants.some((x) => x.meta) && <span className="sx-au-meta">{v.meta}</span>}
        </div>
      )}
      <div className="sx-au-row">
        <button
          type="button"
          className="sx-au-play"
          data-waiting={waiting && playing ? '' : undefined}
          aria-label={`${playing ? 'Pause' : 'Play'} ${many ? `${v.label}: ` : ''}${label}`}
          onClick={toggle}
        >
          <Icon playing={playing} />
        </button>
        <div className="sx-au-track">
          <div
            ref={wave}
            className="sx-au-wave"
            role="slider"
            tabIndex={0}
            aria-label={`Position in ${label}`}
            aria-valuemin={0}
            aria-valuemax={Math.round(v.duration * 10) / 10}
            aria-valuenow={Math.round(pos * 10) / 10}
            aria-valuetext={`${clock(pos)} of ${clock(v.duration)}`}
            onPointerDown={onPointer}
            onKeyDown={onKey}
            style={{ ['--bars' as string]: v.bars.length }}
          >
            {(v.marks ?? []).map((m, i) =>
              m.from !== undefined && m.to !== undefined ? (
                <span key={i} className="sx-au-span" style={{ left: pct(m.from), width: pct(m.to - m.from) }}>
                  {m.label && <span className="sx-au-mark-label">{m.label}</span>}
                </span>
              ) : (
                <span key={i} className="sx-au-mark" style={{ left: pct(m.at ?? 0) }}>
                  {m.label && <span className="sx-au-mark-label">{m.label}</span>}
                </span>
              ),
            )}
            {waves}
            <div className="sx-au-progress" style={{ clipPath: `inset(0 ${100 - played}% 0 0)` }}>
              {progress}
            </div>
            <span className="sx-au-head-line" style={{ left: `${played}%` }} data-on={pos > 0 || playing ? '' : undefined} />
            {words && (
              <div className="sx-au-ticks" aria-hidden="true">
                {words.map(([, a], i) => (
                  <span key={i} style={{ left: pct(a + v.offset) }} data-on={i === word ? '' : undefined} />
                ))}
              </div>
            )}
          </div>
          <div className="sx-au-times" aria-hidden="true">
            <span>{clock(pos)}</span>
            <span>{clock(v.duration)}</span>
          </div>
        </div>
      </div>
      {words && (
        <p className="sx-au-words">
          {words.map(([w, a], i) => (
            <span key={i}>
              <button
                type="button"
                className="sx-au-word"
                data-state={i === word ? 'now' : a < pos ? 'said' : undefined}
                onClick={() => seekTo(a, true)}
                aria-label={`Play from “${w}”`}
              >
                {w}
              </button>{' '}
            </span>
          ))}
        </p>
      )}
      {variants.map((x, i) => (
        <audio
          key={x.src}
          ref={(el) => {
            refs.current[i] = el;
          }}
          src={x.src}
          preload="none"
          onEnded={() => {
            if (i !== activeRef.current) return;
            setPlaying(false);
            setPosition(variants[i].duration);
          }}
          onPause={() => {
            if (i === activeRef.current) setPlaying(false);
          }}
          onWaiting={() => setWaiting(true)}
          onPlaying={() => setWaiting(false)}
          onCanPlay={() => setWaiting(false)}
        />
      ))}
    </div>
  );
}
