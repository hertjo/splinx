import type { BaseLayoutProps } from 'fumadocs-ui/layouts/shared';
import { gitConfig } from './shared';
import { Brand } from '@/components/brand';

/** Shared layout options: the brand, GitHub. The sidebar's tabs come from the root folders. */
export function baseOptions(): BaseLayoutProps {
  return {
    nav: { title: <Brand />, url: '/docs' },
    links: [],
    githubUrl: `https://github.com/${gitConfig.user}/${gitConfig.repo}`,
  };
}
