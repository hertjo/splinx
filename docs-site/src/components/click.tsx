import { Children, type ReactNode } from 'react';
import { AppIcon } from './app-icon';

type Kind = 'button' | 'menu' | 'tab' | 'panel' | 'tool' | 'field' | 'option' | 'key' | 'canvas';

/**
 * One thing to click, choose or press, as the app shows it: its icon (the app's own) and its exact label.
 * `kind` sets the look: `key` is a key cap, `canvas` an action on the canvas (select, drag).
 */
export function Ui({ icon, kind = 'button', children }: { icon?: string; kind?: Kind; children: ReactNode }) {
  return (
    <span className={`sx-ui sx-ui-${kind}`}>
      {icon && <AppIcon name={icon} size={15} />}
      <span>{children}</span>
    </span>
  );
}

/** A click path: every step in order, the app's icons and labels, joined by arrows. */
export function Click({ children }: { children: ReactNode }) {
  const steps = Children.toArray(children).filter((c) => typeof c !== 'string' || c.trim() !== '');
  return (
    <span className="sx-click">
      {steps.map((s, i) => (
        <span key={i} className="sx-click-step">
          {i > 0 && <span className="sx-click-sep" aria-label="then">›</span>}
          {s}
        </span>
      ))}
    </span>
  );
}
