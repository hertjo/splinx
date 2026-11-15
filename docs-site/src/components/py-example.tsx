import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { DynamicCodeBlock } from 'fumadocs-ui/components/dynamic-codeblock';
import { Example } from './blocks';
import { Clip, Shot } from './media';

/**
 * A guide example from `guide-examples/<file>.py`: the script as written (it is run by
 * `scripts/guide_examples.py`, so the page never shows code that does not work) and what it drew.
 */
export function PyExample({ file, title, alt }: { file: string; title?: string; alt?: string }) {
  const code = readFileSync(join(process.cwd(), 'guide-examples', `${file}.py`), 'utf8').trimEnd();
  const media = JSON.parse(readFileSync(join(process.cwd(), 'data', 'guide-examples.json'), 'utf8'))[file]?.media;
  return (
    <Example title={title}>
      <DynamicCodeBlock lang="python" code={code} />
      {media === 'clip' ? <Clip name={`guide/${file}`} /> : <Shot name={`guide/${file}`} small alt={alt ?? title ?? file} />}
    </Example>
  );
}
