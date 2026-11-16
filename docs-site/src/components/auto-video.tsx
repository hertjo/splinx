'use client';
import { useEffect, useRef, useState } from 'react';

/** Unmuting one video sends this; every other video mutes itself, so only one plays sound at a time. */
export const SOUND_EVENT = 'sx-sound';

/** The browser's own hints that a loaded video has an audio track (none of them is standard everywhere). */
function heardAudio(v: HTMLVideoElement): boolean {
  const m = v as HTMLVideoElement & { mozHasAudio?: boolean; webkitAudioDecodedByteCount?: number; audioTracks?: { length: number } };
  return Boolean(m.mozHasAudio || (m.webkitAudioDecodedByteCount ?? 0) > 0 || (m.audioTracks?.length ?? 0) > 0);
}

function Speaker({ off }: { off: boolean }) {
  return (
    <svg viewBox="0 0 20 20" width="16" height="16" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
      <path d="M3.5 7.75h2.6L10 4.5v11L6.1 12.25H3.5z" fill="currentColor" stroke="none" />
      {off ? (
        <path d="M13.25 7.75l4 4.5M17.25 7.75l-4 4.5" />
      ) : (
        <>
          <path d="M13 7.4a3.6 3.6 0 0 1 0 5.2" />
          <path d="M15.4 5.2a6.7 6.7 0 0 1 0 9.6" />
        </>
      )}
    </svg>
  );
}

/**
 * A looping video that plays only while it is on screen (and not when the reader prefers less motion). It starts
 * muted, as browsers require for autoplay; when the file has sound (`sound`, known at build time; left out, the
 * browser is asked once the video has loaded) a small button at its bottom right unmutes it.
 */
export function AutoVideo({ src, poster, label, className, sound }: { src: string; poster?: string; label: string; className?: string; sound?: boolean }) {
  const ref = useRef<HTMLVideoElement>(null);
  const [audible, setAudible] = useState(sound === true);
  const [muted, setMuted] = useState(true);
  useEffect(() => {
    const v = ref.current;
    if (!v) return;
    const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const io = new IntersectionObserver(([e]) => {
      if (e.isIntersecting && !still) v.play().catch(() => {});
      else v.pause();
    }, { threshold: 0.35 });
    io.observe(v);
    const onVolume = () => setMuted(v.muted);
    const onOther = (e: Event) => {
      if ((e as CustomEvent).detail !== v) v.muted = true;
    };
    const onData = () => {
      if (sound === undefined && heardAudio(v)) setAudible(true);
    };
    v.addEventListener('volumechange', onVolume);
    v.addEventListener('loadeddata', onData);
    window.addEventListener(SOUND_EVENT, onOther);
    return () => {
      io.disconnect();
      v.removeEventListener('volumechange', onVolume);
      v.removeEventListener('loadeddata', onData);
      window.removeEventListener(SOUND_EVENT, onOther);
    };
  }, [sound]);
  const toggle = () => {
    const v = ref.current;
    if (!v) return;
    if (v.muted) {
      window.dispatchEvent(new CustomEvent(SOUND_EVENT, { detail: v }));
      v.muted = false;
      if (v.paused) v.play().catch(() => {});
    } else {
      v.muted = true;
    }
  };
  return (
    <span className={`sx-video ${className ?? ''}`}>
      <video ref={ref} src={src} poster={poster} muted loop playsInline preload="none" aria-label={label} />
      {audible && (
        <button type="button" className="sx-sound" data-on={muted ? undefined : ''} aria-label={muted ? 'Unmute' : 'Mute'} onClick={toggle}>
          <Speaker off={muted} />
        </button>
      )}
    </span>
  );
}
