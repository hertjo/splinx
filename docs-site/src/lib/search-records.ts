/**
 * The search records as the site ships them: one static file, written at build time, that the browser indexes
 * itself (components/search.tsx). A built index would be about three times larger, since it repeats every token
 * with its postings and frequencies; the records alone are the page text plus a few bytes per record.
 *
 * Each page is listed once as `[url, title, breadcrumbs]`. Each record is `[page, kind, anchor, content, table]`,
 * in the order the search server wrote them, so that ids and the order of equally scored results stay the same.
 */
export type PackedPage = [url: string, title: string, breadcrumbs: string[]];
export type PackedRecord = [page: number, kind: 'h' | 't', anchor: string, content: string, table?: string];
export interface PackedRecords {
  pages: PackedPage[];
  records: PackedRecord[];
}

export interface SearchDocument {
  id: string;
  page_id: string;
  type: 'page' | 'heading' | 'text';
  content: string;
  url: string;
  breadcrumbs?: string[];
  table?: string;
}

/** Only `content` is searched; `page_id` groups the results by page. The other fields are stored, not indexed. */
export const searchSchema = { content: 'string', page_id: 'string' } as const;

export function pack(docs: Iterable<SearchDocument>): PackedRecords {
  const pages: PackedPage[] = [];
  const records: PackedRecord[] = [];
  const pageIndex = new Map<string, number>();
  for (const doc of docs) {
    if (doc.type === 'page') {
      pageIndex.set(doc.page_id, pages.length);
      pages.push([doc.url, doc.content, doc.breadcrumbs ?? []]);
      continue;
    }
    const page = pageIndex.get(doc.page_id);
    if (page === undefined) throw new Error(`search record before its page: ${doc.id}`);
    const hash = doc.url.indexOf('#');
    const record: PackedRecord = [page, doc.type === 'heading' ? 'h' : 't', hash < 0 ? '' : doc.url.slice(hash + 1), doc.content];
    if (doc.table) record.push(doc.table);
    records.push(record);
  }
  return { pages, records };
}

export function unpack({ pages, records }: PackedRecords): SearchDocument[] {
  const docs: SearchDocument[] = [];
  const next = new Array<number>(pages.length).fill(0);
  let page = -1;
  const addPage = (p: number) => {
    const [url, title, breadcrumbs] = pages[p];
    docs.push({ id: url, page_id: url, type: 'page', content: title, url, breadcrumbs });
  };
  for (const [p, kind, anchor, content, table] of records) {
    // a page is followed by its own records; pages without records are added in turn
    while (page < p) addPage(++page);
    const url = pages[p][0];
    const doc: SearchDocument = {
      id: `${url}-${next[p]++}`,
      page_id: url,
      type: kind === 'h' ? 'heading' : 'text',
      content,
      url: anchor ? `${url}#${anchor}` : url,
    };
    if (table) doc.table = table;
    docs.push(doc);
  }
  while (page < pages.length - 1) addPage(++page);
  return docs;
}
