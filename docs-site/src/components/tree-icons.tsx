import type { Root, Node } from 'fumadocs-core/page-tree';
import { AppIcon } from './app-icon';

/** The sidebar's icons: the names in `meta.json` / front matter drawn with the app's own icon set. */
export function withAppIcons(tree: Root): Root {
  const swap = (n: Node): Node => {
    const icon = typeof n.icon === 'string' ? <AppIcon name={n.icon} size={16} /> : n.icon;
    if (n.type === 'folder') {
      return { ...n, icon, index: n.index && { ...n.index, icon: typeof n.index.icon === 'string' ? <AppIcon name={n.index.icon} /> : n.index.icon }, children: n.children.map(swap) };
    }
    return { ...n, icon } as Node;
  };
  return { ...tree, children: tree.children.map(swap), fallback: tree.fallback && withAppIcons(tree.fallback) };
}
