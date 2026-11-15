// Every formula in the pages ($…$ and $$…$$ outside code) must typeset: KaTeX with throwOnError, as the site does.
// node scripts/check-math.mjs [dir]   (default content/docs)
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import katex from 'katex';

const root = process.argv[2] ?? 'content/docs';
const files = [];
(function walk(d) {
  for (const f of readdirSync(d)) {
    const p = join(d, f);
    if (statSync(p).isDirectory()) walk(p);
    else if (p.endsWith('.mdx')) files.push(p);
  }
})(root);

let bad = 0;
for (const f of files) {
  // drop fenced and inline code, where a dollar is just a dollar
  const text = readFileSync(f, 'utf8').replace(/```[\s\S]*?```/g, '').replace(/`[^`\n]*`/g, '');
  for (const m of text.matchAll(/\$\$([\s\S]+?)\$\$|\$([^$\n]+?)\$/g)) {
    const tex = m[1] ?? m[2];
    try {
      katex.renderToString(tex, { throwOnError: true, strict: 'error', displayMode: !!m[1] });
    } catch (e) {
      bad++;
      console.log(`${f}: ${String(e.message).split('\n')[0]}  in  ${tex.slice(0, 80)}`);
    }
  }
}
console.log(`${bad} formula${bad === 1 ? '' : 's'} that do not typeset, in ${files.length} pages`);
process.exit(bad ? 1 : 0);
