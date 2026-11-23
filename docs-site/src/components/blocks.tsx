import type { ReactNode } from 'react';

/** An example: what to do (code, steps) and what it gives. Every feature has at least one. */
export function Example({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="sx-example">
      <div className="sx-eyebrow">Example{title ? <span className="sx-example-title">{title}</span> : null}</div>
      <div className="sx-example-body">{children}</div>
    </section>
  );
}

/** A page not yet written: what it will cover. */
export function Planned({ children }: { children: ReactNode }) {
  return (
    <aside className="sx-planned not-prose">
      <div className="sx-eyebrow">Planned</div>
      <div className="sx-planned-body">{children}</div>
    </aside>
  );
}

/** A key or chord, as the app shows it: `<Kbd>⌘Z</Kbd>`. */
export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="sx-kbd">{children}</kbd>;
}

/** A small "Beta" pill beside a heading or a name: the feature works but is still being improved. */
export function Beta({ title = 'Works, but still being improved' }: { title?: string }) {
  return (
    <span className="sx-beta not-prose" title={title}>
      Beta
    </span>
  );
}
