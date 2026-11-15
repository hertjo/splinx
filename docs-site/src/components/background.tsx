'use client';

import { type ReactNode, useEffect, useRef, useState } from 'react';

/**
 * The methods and maths behind a page, in a box that starts closed. Put the `## Background` heading just before
 * it, so the table of contents lists it; following a link to any heading inside opens the box.
 */
export function Background({ children }: { children: ReactNode }) {
  const box = useRef<HTMLDetailsElement>(null);
  const [topics, setTopics] = useState<string[]>([]);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    // a heading's own text is its anchor link; the copy-link button next to it carries a hidden label
    const title = (h: Element) => (h.querySelector(':scope > a') ?? h).textContent?.trim() ?? '';
    setTopics([...el.querySelectorAll('.sx-bg-body > h3')].map(title).filter(Boolean));
    const openFor = () => {
      const id = decodeURIComponent(window.location.hash.slice(1));
      if (!id) return;
      const target = document.getElementById(id);
      if (!target) return;
      const own = id === 'background' || el.contains(target);
      if (own && !el.open) {
        el.open = true;
        requestAnimationFrame(() => target.scrollIntoView());
      }
    };
    openFor();
    window.addEventListener('hashchange', openFor);
    // links in the table of contents may only push the hash; catch clicks on them too
    const onClick = (e: MouseEvent) => {
      const a = (e.target as HTMLElement | null)?.closest('a[href^="#"]');
      if (a) setTimeout(openFor, 0);
    };
    document.addEventListener('click', onClick);
    return () => {
      window.removeEventListener('hashchange', openFor);
      document.removeEventListener('click', onClick);
    };
  }, []);
  return (
    <details ref={box} className="sx-bg">
      <summary className="sx-bg-summary">
        <span className="sx-bg-head">
          <span className="sx-bg-label">Methods and derivations</span>
          {topics.length > 0 ? <span className="sx-bg-topics">{topics.join(' · ')}</span> : null}
        </span>
        <span className="sx-bg-toggle" aria-hidden="true" />
      </summary>
      <div className="sx-bg-body">{children}</div>
    </details>
  );
}
