import defaultMdxComponents from 'fumadocs-ui/mdx';
import { Step, Steps } from 'fumadocs-ui/components/steps';
import { Tab, Tabs } from 'fumadocs-ui/components/tabs';
import type { MDXComponents } from 'mdx/types';
import { Click, Ui } from './click';
import { PyExample } from './py-example';
import { AppIcon } from './app-icon';
import { Clip, Shot } from './media';
import { Background, Example, Kbd, Planned } from './blocks';

export function getMDXComponents(components?: MDXComponents) {
  return {
    ...defaultMdxComponents,
    Step,
    Steps,
    Tab,
    Tabs,
    Clip,
    Shot,
    Example,
    Background,
    Planned,
    Kbd,
    Click,
    PyExample,
    Ui,
    AppIcon,
    ...components,
  } satisfies MDXComponents;
}

export const useMDXComponents = getMDXComponents;

declare global {
  type MDXProvidedComponents = ReturnType<typeof getMDXComponents>;
}
