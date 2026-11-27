import { source } from '@/lib/source';
import { pack, searchSchema, type SearchDocument } from '@/lib/search-records';
import { createFromSource } from 'fumadocs-core/search/server';

/**
 * The search records, written once at build time and served as a static file. The browser indexes and searches
 * them itself (components/search.tsx), so no server function runs for a search.
 *
 * The records come from the search server's own export, so they are exactly the documents it would index:
 * titles, descriptions, headings and paragraphs, with the breadcrumbs of each page.
 */
export const revalidate = false;

const server = createFromSource(source, { schema: searchSchema, sort: { enabled: false } } as never);

export async function GET() {
  const exported = (await server.export()) as unknown as { docs: { docs: Record<string, SearchDocument> } };
  return Response.json(pack(Object.values(exported.docs.docs)));
}
