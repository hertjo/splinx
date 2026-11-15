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

// Maths written as code or plain text instead of LaTeX: symbols that only a formula uses, in an inline code span
// or in prose outside $…$ (code blocks are left alone: they are code).
const SYMBOLS = /[ΣΠ∑∏√≤≥≈∂∇∫∞⁻¹²³ᵀ⊤₀₁₂₃ᵢⱼₖαβγδεζηθκλμνξπρσφχψωΓΔΘΛΞΦΨΩ]|\^\{|_\{/;
let plain = 0;
for (const f of files) {
  if (!f.includes('/python/') && !f.includes('/reference/')) continue;
  const text = readFileSync(f, 'utf8').replace(/```[\s\S]*?```/g, '');
  const outside = text.replace(/\$\$[\s\S]+?\$\$|\$[^$\n]+?\$/g, '');
  for (const line of outside.split('\n')) {
    if (line.startsWith('title:') || line.startsWith('description:')) continue;
    const spans = [...line.matchAll(/`([^`\n]+)`/g)].map((m) => m[1]).filter((c) => SYMBOLS.test(c));
    const prose = line.replace(/`[^`\n]*`/g, '');
    if (spans.length || SYMBOLS.test(prose)) {
      plain++;
      if (process.env.SHOW_PLAIN) console.log(`${f}: ${(spans[0] ?? prose).slice(0, 90)}`);
    }
  }
}
console.log(`${plain} line${plain === 1 ? '' : 's'} with maths outside LaTeX (SHOW_PLAIN=1 lists them)`);
process.exit(bad || (process.env.STRICT_PLAIN && plain) ? 1 : 0);
