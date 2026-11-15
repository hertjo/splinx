import defaultMdxComponents from 'fumadocs-ui/mdx';
import { Step, Steps } from 'fumadocs-ui/components/steps';
import { Tab, Tabs } from 'fumadocs-ui/components/tabs';
import type { MDXComponents } from 'mdx/types';
import { BookOpen, Code, Cpu, Library, Rocket, Sparkles } from 'lucide-react';
import { Clip, Shot } from './media';
import { Example, HowItWorks, Kbd, Planned } from './blocks';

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
    HowItWorks,
    Planned,
    Kbd,
    BookOpen,
    Code,
    Cpu,
    Library,
    Rocket,
    Sparkles,
    ...components,
  } satisfies MDXComponents;
}

export const useMDXComponents = getMDXComponents;

declare global {
  type MDXProvidedComponents = ReturnType<typeof getMDXComponents>;
}
