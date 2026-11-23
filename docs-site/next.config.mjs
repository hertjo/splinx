import { createMDX } from 'fumadocs-mdx/next';

const withMDX = createMDX();

/** @type {import('next').NextConfig} */
const config = {
  reactStrictMode: true,
  // Pages are prerendered; the media checks in components/media.tsx run at build time, so the media files
  // themselves stay out of the server function (they made it larger than the host's 250 MB limit).
  outputFileTracingExcludes: { '*': ['public/media/**'] },
  async redirects() {
    return [{ source: '/', destination: '/docs', permanent: false }];
  },
};

export default withMDX(config);
