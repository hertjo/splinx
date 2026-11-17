import { source } from '@/lib/source';
import { createFromSource } from 'fumadocs-core/search/server';
import { tokenizer as tokenizers } from 'zbsearch/components';

/**
 * Search tokens. The default tokenizer keeps a command id such as `file.exportTikz` or a Python name such as
 * `critical_points` as one token, so neither `exportTikz` nor `export tikz` finds it. Each token is therefore
 * also split at dots, underscores and lower-to-upper case changes, and both the whole token and its parts are
 * indexed. Queries pass through the same function, so `exportTikz`, `export_tikz` and `export tikz` all match.
 */
const base = tokenizers.createTokenizer({ language: 'multilingual' as never });

function parts(token: string): string[] {
  return token
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1 $2')
    .split(/[\s._\-/:()[\]]+/)
    .filter((p) => p.length > 1);
}

const tokenizer = {
  language: base.language,
  normalizationCache: base.normalizationCache,
  tokenize(raw: string, language?: string, prop?: string, withCache?: boolean): string[] {
    const out = new Set(base.tokenize(raw, language, prop, withCache));
    for (const word of raw.split(/\s+/)) {
      const ps = parts(word);
      if (ps.length < 2) continue;
      for (const p of ps) for (const t of base.tokenize(p, language, prop, withCache)) out.add(t);
      out.add(ps.join('').toLowerCase());
    }
    return [...out];
  },
};

export const { GET } = createFromSource(source, { tokenizer });
