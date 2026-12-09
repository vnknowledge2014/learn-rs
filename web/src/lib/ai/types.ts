export type AiProviderMode = 'ollama-local' | 'ollama-cloud' | 'openai-compat';

export interface AiConfig {
  providerMode: AiProviderMode;
  baseUrl: string;
  model: string;
  apiKey: string;
  sessionOnlyKey: boolean;
  systemStyle: 'ste100' | 'socratic' | 'architect' | 'concise';
  temperature: number;
  enabledSkills: string[];
}

export type DiagramVisualType =
  | 'architecture'
  | 'flowchart'
  | 'layer-stack'
  | 'dependency'
  | 'steps'
  | 'timeline';

export type DiagramNodeRole = 'default' | 'focal' | 'store' | 'external' | 'input';

export interface DiagramNodeSpec {
  id: string;
  label: string;
  sublabel?: string;
  tag?: string;
  role?: DiagramNodeRole;
  zone?: string;
}

export interface DiagramEdgeSpec {
  from: string;
  to: string;
  label?: string;
  style?: 'solid' | 'dashed' | 'accent' | 'link';
}

export interface DiagramSpec {
  title: string;
  desc: string;
  visualType: DiagramVisualType;
  nodes: DiagramNodeSpec[];
  edges: DiagramEdgeSpec[];
  callout?: string;
}

export interface LearnerQuestionOption {
  label: string;
  recommended?: boolean;
}

export interface LearnerQuestionSpec {
  question: string;
  context?: string;
  stepHint?: string;
  options: LearnerQuestionOption[];
  allowFreeText: boolean;
}

export interface ToolCallRecord {
  id: string;
  name: string;
  arguments: Record<string, unknown>;
}

export interface ToolResultRecord {
  id: string;
  name: string;
  ok: boolean;
  summary: string;
  data?: unknown;
}

export interface ChatMessageRecord {
  id: string;
  sessionId: string;
  role: 'user' | 'assistant';
  content: string;
  toolCalls?: ToolCallRecord[];
  toolResults?: ToolResultRecord[];
  diagramSpec?: DiagramSpec;
  questionSpec?: LearnerQuestionSpec;
  activeSkills?: string[];
  createdAt: string;
}

export interface SkillDefinition {
  id: string;
  name: string;
  source: string;
  description: { en: string; vi: string };
  triggers: string[];
  alwaysAttach?: boolean;
  compactSummary: string;
  fullGuide: string;
}

export interface RuntimeTutorContext {
  locale: 'vi' | 'en';
  activeTab: string;
  activeChapterId: string;
  activeSectionIndex: number;
  completedChapters: string[];
  quizScores: Record<string, { score: number; total: number }>;
  lastLabCommand?: string;
  onRunLabCommand?: (cmd: string) => { output: string; error: string | null };
  onRoadmapUpdated?: () => void;
}

export type HarnessEvent =
  | { type: 'skills'; skillIds: string[] }
  | { type: 'round_reset' }
  | { type: 'thinking'; active: boolean; chars?: number }
  | { type: 'token'; chunk: string }
  | { type: 'tool_start'; call: ToolCallRecord }
  | { type: 'tool_end'; result: ToolResultRecord }
  | { type: 'diagram'; spec: DiagramSpec }
  | { type: 'question'; spec: LearnerQuestionSpec }
  | { type: 'roadmap_updated'; roadmapId: string; title: string }
  | { type: 'done'; message: ChatMessageRecord }
  | { type: 'error'; error: string };
