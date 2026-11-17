/**
 * Search records for two kinds of content the default extraction handles badly.
 *
 * - Click paths: `<Click><Ui>File</Ui><Ui>Import TikZ…</Ui></Click>` is drawn with arrows between the steps, but
 *   its text alone reads "FileImport TikZ…". A paragraph holding a click path is therefore indexed from its own
 *   text, with the steps joined by " › ".
 * - Code blocks are not indexed at all, so a name that only appears in an example cannot be found. Each code block
 *   is indexed as one record, its whitespace collapsed and its length capped. A `<PyExample file="…">` shows
 *   the script `guide-examples/<file>.py`, which is read and indexed the same way, with the example's title.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

type Node = {
  type: string;
  name?: string | null;
  value?: string;
  lang?: string | null;
  children?: Node[];
  data?: Record<string, unknown>;
  attributes?: { name?: string; value?: unknown }[];
};

const CODE_LIMIT = 600;

function codeRecord(code: string, title?: string): string {
  let content = code.replace(/\s+/g, ' ').trim();
  if (content.length > CODE_LIMIT) content = `${content.slice(0, CODE_LIMIT)} …`;
  return content ? `${title ? `${title}: ` : ''}\`${content}\`` : '';
}

function attr(node: Node, name: string): string | undefined {
  const a = node.attributes?.find((x) => x.name === name);
  return typeof a?.value === 'string' ? a.value : undefined;
}

function text(node: Node): string {
  switch (node.type) {
    case 'text':
      return node.value ?? '';
    case 'inlineCode':
      return `\`${node.value ?? ''}\``;
    case 'inlineMath':
      return `$${node.value ?? ''}$`;
    case 'strong':
      return `**${inner(node)}**`;
    case 'emphasis':
      return `*${inner(node)}*`;
    case 'break':
      return ' ';
    case 'image':
    case 'imageReference':
      return '';
    case 'mdxJsxTextElement':
    case 'mdxJsxFlowElement':
      if (node.name === 'Click') {
        return (node.children ?? [])
          .filter((c) => c.type !== 'text' || (c.value ?? '').trim() !== '')
          .map((c) => inner(c).trim())
          .join(' › ');
      }
      return inner(node);
    default:
      return node.value ?? inner(node);
  }
}

function inner(node: Node): string {
  return (node.children ?? []).map(text).join('');
}

function hasClick(node: Node): boolean {
  return (node.children ?? []).some((c) => (c.type.startsWith('mdxJsx') && c.name === 'Click') || hasClick(c));
}

function record(content: string) {
  return { structuredData: { contents: [{ content }] } };
}

export function remarkSearch() {
  return (tree: Node) => {
    const walk = (node: Node) => {
      if (node.type === 'paragraph' && hasClick(node)) {
        const content = inner(node).replace(/\s+/g, ' ').trim();
        if (content) node.data = { ...node.data, ...record(content) };
        return;
      }
      if (node.type === 'code' && node.value && node.lang !== 'math') {
        const content = codeRecord(node.value);
        if (content) node.data = { ...node.data, ...record(content) };
        return;
      }
      if (node.type === 'mdxJsxFlowElement' && node.name === 'PyExample') {
        const file = attr(node, 'file');
        let code = '';
        try {
          if (file) code = readFileSync(join(process.cwd(), 'guide-examples', `${file}.py`), 'utf8');
        } catch {
          // a missing script fails the page itself; the search record is simply left out
        }
        const title = [attr(node, 'title'), attr(node, 'alt')].filter(Boolean).join(' — ');
        const content = codeRecord(code, title);
        if (content) node.data = { ...node.data, ...record(content) };
        return;
      }
      for (const c of node.children ?? []) walk(c);
    };
    walk(tree);
  };
}
