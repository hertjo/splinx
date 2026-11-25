import defaultMdxComponents from 'fumadocs-ui/mdx';
import { Step, Steps } from 'fumadocs-ui/components/steps';
import { Tab, Tabs } from 'fumadocs-ui/components/tabs';
import type { MDXComponents } from 'mdx/types';
import { Click, Ui } from './click';
import { PyExample } from './py-example';
import { AppIcon } from './app-icon';
import { Clip, Hero, Shot } from './media';
import { Beta, Example, Kbd, Planned } from './blocks';
import { Background } from './background';
import { Figure } from './figure';
import { Compare } from './compare';
import { VoiceTable } from './voices';
import { PronounceTable } from './pronounce-table';
import { AudioCompare, AudioExample } from './audio-example';
import { Gallery, Path, Paths, Tile } from './gallery';

export function getMDXComponents(components?: MDXComponents) {
  return {
    ...defaultMdxComponents,
    Step,
    Steps,
    Tab,
    Tabs,
    Clip,
    Hero,
    Shot,
    Example,
    Background,
    Figure,
    Compare,
    VoiceTable,
    PronounceTable,
    Beta,
    AudioExample,
    AudioCompare,
    Gallery,
    Tile,
    Paths,
    Path,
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
