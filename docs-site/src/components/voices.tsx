import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import katex from 'katex';
import { type VoiceCell, type VoiceLine, type VoiceRow, VoiceTablePlayer } from './voice-table-player';

/** `data/voices.json`, written with the samples by `scripts/audio_examples.py --voices`. */
type Data = { rate: number; lines: Record<string, string>; voices: string[] };

const NAMES: Record<string, string> = { explains: 'Explains', asks: 'Asks a question', formula: 'Reads a formula' };
/** How each sample line is shown: as written, its maths typeset. */
const SHOWN: Record<string, string> = {
  formula: 'The decay law is $\\frac{dN}{dt} = -\\lambda N$, with $\\lambda$ the decay constant.',
};

/** Text with `$…$` maths typeset by KaTeX. */
function Typeset({ text }: { text: string }) {
  const parts = text.split(/(\$[^$]+\$)/);
  return (
    <>
      {parts.map((p, i) =>
        p.startsWith('$') ? (
          // eslint-disable-next-line react/no-danger
          <span key={i} dangerouslySetInnerHTML={{ __html: katex.renderToString(p.slice(1, -1), { throwOnError: true }) }} />
        ) : (
          <span key={i}>{p}</span>
        ),
      )}
    </>
  );
}

/**
 * Every English voice of the neural engine in a table, American and British, female and male side by side, each with
 * a short description and a button that plays a sample. A choice at the top picks the sample line all voices read
 * (`public/media/voices/<line>/<voice>.m4a`, all at one rate and evened out to one loudness). `labels` describes each
 * voice; `badges` adds notes such as "default".
 */
export function VoiceTable({ labels, badges = {} }: { labels: Record<string, string>; badges?: Record<string, string[]> }) {
  const data = JSON.parse(readFileSync(join(process.cwd(), 'data', 'voices.json'), 'utf8')) as Data;
  const lines: VoiceLine[] = Object.entries(data.lines).map(([key, text]) => ({
    key,
    name: NAMES[key] ?? key,
    text: <Typeset text={SHOWN[key] ?? text} />,
  }));
  const cell = (id: string): VoiceCell => ({ id, label: labels[id] ?? '', badges: badges[id] ?? [] });
  const rows: VoiceRow[] = [];
  for (const [prefix, group] of [
    ['a', 'American English'],
    ['b', 'British English'],
  ]) {
    const female = data.voices.filter((v) => v.startsWith(`${prefix}f_`));
    const male = data.voices.filter((v) => v.startsWith(`${prefix}m_`));
    // the marked voices first, then by name
    const order = (list: string[]) => [...list].sort((x, y) => (badges[y]?.length ?? 0) - (badges[x]?.length ?? 0) || x.localeCompare(y));
    const [f, m] = [order(female), order(male)];
    rows.push({ group });
    for (let i = 0; i < Math.max(f.length, m.length); i++) rows.push({ female: f[i] ? cell(f[i]) : undefined, male: m[i] ? cell(m[i]) : undefined });
  }
  return <VoiceTablePlayer rows={rows} lines={lines} rate={data.rate} />;
}
