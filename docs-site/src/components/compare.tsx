'use client';
import { useCallback, useRef, useState } from 'react';

type Side = 'blender' | 'splinx';

const LOGOS: Record<Side, { src: string; alt: string }> = {
  blender: { src: '/logos/blender-logo.png', alt: 'Blender' },
  splinx: { src: '/splinx-mark.png', alt: 'Splinx' },
};

/**
 * Two aligned pictures of the same size, one over the other, with a vertical divider to drag between them: the left
 * picture shows left of the divider, the right one right of it. The divider is a slider (pointer, touch, or the arrow
 * keys when focused; Home and End jump to the ends) that starts at the middle. `right` may offer more than one picture
 * (`{label: name}`), chosen with a segmented toggle above. Pictures are `/media/<name>.webp`; each half carries a small
 * logo in its top corner (`leftLabel`, `rightLabel`: "blender" or "splinx").
 */
export function Compare({
  left,
  right,
  leftLabel = 'blender',
  rightLabel = 'splinx',
  alt,
  caption,
}: {
  left: string;
  right: string | Record<string, string>;
  leftLabel?: Side;
  rightLabel?: Side;
  alt: string;
  caption?: string;
}) {
  const choices = typeof right === 'string' ? { '': right } : right;
  const names = Object.keys(choices);
  const [choice, setChoice] = useState(names[0]);
  const [pos, setPos] = useState(50);
  const frame = useRef<HTMLDivElement>(null);
  const drag = useRef(false);

  const at = useCallback((clientX: number) => {
    const r = frame.current?.getBoundingClientRect();
    if (!r || r.width === 0) return;
    setPos(Math.min(100, Math.max(0, ((clientX - r.left) / r.width) * 100)));
  }, []);

  const onKey = (e: React.KeyboardEvent) => {
    const step = e.shiftKey ? 10 : 2;
    const next = {
      ArrowLeft: pos - step,
      ArrowRight: pos + step,
      Home: 0,
      End: 100,
    }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    setPos(Math.min(100, Math.max(0, next)));
  };

  const logo = (side: Side, corner: 'left' | 'right') => (
    // eslint-disable-next-line @next/next/no-img-element
    <img
      src={LOGOS[side].src}
      alt={LOGOS[side].alt}
      style={{
        position: 'absolute',
        top: 10,
        [corner]: 10,
        width: 26,
        height: 26,
        objectFit: 'contain',
        borderRadius: 6,
        background: 'rgba(255,255,255,0.88)',
        padding: 3,
        boxShadow: '0 1px 3px rgba(22,20,60,0.25)',
        pointerEvents: 'none',
      }}
    />
  );

  return (
    <figure className="sx-fig not-prose" style={{ margin: '1.5rem 0' }}>
      {names.length > 1 && (
        <div
          role="group"
          aria-label="Splinx picture"
          style={{
            display: 'flex',
            justifyContent: 'flex-end',
            marginBottom: 8,
          }}
        >
          <div
            style={{
              display: 'inline-flex',
              border: '1px solid var(--sx-line)',
              borderRadius: 999,
              padding: 2,
              background: 'var(--sx-card)',
            }}
          >
            {names.map((n) => (
              <button
                key={n}
                type="button"
                aria-pressed={n === choice}
                onClick={() => setChoice(n)}
                style={{
                  border: 0,
                  borderRadius: 999,
                  padding: '3px 12px',
                  fontSize: 13,
                  cursor: 'pointer',
                  color: n === choice ? '#ffffff' : 'var(--sx-dim)',
                  background: n === choice ? 'var(--sx-accent)' : 'transparent',
                }}
              >
                {n}
              </button>
            ))}
          </div>
        </div>
      )}
      <div className="sx-fig-frame">
        <div
          ref={frame}
          style={{
            position: 'relative',
            overflow: 'hidden',
            borderRadius: 4,
            userSelect: 'none',
            touchAction: 'pan-y',
            cursor: 'ew-resize',
          }}
          onPointerDown={(e) => {
            drag.current = true;
            (e.target as Element).setPointerCapture?.(e.pointerId);
            at(e.clientX);
          }}
          onPointerMove={(e) => drag.current && at(e.clientX)}
          onPointerUp={() => (drag.current = false)}
          onPointerCancel={() => (drag.current = false)}
        >
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img src={`/media/${choices[choice]}.webp`} alt={alt} draggable={false} style={{ display: 'block', width: '100%', height: 'auto' }} />
          <div
            style={{
              position: 'absolute',
              inset: 0,
              clipPath: `inset(0 ${100 - pos}% 0 0)`,
            }}
          >
            {/* eslint-disable-next-line @next/next/no-img-element */}
            <img src={`/media/${left}.webp`} alt="" draggable={false} style={{ display: 'block', width: '100%', height: 'auto' }} />
            {logo(leftLabel, 'left')}
          </div>
          <div
            style={{
              position: 'absolute',
              inset: 0,
              clipPath: `inset(0 0 0 ${pos}%)`,
              pointerEvents: 'none',
            }}
          >
            {logo(rightLabel, 'right')}
          </div>
          <div
            role="slider"
            tabIndex={0}
            aria-label={`${LOGOS[leftLabel].alt} on the left, ${LOGOS[rightLabel].alt} on the right`}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(pos)}
            aria-valuetext={`${Math.round(pos)} % ${LOGOS[leftLabel].alt}`}
            onKeyDown={onKey}
            style={{
              position: 'absolute',
              top: 0,
              bottom: 0,
              left: `${pos}%`,
              width: 0,
              outline: 'none',
            }}
          >
            <div
              style={{
                position: 'absolute',
                top: 0,
                bottom: 0,
                left: -1,
                width: 2,
                background: '#ffffff',
                boxShadow: '0 0 4px rgba(22,20,60,0.45)',
              }}
            />
            <div
              style={{
                position: 'absolute',
                top: '50%',
                left: -17,
                width: 34,
                height: 34,
                marginTop: -17,
                borderRadius: 999,
                background: 'var(--sx-accent)',
                border: '2px solid #ffffff',
                boxShadow: '0 2px 6px rgba(22,20,60,0.35)',
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
              }}
            >
              <svg
                viewBox="0 0 20 20"
                width="18"
                height="18"
                aria-hidden="true"
                fill="none"
                stroke="#ffffff"
                strokeWidth="2"
                strokeLinecap="round"
                strokeLinejoin="round"
              >
                <path d="M7.5 5.5 3 10l4.5 4.5M12.5 5.5 17 10l-4.5 4.5" />
              </svg>
            </div>
          </div>
        </div>
      </div>
      {caption && <figcaption>{caption}</figcaption>}
    </figure>
  );
}
