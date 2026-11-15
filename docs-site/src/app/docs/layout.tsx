import { source } from '@/lib/source';
import { DocsLayout } from 'fumadocs-ui/layouts/docs';
import { baseOptions } from '@/lib/layout.shared';
import { withAppIcons } from '@/components/tree-icons';

export default function Layout({ children }: LayoutProps<'/docs'>) {
  return (
    <DocsLayout tree={withAppIcons(source.getPageTree())} {...baseOptions()}>
      {children}
    </DocsLayout>
  );
}
