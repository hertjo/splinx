import { source } from '@/lib/source';
import { DocsLayout } from 'fumadocs-ui/layouts/docs';
import { baseOptions } from '@/lib/layout.shared';
import { withAppIcons } from '@/components/tree-icons';
import { Lightbox } from '@/components/lightbox';

export default function Layout({ children }: LayoutProps<'/docs'>) {
  return (
    <DocsLayout tree={withAppIcons(source.getPageTree())} {...baseOptions()}>
      {children}
      <Lightbox />
    </DocsLayout>
  );
}
