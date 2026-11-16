import { RootProvider } from 'fumadocs-ui/provider/next';
import type { Metadata } from 'next';
import './global.css';
import 'katex/dist/katex.min.css';

export const metadata: Metadata = {
  metadataBase: new URL(process.env.NEXT_PUBLIC_SITE_URL || 'https://splinx-docs.vercel.app'),
  title: { default: 'Splinx documentation', template: '%s · Splinx' },
  description: 'Splinx: figures, diagrams, 3D and explainer videos for science, driven by hand, by Python or by an agent.',
  // the picture a shared link shows: the SVD hero with the Splinx logo
  openGraph: {
    type: 'website',
    siteName: 'Splinx',
    title: 'Splinx documentation',
    description: 'Figures, diagrams, 3D and explainer videos for science, made by hand, from Python, or by asking an agent.',
    images: [{ url: '/og.png', width: 1200, height: 630, alt: 'The SVD of a 2×2 matrix acting on the Splinx logo, with the app icon rebuilt from its singular values' }],
  },
  twitter: { card: 'summary_large_image', images: ['/og.png'] },
};

export default function Layout({ children }: LayoutProps<'/'>) {
  return (
    <html lang="en" suppressHydrationWarning>
      <body className="flex flex-col min-h-screen">
        <RootProvider>{children}</RootProvider>
      </body>
    </html>
  );
}
