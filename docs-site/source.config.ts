import { defineConfig } from 'fumadocs-mdx/config';
import remarkMath from 'remark-math';
import rehypeKatex from 'rehype-katex';
import { remarkSearch } from './src/lib/remark-search';

export default defineConfig({
  mdxOptions: {
    remarkPlugins: [remarkMath, remarkSearch],
    rehypePlugins: (plugins) => [[rehypeKatex, { strict: 'error', throwOnError: true }], ...plugins],
  },
});
