'use client';

import { RootProvider } from 'fumadocs-ui/provider/next';
import type { ReactNode } from 'react';
import StaticSearchDialog from './search';

/**
 * The site's providers. The theme library sets the light or dark theme with a small inline script before the page
 * paints. React 19 warns about a `<script>` element whenever it renders one on the client, although that script
 * only has to run once, from the server's HTML. On the client the script is therefore given a non-executable type,
 * which React leaves alone; the server's copy, the one the browser runs, is unchanged.
 */
export function Providers({ children }: { children: ReactNode }) {
  const scriptProps = typeof window === 'undefined' ? undefined : ({ type: 'application/json' } as const);
  return <RootProvider theme={{ scriptProps }} search={{ SearchDialog: StaticSearchDialog }}>{children}</RootProvider>;
}
