import type { SortedResult } from 'fumadocs-core/search';
import { create, getByID, insertMultipleAsync, search } from 'zbsearch';
import { searchSchema, unpack, type PackedRecords, type SearchDocument } from './search-records';
import { tokenizer } from './search-tokenizer';

/**
 * The search index, built in the browser from the static search records with the tokenizer and schema the
 * search server used, so `exportTikz`, `export_tikz` and `export tikz` all find `file.exportTikz` and results
 * come back in the same order. Records are inserted in batches that yield to the page in between.
 */
function createDB() {
  return create({ schema: searchSchema, components: { tokenizer }, sort: { enabled: false } });
}

export type SearchDB = ReturnType<typeof createDB>;

export async function buildSearchDB(packed: PackedRecords): Promise<SearchDB> {
  const db = createDB();
  await insertMultipleAsync(db, unpack(packed), { batchSize: 200 });
  return db;
}

/** The query of fumadocs' advanced search server: full text on `content`, up to 8 hits per page, page first. */
export async function searchDB(db: SearchDB, query: string, limit = 60): Promise<SortedResult[]> {
  const result = await search(db, {
    term: query,
    limit,
    mode: 'fulltext',
    properties: ['content'],
    groupBy: { properties: ['page_id'], maxResult: 8 },
  });
  const list: SortedResult[] = [];
  for (const group of result.groups ?? []) {
    if (list.length >= limit) break;
    const pageId = group.values[0] as string;
    const page = getByID(db, pageId) as SearchDocument | undefined;
    if (!page) continue;
    list.push({ id: pageId, type: 'page', content: page.content, breadcrumbs: page.breadcrumbs, url: page.url });
    for (const hit of group.result) {
      if (list.length >= limit) break;
      const doc = hit.document as unknown as SearchDocument;
      if (doc.type === 'page') continue;
      list.push({ id: doc.id, type: doc.type, content: doc.content, breadcrumbs: doc.breadcrumbs, url: doc.url, ...(doc.table ? { table: doc.table } : {}) } as SortedResult);
    }
  }
  return list;
}
