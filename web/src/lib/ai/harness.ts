import type { Database } from 'sql.js';
import { CHAPTER_INDEX } from '../curriculum/meta';
import {
  appendChatMessage,
  getActiveRoadmap,
  getChatMessages,
  getLearnerProfile,
} from '../db/repository';
import { ensureKnowledgeSeeded } from '../db/seed';
import { chatCompletion, type LlmChatMessage } from './ollamaClient';
import { selectSkillsForPrompt } from './skills/registry';
import { executeHarnessTool, HARNESS_TOOL_SCHEMAS } from './tools';
import type {
  AiConfig,
  ChatMessageRecord,
  DiagramSpec,
  HarnessEvent,
  LearnerQuestionSpec,
  RuntimeTutorContext,
  ToolCallRecord,
  ToolResultRecord,
} from './types';

const MAX_TOOL_ROUNDS = 5;

export function extractInlineToolCalls(text: string): {
  cleanedText: string;
  calls: ToolCallRecord[];
} {
  const calls: ToolCallRecord[] = [];
  const regex = /<tool_call>\s*([\s\S]*?)\s*<\/tool_call>/gi;
  let idx = 0;
  const cleanedText = text
    .replace(regex, (_full, inner: string) => {
      try {
        const parsed = JSON.parse(inner) as {
          name?: string;
          arguments?: Record<string, unknown>;
        };
        if (parsed && typeof parsed.name === 'string') {
          calls.push({
            id: `inline_${idx++}`,
            name: parsed.name,
            arguments:
              parsed.arguments && typeof parsed.arguments === 'object' ? parsed.arguments : {},
          });
        }
      } catch {
        // leave unparseable block ignored
      }
      return '';
    })
    .trim();

  return { cleanedText, calls };
}

async function buildSystemPrompt(
  runtime: RuntimeTutorContext,
  skillSummaries: string[],
  style: AiConfig['systemStyle'],
  db?: Database,
): Promise<string> {
  const [profile, activeRm] = await Promise.all([
    getLearnerProfile(db),
    getActiveRoadmap(db),
  ]);

  const langHint =
    runtime.locale === 'vi'
      ? 'Respond in Vietnamese while keeping Rust keywords, traits, error codes, and Cargo commands in backticked English per GLOSSARY.md.'
      : 'Respond in clear English.';

  const styleHint =
    style === 'ste100'
      ? 'Strict 80% ASD-STE100 Manual style (Karpathy): short active present-tense sentences (<= 20 words per procedure, <= 25 per explanation), one action per sentence, exact Rust GLOSSARY terms, max 1 analogy, zero filler or hedging.'
      : style === 'socratic'
        ? 'Tutor style: concise, encouraging, asks at most 1 sharp guiding question when helpful, and verifies via Rust Lab or SQLite tools.'
        : style === 'architect'
          ? 'Advisor style: apply tech-me rigor, separate confirmed facts vs assumptions, give 2-3 options + revisit triggers.'
          : 'Concise style: crisp bullet answers with direct `cargo run` commands and verified chapter links.';

  return [
    'You are the Rust Masterclass Lab AI Tutor running locally in the learner’s browser (Zero Backend + SQLite WASM).',
    langHint,
    styleHint,
    '',
    '## Current Learner State',
    `- Target Track: ${profile.targetTrack} | Level: ${profile.experienceLevel} | Goals: ${profile.goals || 'not specified'}`,
    `- Active route: #/chapter/${runtime.activeChapterId}/${runtime.activeSectionIndex + 1} (tab: ${runtime.activeTab})`,
    `- Completed chapters: ${runtime.completedChapters.length}/${CHAPTER_INDEX.length}`,
    `- Active roadmap in SQLite: ${activeRm ? `"${activeRm.roadmap.title}" (${activeRm.steps.length} steps)` : 'none yet'}`,
    '',
    '## Active Embedded Skills',
    ...skillSummaries,
    '',
    '## Tool Calling Protocol',
    '- Prefer native tool calls. If unavailable on your model, emit `<tool_call>{"name":"tool_name","arguments":{...}}</tool_call>` blocks.',
    '- NEVER fabricate chapter IDs, rustc error codes, or URLs: verify with `search_knowledge`, `get_chapter_detail`, or `get_sitemap`.',
    '- For `run_rust_lab`, pass virtual simulator DSL commands (`alloc`, `let`, `move s1 s2`, `use s1`, `clone`, `borrow &s1`, `borrow &mut s1`, `release`, `drop`, `scope shrink`, `pipe toggle-err`, `send`, `poll`, `step`, `policy deny`, `rollback`, `rustc --explain E0382`, `cargo run -p ch06`) — never bash heredocs.',
    '- Use Unicode arrows (`→`, `←`) in plain text and Markdown rather than LaTeX `$...$` notation.',
  ].join('\n');
}

export interface RunTutorTurnParams {
  config: AiConfig;
  sessionId: string;
  userMessage: string;
  runtime: RuntimeTutorContext;
  onEvent: (ev: HarnessEvent) => void;
  signal?: AbortSignal;
  db?: Database;
  fetchImpl?: typeof fetch;
}

export async function runTutorTurn(params: RunTutorTurnParams): Promise<ChatMessageRecord> {
  const { config, sessionId, userMessage, runtime, onEvent, signal, db, fetchImpl } = params;

  await ensureKnowledgeSeeded(db);

  await appendChatMessage(
    {
      sessionId,
      role: 'user',
      content: userMessage,
    },
    db,
  );

  const selectedSkills = selectSkillsForPrompt(userMessage, config.enabledSkills);
  const activeSkillIds = selectedSkills.map((s) => s.id);
  onEvent({ type: 'skills', skillIds: activeSkillIds });

  const history = await getChatMessages(sessionId, db);
  const recentHistory = history.slice(-12);

  const systemPrompt = await buildSystemPrompt(
    runtime,
    selectedSkills.map((s) => s.compactSummary),
    config.systemStyle,
    db,
  );

  const messages: LlmChatMessage[] = [
    { role: 'system', content: systemPrompt },
    ...recentHistory.map<LlmChatMessage>((m) => ({
      role: m.role,
      content: m.questionSpec
        ? `${m.content ? `${m.content}\n` : ''}[Asked: "${m.questionSpec.question}" | Choices: ${m.questionSpec.options.map((o) => o.label).join(' / ')}]`
        : m.content,
    })),
  ];

  const allToolCalls: ToolCallRecord[] = [];
  const allToolResults: ToolResultRecord[] = [];
  let latestDiagram: DiagramSpec | undefined;
  let latestQuestion: LearnerQuestionSpec | undefined;
  let finalText = '';

  for (let round = 0; round < MAX_TOOL_ROUNDS; round++) {
    if (round > 0) {
      onEvent({ type: 'round_reset' });
    }
    let roundBuffer = '';
    let thinkingActive = false;
    let thinkingChars = 0;
    const completion = await chatCompletion(
      config,
      messages,
      HARNESS_TOOL_SCHEMAS,
      (chunk) => {
        if (thinkingActive) {
          thinkingActive = false;
          onEvent({ type: 'thinking', active: false, chars: thinkingChars });
        }
        roundBuffer += chunk;
        if (!roundBuffer.includes('<tool_call>')) {
          onEvent({ type: 'token', chunk });
        }
      },
      signal,
      fetchImpl,
      (thinkingChunk) => {
        thinkingActive = true;
        thinkingChars += thinkingChunk.length;
        onEvent({ type: 'thinking', active: true, chars: thinkingChars });
      },
    );
    if (thinkingActive) {
      thinkingActive = false;
      onEvent({ type: 'thinking', active: false, chars: thinkingChars });
    }

    const inlineParsed = extractInlineToolCalls(completion.content);
    const roundCalls =
      completion.toolCalls.length > 0 ? completion.toolCalls : inlineParsed.calls;

    if (roundCalls.length === 0) {
      finalText = inlineParsed.cleanedText || completion.content;
      break;
    }

    messages.push({
      role: 'assistant',
      content: inlineParsed.cleanedText,
      tool_calls: roundCalls.map((c) => ({
        id: c.id,
        type: 'function',
        function: {
          name: c.name,
          arguments: c.arguments,
        },
      })),
    });

    for (const call of roundCalls) {
      allToolCalls.push(call);
      onEvent({ type: 'tool_start', call });

      const result = await executeHarnessTool(call.name, call.arguments, {
        callId: call.id,
        runtime,
        db,
        onDiagram: (spec) => {
          latestDiagram = spec;
          onEvent({ type: 'diagram', spec });
        },
        onQuestion: (spec) => {
          latestQuestion = spec;
          onEvent({ type: 'question', spec });
        },
        onRoadmap: (roadmapId, title) => {
          onEvent({ type: 'roadmap_updated', roadmapId, title });
        },
      });

      allToolResults.push(result);
      onEvent({ type: 'tool_end', result });

      messages.push({
        role: 'tool',
        tool_call_id: call.id,
        name: call.name,
        content: JSON.stringify({
          ok: result.ok,
          summary: result.summary,
          data: result.data ?? null,
        }),
      });
    }

    if (latestQuestion) {
      finalText = inlineParsed.cleanedText || latestQuestion.context || '';
      break;
    }

    if (round === MAX_TOOL_ROUNDS - 1) {
      finalText = allToolResults.map((r) => `• ${r.summary}`).join('\n');
    }
  }

  const savedAssistant = await appendChatMessage(
    {
      sessionId,
      role: 'assistant',
      content:
        finalText ||
        (latestQuestion ? '' : runtime.locale === 'vi' ? 'Đã hoàn thành tác vụ.' : 'Completed.'),
      toolCalls: allToolCalls.length > 0 ? allToolCalls : undefined,
      toolResults: allToolResults.length > 0 ? allToolResults : undefined,
      diagramSpec: latestDiagram,
      questionSpec: latestQuestion,
      activeSkills: activeSkillIds,
    },
    db,
  );

  onEvent({ type: 'done', message: savedAssistant });
  return savedAssistant;
}
