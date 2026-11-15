import type { ReactNode } from 'react';
import { FlaskConical, Hammer, Sigma } from 'lucide-react';

/** An example: what to do (code, steps) and what it gives. Every feature has at least one. */
export function Example({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="sx-example">
      <div className="sx-eyebrow"><FlaskConical size={13} aria-hidden /> Example{title ? <span className="sx-example-title">{title}</span> : null}</div>
      <div className="sx-example-body">{children}</div>
    </section>
  );
}

/**
 * The bottom of a module: how it works underneath, intuition first, then the maths and derivations. Put the
 * `## How it works` heading inside, so it shows in the page's table of contents.
 */
export function HowItWorks({ children }: { children: ReactNode }) {
  return (
    <section className="sx-how">
      <div className="sx-eyebrow"><Sigma size={13} aria-hidden /> For the curious · intuition first, then the maths</div>
      {children}
    </section>
  );
}

/** A page still being written: what it will cover. */
export function Planned({ children }: { children: ReactNode }) {
  return (
    <aside className="sx-planned not-prose">
      <div className="sx-eyebrow"><Hammer size={13} aria-hidden /> Being written · this page will cover</div>
      <div className="sx-planned-body">{children}</div>
    </aside>
  );
}

/** A key or chord, as the app shows it: `<Kbd>⌘Z</Kbd>`. */
export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="sx-kbd">{children}</kbd>;
}
