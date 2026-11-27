'use client';

import {
  SearchDialog,
  SearchDialogClose,
  SearchDialogContent,
  SearchDialogHeader,
  SearchDialogIcon,
  SearchDialogInput,
  SearchDialogList,
  SearchDialogOverlay,
  type SharedProps,
} from 'fumadocs-ui/components/dialog/search';
import { experimental_useSearch as useSearch } from 'fumadocs-core/search/client';
import { useEffect } from 'react';
import type { PackedRecords } from '@/lib/search-records';
import { buildSearchDB, searchDB, type SearchDB } from '@/lib/search-db';

/**
 * Search in the browser. The static file /api/search holds the search records; they are indexed here once per
 * visit (lib/search-db.ts), as soon as the page is idle, so even the first search does not wait for the download.
 */
let loading: Promise<SearchDB> | undefined;

function loadDB(): Promise<SearchDB> {
  loading ??= (async () => {
    const res = await fetch('/api/search');
    if (!res.ok) throw new Error(`search records: ${res.status}`);
    return buildSearchDB((await res.json()) as PackedRecords);
  })();
  loading.catch(() => {
    loading = undefined;
  });
  return loading;
}

/** Downloads and indexes the records ahead of the first search. */
function prefetchSearch() {
  loadDB().catch(() => undefined);
}

async function run(query: string) {
  return searchDB(await loadDB(), query);
}

export default function StaticSearchDialog(props: SharedProps) {
  const search = useSearch(run);

  // index once the page is idle, so even the first search does not wait for the download
  useEffect(() => {
    if ('requestIdleCallback' in window) {
      const id = window.requestIdleCallback(prefetchSearch, { timeout: 3000 });
      return () => window.cancelIdleCallback(id);
    }
    const id = setTimeout(prefetchSearch, 1500);
    return () => clearTimeout(id);
  }, []);

  useEffect(() => {
    if (props.open) prefetchSearch();
  }, [props.open]);

  return (
    <SearchDialog {...search} {...props}>
      <SearchDialogOverlay />
      <SearchDialogContent>
        <SearchDialogHeader>
          <SearchDialogIcon />
          <SearchDialogInput />
          <SearchDialogClose />
        </SearchDialogHeader>
        <SearchDialogList />
      </SearchDialogContent>
    </SearchDialog>
  );
}
