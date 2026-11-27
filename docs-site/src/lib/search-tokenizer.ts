import { tokenizer as tokenizers } from 'zbsearch/components';

/**
 * Search tokens for the index the browser builds (lib/search-db.ts). The default tokenizer keeps a command id such
 * as `file.exportTikz` or a Python name such as `critical_points` as one token, so neither `exportTikz` nor
 * `export tikz` finds it. Each token is therefore also split at dots, underscores and lower-to-upper case changes,
 * and both the whole token and its parts are indexed. Queries pass through the same function, so `exportTikz`,
 * `export_tikz` and `export tikz` all match.
 */
const base = tokenizers.createTokenizer({ language: 'multilingual' as never });

function parts(token: string): string[] {
  return token
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1 $2')
    .split(/[\s._\-/:()[\]]+/)
    .filter((p) => p.length > 1);
}

// a word that `parts` splits in two or more: it holds a separator or a case change
const splittable = /[._\-/:()[\]]|[a-z0-9][A-Z]|[A-Z][A-Z][a-z]/;

// the extra tokens of each splittable word; the browser indexes about 600,000 words, most of them repeated
const extraCache = new Map<string, string[]>();

function extra(word: string, language?: string, prop?: string, withCache?: boolean): string[] {
  const key = `${prop ?? ''}\u0000${word}`;
  let out = extraCache.get(key);
  if (!out) {
    out = [];
    const ps = parts(word);
    if (ps.length >= 2) {
      for (const p of ps) out.push(...base.tokenize(p, language, prop, withCache));
      out.push(ps.join('').toLowerCase());
    }
    extraCache.set(key, out);
  }
  return out;
}

export const tokenizer = {
  language: base.language,
  normalizationCache: base.normalizationCache,
  tokenize(raw: string, language?: string, prop?: string, withCache?: boolean): string[] {
    const out = new Set(base.tokenize(raw, language, prop, withCache));
    for (const word of raw.split(/\s+/)) {
      if (!splittable.test(word)) continue;
      for (const t of extra(word, language, prop, withCache)) out.add(t);
    }
    return [...out];
  },
};
