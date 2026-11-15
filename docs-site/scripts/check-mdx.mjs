// Compile every page's MDX (with the site's maths plugins) to catch syntax errors without a full build.
// node scripts/check-mdx.mjs [dir]
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { compile } from '@mdx-js/mdx';
import remarkMath from 'remark-math';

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
  const src = readFileSync(f, 'utf8').replace(/^---[\s\S]*?---\n/, '');
  try {
    await compile(src, { remarkPlugins: [remarkMath] });
  } catch (e) {
    bad++;
    console.log(`${f}: ${String(e.message).split('\n')[0]}`);
  }
}
console.log(`${bad} page${bad === 1 ? '' : 's'} with MDX errors, of ${files.length}`);
process.exit(bad ? 1 : 0);
