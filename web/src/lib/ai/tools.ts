import { loadChapter } from '../curriculum/loader';
import {
  CHAPTER_INDEX,
  getChapterMeta,
  QUIZ_INDEX,
  REPO_STATS,
  TOPICS,
  TRACKS,
} from '../curriculum/meta';
import type { TrackId } from '../curriculum/types';
import {
  addMasteryNote,
  getActiveRoadmap,
  getLearnerProfile,
  listMasteryNotes,
  saveLearnerProfile,
  saveRoadmap,
  searchKnowledgeSql,
  updateRoadmapStepStatus,
  type ExperienceLevel,
  type RoadmapStepStatus,
} from '../db/repository';
import { createLabScenario, runRustLabCommand } from '../rust/simulator';
import { generateSmartRoadmap } from './roadmapGenerator';
import { getSkillById } from './skills/registry';
import { buildSitemapText } from './skills/siteKnowledgeSkill';
import type {
  DiagramEdgeSpec,
  DiagramNodeRole,
  DiagramNodeSpec,
  DiagramSpec,
  DiagramVisualType,
  LearnerQuestionOption,
  LearnerQuestionSpec,
  RuntimeTutorContext,
  ToolResultRecord,
} from './types';

export const HARNESS_TOOL_SCHEMAS = [
  {
    type: 'function',
    function: {
      name: 'get_sitemap',
      description:
        `Return the complete curriculum index: 3 Stages, ${REPO_STATS.topics} Topics, 8 Tracks (A-H), and route structure.`,
      parameters: { type: 'object', properties: {}, required: [] },
    },
  },
  {
    type: 'function',
    function: {
      name: 'search_knowledge',
      description:
        `Search the local SQLite knowledge index covering ${REPO_STATS.chapters} chapters + Appendix A, ${REPO_STATS.topics} topics, 8 tracks, ${REPO_STATS.glossaryTerms} glossary terms, ${REPO_STATS.rustcErrors} rustc error codes, and Rust resources.`,
      parameters: {
        type: 'object',
        properties: {
          query: {
            type: 'string',
            description: 'Keywords e.g. "E0382", "Borrow Checker", "Monoid", "ch120", "Tokio"',
          },
          kind: {
            type: 'string',
            enum: ['all', 'chapter', 'topic', 'quiz', 'glossary', 'error', 'track', 'resource'],
          },
          limit: { type: 'number' },
        },
        required: ['query'],
      },
    },
  },
  {
    type: 'function',
    function: {
      name: 'get_chapter_detail',
      description:
        'Fetch objectives, 80% STE100 summary, rustc error codes, cargo commands, and section titles for a chapter ID (e.g. ch06, ch18, ch120, phu-luc-a).',
      parameters: {
        type: 'object',
        properties: {
          chapter_id: { type: 'string' },
        },
        required: ['chapter_id'],
      },
    },
  },
  {
    type: 'function',
    function: {
      name: 'get_learner_context',
      description:
        'Read learner profile, completed chapters, quiz scores, active roadmap steps, and mastery notes from SQLite.',
      parameters: { type: 'object', properties: {}, required: [] },
    },
  },
  {
    type: 'function',
    function: {
      name: 'update_learner_profile',
      description: 'Save learner preferences (target Track A-H, experience level, goals) to SQLite.',
      parameters: {
        type: 'object',
        properties: {
          target_track: { type: 'string', enum: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'] },
          experience_level: {
            type: 'string',
            enum: ['absolute_beginner', 'other_lang', 'rust_basics'],
          },
          goals: { type: 'string' },
          display_name: { type: 'string' },
        },
      },
    },
  },
  {
    type: 'function',
    function: {
      name: 'create_or_update_roadmap',
      description:
        'Create and persist a tailored Track A-H Rust roadmap in SQLite. If steps are omitted, generates a prerequisite-checked roadmap automatically.',
      parameters: {
        type: 'object',
        properties: {
          title: { type: 'string' },
          target_track: { type: 'string', enum: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'] },
          experience_level: {
            type: 'string',
            enum: ['absolute_beginner', 'other_lang', 'rust_basics'],
          },
          summary: { type: 'string' },
          steps: {
            type: 'array',
            items: {
              type: 'object',
              properties: {
                phase: { type: 'string' },
                title: { type: 'string' },
                rationale: { type: 'string' },
                chapter_id: { type: 'string' },
                resource_url: { type: 'string' },
                resource_title: { type: 'string' },
                command_hint: { type: 'string' },
                est_minutes: { type: 'number' },
              },
              required: ['phase', 'title', 'rationale'],
            },
          },
        },
      },
    },
  },
  {
    type: 'function',
    function: {
      name: 'update_roadmap_step',
      description: 'Update the status or notes of an existing roadmap step in SQLite.',
      parameters: {
        type: 'object',
        properties: {
          step_id: { type: 'string' },
          status: { type: 'string', enum: ['pending', 'in_progress', 'done', 'skipped'] },
          notes: { type: 'string' },
        },
        required: ['step_id', 'status'],
      },
    },
  },
  {
    type: 'function',
    function: {
      name: 'run_rust_lab',
      description:
        'Run a virtual simulator DSL command in the offline Rust ownership/borrow/lifetime/async/agent lab (NOT a bash shell). Supported verbs: `alloc <var> <text>`, `let <var>:i32 = <n>`, `move s1 s2`, `use s1`, `clone s1 s2`, `borrow &s1`, `borrow &mut s1`, `release`, `drop s1`, `scope shrink|expand`, `pipe run|toggle-err|filter`, `spawn <name>`, `send <msg>`, `poll`, `step <ev>`, `policy allow|ask|deny`, `rollback`, `rustc --explain E0382`, `cargo run -p ch06`. You may chain 2-3 DSL commands with `&&`.',
      parameters: {
        type: 'object',
        properties: {
          command: {
            type: 'string',
            description:
              'Single or `&&`-chained simulator DSL command (e.g. "move s1 s2 && use s1", "borrow &mut s1", "rustc --explain E0382"). Do NOT send bash scripts or `cat << EOF`.',
          },
          diagram_kind: {
            type: 'string',
            enum: [
              'memory-stack-heap',
              'ownership-move',
              'borrow-checker',
              'lifetimes-nll',
              'iterator-fp',
              'async-actor-system',
              'agent-pure-core',
            ],
          },
        },
        required: ['command'],
      },
    },
  },
  {
    type: 'function',
    function: {
      name: 'render_diagram',
      description:
        'Render an editorial SVG diagram in chat following diagram-design rules (max 9 nodes, max 12 edges, max 2 focal nodes).',
      parameters: {
        type: 'object',
        properties: {
          title: { type: 'string' },
          desc: { type: 'string' },
          visualType: {
            type: 'string',
            enum: ['architecture', 'flowchart', 'layer-stack', 'dependency', 'steps', 'timeline'],
          },
          callout: { type: 'string' },
          nodes: {
            type: 'array',
            items: {
              type: 'object',
              properties: {
                id: { type: 'string' },
                label: { type: 'string' },
                sublabel: { type: 'string' },
                tag: { type: 'string' },
                role: { type: 'string', enum: ['default', 'focal', 'store', 'external', 'input'] },
                zone: { type: 'string' },
              },
              required: ['id', 'label'],
            },
          },
          edges: {
            type: 'array',
            items: {
              type: 'object',
              properties: {
                from: { type: 'string' },
                to: { type: 'string' },
                label: { type: 'string' },
                style: { type: 'string', enum: ['solid', 'dashed', 'accent', 'link'] },
              },
              required: ['from', 'to'],
            },
          },
        },
        required: ['title', 'desc', 'visualType', 'nodes', 'edges'],
      },
    },
  },
  {
    type: 'function',
    function: {
      name: 'record_mastery_note',
      description: 'Save a concept mastery note in SQLite.',
      parameters: {
        type: 'object',
        properties: {
          topic: { type: 'string' },
          status: { type: 'string', enum: ['learning', 'mastered', 'needs_review'] },
          note: { type: 'string' },
          related_chapter_id: { type: 'string' },
        },
        required: ['topic', 'status', 'note'],
      },
    },
  },
  {
    type: 'function',
    function: {
      name: 'load_skill',
      description:
        'Load full guide for an embedded skill: diagram-design, tech-me, site-curriculum, ste100-clarity, or grill-me.',
      parameters: {
        type: 'object',
        properties: {
          skill_id: {
            type: 'string',
            enum: ['diagram-design', 'tech-me', 'site-curriculum', 'ste100-clarity', 'grill-me'],
          },
        },
        required: ['skill_id'],
      },
    },
  },
  {
    type: 'function',
    function: {
      name: 'ask_learner_question',
      description:
        'Ask ONE structured interview question with 2-4 clickable choices (for /grill-me roadmap planning). Pauses the turn immediately.',
      parameters: {
        type: 'object',
        properties: {
          question: { type: 'string', description: 'Single crisp question (<= 22 words).' },
          context: { type: 'string', description: 'Brief 1-sentence reason why this decision matters.' },
          step_hint: { type: 'string', description: 'Progress marker e.g. "1/4".' },
          recommended_index: { type: 'number' },
          allow_free_text: { type: 'boolean' },
          options: {
            type: 'array',
            items: {
              anyOf: [
                { type: 'string' },
                {
                  type: 'object',
                  properties: {
                    label: { type: 'string' },
                    recommended: { type: 'boolean' },
                  },
                  required: ['label'],
                },
              ],
            },
          },
        },
        required: ['question', 'options'],
      },
    },
  },
];

const VALID_VISUAL_TYPES = new Set<DiagramVisualType>([
  'architecture',
  'flowchart',
  'layer-stack',
  'dependency',
  'steps',
  'timeline',
]);

const VALID_ROLES = new Set<DiagramNodeRole>(['default', 'focal', 'store', 'external', 'input']);

export function validateDiagramSpec(raw: Record<string, unknown>): DiagramSpec {
  const title = String(raw.title || 'Rust Architecture Diagram').slice(0, 64);
  const desc = String(raw.desc || title).slice(0, 180);
  const rawType = String(raw.visualType || 'architecture') as DiagramVisualType;
  const visualType: DiagramVisualType = VALID_VISUAL_TYPES.has(rawType) ? rawType : 'architecture';

  const rawNodes = Array.isArray(raw.nodes) ? raw.nodes : [];
  const rawEdges = Array.isArray(raw.edges) ? [...raw.edges] : [];
  let focalCount = 0;
  const nodes: DiagramNodeSpec[] = [];
  const nodeIds = new Set<string>();

  for (let i = 0; i < rawNodes.length; i++) {
    const item = rawNodes[i] as Record<string, unknown>;
    if (!item || typeof item !== 'object') continue;
    const hasLabel = Boolean(typeof item.label === 'string' ? item.label.trim() : item.label);
    const isDisplacedEdge =
      item.type === 'edge' ||
      (!hasLabel && Boolean(item.source || item.from) && Boolean(item.target || item.to));
    if (isDisplacedEdge) {
      rawEdges.push(item);
      continue;
    }
    if (nodes.length >= 9) continue;
    const id = String(item.id || `n${nodes.length + 1}`).trim() || `n${nodes.length + 1}`;
    if (nodeIds.has(id)) continue;
    nodeIds.add(id);

    let role: DiagramNodeRole = VALID_ROLES.has(item.role as DiagramNodeRole)
      ? (item.role as DiagramNodeRole)
      : 'default';
    if (role === 'focal') {
      if (focalCount >= 2) role = 'default';
      else focalCount++;
    }

    nodes.push({
      id,
      label: String(item.label || id).slice(0, 26),
      sublabel: item.sublabel ? String(item.sublabel).slice(0, 32) : undefined,
      tag: item.tag ? String(item.tag).slice(0, 14).toUpperCase() : undefined,
      role,
      zone: item.zone ? String(item.zone).slice(0, 22) : undefined,
    });
  }

  if (nodes.length === 0) {
    nodes.push({ id: 'root', label: 'Rust Masterclass', role: 'focal', tag: 'CORE' });
    nodeIds.add('root');
  }

  const edges: DiagramEdgeSpec[] = [];
  for (let i = 0; i < rawEdges.length && edges.length < 12; i++) {
    const edge = rawEdges[i] as Record<string, unknown>;
    if (!edge || typeof edge !== 'object') continue;
    const from = String(edge.from || edge.source || '').trim();
    const to = String(edge.to || edge.target || '').trim();
    if (!nodeIds.has(from) || !nodeIds.has(to) || from === to) continue;
    const style =
      edge.style === 'dashed' || edge.style === 'accent' || edge.style === 'link'
        ? edge.style
        : 'solid';
    edges.push({
      from,
      to,
      label: edge.label ? String(edge.label).slice(0, 18) : undefined,
      style,
    });
  }

  return {
    title,
    desc,
    visualType,
    nodes,
    edges,
    callout: raw.callout ? String(raw.callout).slice(0, 110) : undefined,
  };
}

export function validateQuestionSpec(raw: Record<string, unknown>): LearnerQuestionSpec {
  const question = String(raw.question || 'Which Rust goal matches your focus?').trim().slice(0, 180);
  const context = raw.context ? String(raw.context).trim().slice(0, 200) : undefined;
  const stepHint = raw.step_hint ? String(raw.step_hint).trim().slice(0, 24) : undefined;
  const recIdx = typeof raw.recommended_index === 'number' ? raw.recommended_index : 0;

  const rawOpts = Array.isArray(raw.options) ? raw.options : [];
  const parsed: LearnerQuestionOption[] = [];
  for (let i = 0; i < Math.min(rawOpts.length, 5); i++) {
    const item = rawOpts[i];
    if (typeof item === 'string') {
      const label = item.trim().slice(0, 88);
      if (label) parsed.push({ label, recommended: i === recIdx });
    } else if (item && typeof item === 'object') {
      const obj = item as Record<string, unknown>;
      const label = String(obj.label || '').trim().slice(0, 88);
      if (label) {
        parsed.push({
          label,
          recommended: typeof obj.recommended === 'boolean' ? obj.recommended : i === recIdx,
        });
      }
    }
  }

  if (parsed.length === 0) {
    parsed.push(
      { label: 'Track A: Systems, Backend & Databases', recommended: true },
      { label: 'Track H: Functional AI Tools & Pure Core' },
    );
  } else if (!parsed.some((o) => o.recommended)) {
    const safeIdx = Math.min(Math.max(0, Math.floor(recIdx)), parsed.length - 1);
    parsed[safeIdx].recommended = true;
  }

  return {
    question,
    context,
    stepHint,
    options: parsed,
    allowFreeText: raw.allow_free_text !== false,
  };
}

export interface ToolExecutionContext {
  callId: string;
  runtime: RuntimeTutorContext;
  db?: import('sql.js').Database;
  onDiagram?: (spec: DiagramSpec) => void;
  onQuestion?: (spec: LearnerQuestionSpec) => void;
  onRoadmap?: (roadmapId: string, title: string) => void;
}

export async function executeHarnessTool(
  name: string,
  args: Record<string, unknown>,
  ctx: ToolExecutionContext,
): Promise<ToolResultRecord> {
  const { callId, runtime, db } = ctx;

  try {
    switch (name) {
      case 'get_sitemap': {
        const sitemap = buildSitemapText();
        return {
          id: callId,
          name,
          ok: true,
          summary: `${TOPICS.length} topics, ${CHAPTER_INDEX.length} chapters, ${TRACKS.length} tracks, ${QUIZ_INDEX.length} quizzes`,
          data: { sitemap },
        };
      }

      case 'search_knowledge': {
        const query = String(args.query ?? '');
        const kind = args.kind ? String(args.kind) : 'all';
        const limit = typeof args.limit === 'number' ? Math.min(20, Math.max(1, args.limit)) : 10;
        const hits = await searchKnowledgeSql(query, kind, limit, db);
        return {
          id: callId,
          name,
          ok: true,
          summary: `Found ${hits.length} SQLite matches for "${query}"`,
          data: hits.map((h) => ({
            id: h.id,
            kind: h.kind,
            title: runtime.locale === 'vi' ? h.titleVi : h.titleEn,
            summary: runtime.locale === 'vi' ? h.summaryVi : h.summaryEn,
            routeOrUrl: h.routeOrUrl,
          })),
        };
      }

      case 'get_chapter_detail': {
        const cid = String(args.chapter_id ?? runtime.activeChapterId);
        const chapter = await loadChapter(cid);
        if (!chapter) {
          return {
            id: callId,
            name,
            ok: false,
            summary: `Chapter '${cid}' not found`,
          };
        }
        return {
          id: callId,
          name,
          ok: true,
          summary: `Loaded ${chapter.id} (${chapter.sections.length} sections)`,
          data: {
            id: chapter.id,
            title: runtime.locale === 'vi' ? chapter.titleVi : chapter.titleEn,
            cargoCmd: chapter.cargoCmd,
            testCmd: chapter.testCmd,
            diagramKind: chapter.diagramKind,
            errorCodes: chapter.errorCodes,
            objectives: chapter.objectives,
            ste100Summary: chapter.ste100Summary[runtime.locale],
            sections: chapter.sections.map((s) => ({ id: s.id, title: s.title, kind: s.kind })),
          },
        };
      }

      case 'get_learner_context': {
        const [profile, activeRoadmap, notes] = await Promise.all([
          getLearnerProfile(db),
          getActiveRoadmap(db),
          listMasteryNotes(db),
        ]);
        return {
          id: callId,
          name,
          ok: true,
          summary: `Track=${profile.targetTrack}, completed=${runtime.completedChapters.length}/${CHAPTER_INDEX.length}`,
          data: {
            profile,
            activeChapterId: runtime.activeChapterId,
            activeSectionIndex: runtime.activeSectionIndex,
            completedCount: runtime.completedChapters.length,
            completedChapters: runtime.completedChapters.slice(-12),
            quizScores: runtime.quizScores,
            activeRoadmap: activeRoadmap
              ? {
                  id: activeRoadmap.roadmap.id,
                  title: activeRoadmap.roadmap.title,
                  steps: activeRoadmap.steps.map((s) => ({
                    id: s.id,
                    position: s.position,
                    phase: s.phase,
                    title: s.title,
                    status: s.status,
                    chapterId: s.chapterId,
                  })),
                }
              : null,
            masteryNotes: notes.slice(0, 10),
          },
        };
      }

      case 'update_learner_profile': {
        const patch: Parameters<typeof saveLearnerProfile>[0] = {};
        if (typeof args.target_track === 'string') patch.targetTrack = args.target_track as TrackId;
        if (typeof args.experience_level === 'string') {
          patch.experienceLevel = args.experience_level as ExperienceLevel;
        }
        if (typeof args.goals === 'string') patch.goals = args.goals;
        if (typeof args.display_name === 'string') patch.displayName = args.display_name;
        const saved = await saveLearnerProfile(patch, db);
        return {
          id: callId,
          name,
          ok: true,
          summary: `Updated profile (Track ${saved.targetTrack}, ${saved.experienceLevel})`,
          data: saved,
        };
      }

      case 'create_or_update_roadmap': {
        const profile = await getLearnerProfile(db);
        const targetTrack = (
          typeof args.target_track === 'string' ? args.target_track : profile.targetTrack
        ) as TrackId;
        const experienceLevel = (
          typeof args.experience_level === 'string'
            ? args.experience_level
            : profile.experienceLevel
        ) as ExperienceLevel;

        let saved;
        const rawSteps = Array.isArray(args.steps) ? args.steps : [];
        if (rawSteps.length > 0) {
          const validIds = new Set(CHAPTER_INDEX.map((c) => c.id));
          const steps = rawSteps.slice(0, 14).map((s) => {
            const obj = s as Record<string, unknown>;
            const cid =
              typeof obj.chapter_id === 'string' && validIds.has(obj.chapter_id)
                ? obj.chapter_id
                : null;
            return {
              phase: String(obj.phase || 'Stage I'),
              title: String(obj.title || 'Rust Milestone'),
              rationale: String(obj.rationale || ''),
              chapterId: cid,
              resourceUrl:
                typeof obj.resource_url === 'string' && obj.resource_url.startsWith('http')
                  ? obj.resource_url
                  : null,
              resourceTitle: typeof obj.resource_title === 'string' ? obj.resource_title : null,
              commandHint: typeof obj.command_hint === 'string' ? obj.command_hint : null,
              estMinutes: typeof obj.est_minutes === 'number' ? obj.est_minutes : 25,
              status: (cid && runtime.completedChapters.includes(cid)
                ? 'done'
                : 'pending') as RoadmapStepStatus,
              notes: '',
            };
          });
          saved = await saveRoadmap(
            {
              title: String(args.title || `Track ${targetTrack} Custom Roadmap`),
              targetTrack,
              experienceLevel,
              summary: String(args.summary || 'AI-tailored Rust roadmap saved to SQLite.'),
              steps,
            },
            db,
          );
        } else {
          const generated = generateSmartRoadmap({
            targetTrack,
            experienceLevel,
            goals: profile.goals,
            completedChapters: runtime.completedChapters,
            locale: runtime.locale,
          });
          if (typeof args.title === 'string' && args.title.trim()) {
            generated.title = args.title.trim();
          }
          if (typeof args.summary === 'string' && args.summary.trim()) {
            generated.summary = args.summary.trim();
          }
          saved = await saveRoadmap(generated, db);
        }

        ctx.onRoadmap?.(saved.roadmap.id, saved.roadmap.title);
        runtime.onRoadmapUpdated?.();
        return {
          id: callId,
          name,
          ok: true,
          summary: `Saved roadmap "${saved.roadmap.title}" (${saved.steps.length} steps)`,
          data: {
            roadmapId: saved.roadmap.id,
            title: saved.roadmap.title,
            stepCount: saved.steps.length,
          },
        };
      }

      case 'update_roadmap_step': {
        const stepId = String(args.step_id ?? '');
        const status = (args.status ?? 'done') as RoadmapStepStatus;
        const notes = typeof args.notes === 'string' ? args.notes : undefined;
        const ok = await updateRoadmapStepStatus(stepId, status, notes, db);
        if (ok) {
          runtime.onRoadmapUpdated?.();
        }
        return {
          id: callId,
          name,
          ok,
          summary: ok ? `Step ${stepId} -> ${status}` : `Step ${stepId} not found`,
        };
      }

      case 'run_rust_lab': {
        const rawCmdInput = Array.isArray(args.commands)
          ? args.commands
              .map((c) => String(c ?? '').trim())
              .filter(Boolean)
              .join(' && ')
          : (args.command ?? args.cmd ?? args.code ?? args.input ?? '');
        const rawCmd = String(rawCmdInput).trim();
        if (!rawCmd) {
          return {
            id: callId,
            name,
            ok: false,
            summary: 'Missing command — pass e.g. "move s1 s2 && use s1" or "borrow &mut s1"',
          };
        }
        const subCommands = rawCmd
          .split(/\s*(?:&&|;|\n)\s*/)
          .map((c) => c.replace(/^\$\s+/, '').trim())
          .filter(Boolean)
          .slice(0, 6);

        if (subCommands.length === 0) {
          return {
            id: callId,
            name,
            ok: false,
            summary: 'Missing command — pass e.g. "move s1 s2 && use s1" or "borrow &mut s1"',
          };
        }

        const requestedKind = typeof args.diagram_kind === 'string' ? args.diagram_kind : '';
        const activeKind = getChapterMeta(runtime.activeChapterId)?.diagramKind;
        const useActiveLab =
          Boolean(runtime.onRunLabCommand) && (!requestedKind || requestedKind === activeKind);

        const formatSummary = (
          ranLabel: string,
          lastErr: string | null,
          stepCount: number,
        ): string => {
          if (lastErr) {
            return stepCount > 1 ? `${ranLabel} → ${lastErr}` : lastErr;
          }
          return `Ran "${ranLabel}"`;
        };

        const ranLabel = subCommands.join(' && ');

        if (useActiveLab && runtime.onRunLabCommand) {
          const outputs: string[] = [];
          let lastError: string | null = null;
          for (const sub of subCommands) {
            const res = runtime.onRunLabCommand(sub);
            if (res.output) outputs.push(`$ ${sub}\n${res.output}`);
            if (res.error) {
              lastError = res.error;
              outputs.push(`$ ${sub}\n${res.error}`);
            }
          }
          return {
            id: callId,
            name,
            ok: !lastError,
            summary: formatSummary(ranLabel, lastError, subCommands.length),
            data: { commands: subCommands, output: outputs.join('\n'), error: lastError },
          };
        }

        const kind = (
          requestedKind || activeKind || 'ownership-move'
        ) as Parameters<typeof createLabScenario>[0];
        let st = createLabScenario(kind, runtime.activeChapterId);
        const outputs: string[] = [];
        let lastError: string | null = null;
        let lastErrorCode: string | null = null;
        for (const sub of subCommands) {
          const res = runRustLabCommand(st, sub);
          st = res.nextState;
          if (res.output) outputs.push(`$ ${sub}\n${res.output}`);
          if (res.error) {
            lastError = res.error;
            lastErrorCode = res.errorCode;
            outputs.push(`$ ${sub}\n${res.error}`);
          }
        }
        return {
          id: callId,
          name,
          ok: !lastError,
          summary: formatSummary(ranLabel, lastError, subCommands.length),
          data: {
            commands: subCommands,
            output: outputs.join('\n'),
            error: lastError,
            errorCode: lastErrorCode,
          },
        };
      }

      case 'render_diagram': {
        const spec = validateDiagramSpec(args);
        ctx.onDiagram?.(spec);
        return {
          id: callId,
          name,
          ok: true,
          summary: `Rendered ${spec.visualType} diagram (${spec.nodes.length} nodes, ${spec.edges.length} edges)`,
          data: spec,
        };
      }

      case 'record_mastery_note': {
        const rec = await addMasteryNote(
          {
            topic: String(args.topic ?? 'Rust Concept'),
            status: (args.status ?? 'learning') as 'learning' | 'mastered' | 'needs_review',
            note: String(args.note ?? ''),
            relatedChapterId:
              typeof args.related_chapter_id === 'string' ? args.related_chapter_id : null,
          },
          db,
        );
        return {
          id: callId,
          name,
          ok: true,
          summary: `Saved mastery note "${rec.topic}" (${rec.status})`,
          data: rec,
        };
      }

      case 'load_skill': {
        const sid = String(args.skill_id ?? '');
        const skill = getSkillById(sid);
        if (!skill) {
          return { id: callId, name, ok: false, summary: `Unknown skill '${sid}'` };
        }
        return {
          id: callId,
          name,
          ok: true,
          summary: `Loaded full guide for ${skill.name}`,
          data: { guide: skill.fullGuide },
        };
      }

      case 'ask_learner_question': {
        const qSpec = validateQuestionSpec(args);
        ctx.onQuestion?.(qSpec);
        return {
          id: callId,
          name,
          ok: true,
          summary: `Asked learner: "${qSpec.question}"`,
          data: qSpec,
        };
      }

      default:
        return {
          id: callId,
          name,
          ok: false,
          summary: `Unknown tool '${name}'`,
        };
    }
  } catch (err) {
    return {
      id: callId,
      name,
      ok: false,
      summary: err instanceof Error ? err.message : String(err),
    };
  }
}
