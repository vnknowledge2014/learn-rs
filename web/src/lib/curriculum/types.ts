export interface BilingualText {
  en: string;
  vi: string;
}

export type StageId = 1 | 2 | 3;

export type TrackId = 'A' | 'B' | 'C' | 'D' | 'E' | 'F' | 'G' | 'H';

export type DiagramKind =
  | 'memory-stack-heap'
  | 'ownership-move'
  | 'borrow-checker'
  | 'lifetimes-nll'
  | 'iterator-fp'
  | 'async-actor-system'
  | 'agent-pure-core';

export type SectionKind =
  | 'intro'
  | 'analogy'
  | 'mechanics'
  | 'code'
  | 'errors'
  | 'exercises'
  | 'other';

export interface InlineNode {
  kind: 'text' | 'code' | 'strong' | 'em' | 'link' | 'math' | 'br';
  text?: string;
  href?: string;
  external?: boolean;
  tex?: string;
  mathml?: string;
}

export interface ListItemAst {
  spans: InlineNode[];
  subItems: InlineNode[][];
  blocks: ContentBlock[];
}

export type ContentBlock =
  | { kind: 'paragraph'; spans: InlineNode[] }
  | { kind: 'heading'; level: number; spans: InlineNode[] }
  | { kind: 'hr' }
  | { kind: 'math'; tex: string; mathml: string }
  | {
      kind: 'code';
      lang: string;
      code: string;
      isAsciiDiagram: boolean;
      isCompileFail: boolean;
      runnable: boolean;
    }
  | { kind: 'list'; ordered: boolean; items: ListItemAst[] }
  | { kind: 'blockquote'; blocks: ContentBlock[] }
  | { kind: 'table'; headers: InlineNode[][]; rows: InlineNode[][][] }
  | { kind: 'details'; summary: string; blocks: ContentBlock[] };

export interface ChapterSection {
  id: string;
  title: string;
  kind: SectionKind;
  blocks: ContentBlock[];
}

export interface TopicMeta {
  id: number;
  code: string;
  stage: StageId;
  titleVi: string;
  titleEn: string;
  description: string;
  chapterIds: string[];
}

export interface ChapterMeta {
  id: string;
  number: number;
  topicId: number;
  stage: StageId;
  titleVi: string;
  titleEn: string;
  shortTitle: string;
  isCapstone: boolean;
  isAppendix: boolean;
  diagramKind: DiagramKind;
  crateName: string | null;
  cargoCmd: string | null;
  testCmd: string | null;
  errorCodes: string[];
  sectionTitles: string[];
}

export interface CompanionCrate {
  name: string;
  path: string;
  source: string;
}

export interface ChapterFull extends ChapterMeta {
  h1: string;
  objectives: string[];
  ste100Summary: {
    vi: string[];
    en: string[];
  };
  sections: ChapterSection[];
  crateSource: string | null;
  cratePath: string | null;
  companionCrates: CompanionCrate[];
}

export interface GlossaryEntry {
  id: string;
  section: number;
  category: string;
  vi: string;
  en: string;
  note: string;
}

export interface RustcErrorEntry {
  code: string;
  sample: string;
  cause: string;
  fix: string;
  chapters: string[];
}

export interface GlossaryBundle {
  terms: GlossaryEntry[];
  rustcErrors: RustcErrorEntry[];
}

export interface TrackMeta {
  id: TrackId;
  code: string;
  title: BilingualText;
  subtitle: BilingualText;
  prerequisites: BilingualText;
  chapterIds: string[];
  capstoneId: string;
  starterCmd: string;
  caveat: BilingualText;
}

export interface StageMeta {
  id: StageId;
  code: string;
  title: BilingualText;
  subtitle: BilingualText;
  chapterRange: string;
  topicIds: number[];
}

export type QuizQuestion =
  | {
      id: string;
      kind: 'input';
      prompt: BilingualText;
      placeholder?: string;
      acceptedPatterns: string[];
      exampleAnswer: string;
      explanation: BilingualText;
    }
  | {
      id: string;
      kind: 'choice';
      prompt: BilingualText;
      options: BilingualText[];
      correctIndex: number;
      explanation: BilingualText;
    };

export interface QuizDef {
  id: string;
  stage: StageId;
  title: BilingualText;
  description: BilingualText;
  relatedChapterId: string;
  questions: QuizQuestion[];
}

export interface QuizMeta {
  id: string;
  stage: StageId;
  title: BilingualText;
  questionCount: number;
  relatedChapterId: string;
}

export type RustResourceCategory =
  | 'core'
  | 'fp-types'
  | 'systems-async'
  | 'embedded-hw'
  | 'blockchain-hft'
  | 'ai-agents'
  | 'security';

export interface RustResourceEntry {
  id: string;
  title: string;
  url: string;
  category: RustResourceCategory;
  level: 'beginner' | 'intermediate' | 'advanced';
  tracks: TrackId[];
  summary: BilingualText;
  whyItMatters: BilingualText;
  relatedChapterId?: string;
}
