import type { Database, SqlValue } from 'sql.js';
import type {
  AiConfig,
  ChatMessageRecord,
  DiagramSpec,
  LearnerQuestionSpec,
  ToolCallRecord,
  ToolResultRecord,
} from '../ai/types';
import type { TrackId } from '../curriculum/types';
import { getDatabase, persistNow, schedulePersist } from './sqlite';

export type ExperienceLevel = 'absolute_beginner' | 'other_lang' | 'rust_basics';

export interface LearnerProfileRecord {
  id: string;
  displayName: string;
  targetTrack: TrackId;
  experienceLevel: ExperienceLevel;
  goals: string;
  preferredLocale: 'vi' | 'en';
  updatedAt: string;
}

export interface RoadmapRecord {
  id: string;
  title: string;
  targetTrack: TrackId;
  experienceLevel: ExperienceLevel;
  summary: string;
  active: boolean;
  createdAt: string;
  updatedAt: string;
}

export type RoadmapStepStatus = 'pending' | 'in_progress' | 'done' | 'skipped';

export interface RoadmapStepRecord {
  id: string;
  roadmapId: string;
  position: number;
  phase: string;
  title: string;
  rationale: string;
  chapterId: string | null;
  resourceUrl: string | null;
  resourceTitle: string | null;
  commandHint: string | null;
  estMinutes: number;
  status: RoadmapStepStatus;
  notes: string;
}

export interface RoadmapWithSteps {
  roadmap: RoadmapRecord;
  steps: RoadmapStepRecord[];
}

export interface ChatSessionRecord {
  id: string;
  title: string;
  createdAt: string;
  updatedAt: string;
}

export interface MasteryNoteRecord {
  id: string;
  topic: string;
  status: 'learning' | 'mastered' | 'needs_review';
  note: string;
  relatedChapterId: string | null;
  updatedAt: string;
}

export interface KnowledgeIndexRecord {
  id: string;
  kind: 'chapter' | 'topic' | 'quiz' | 'glossary' | 'error' | 'track' | 'resource';
  topicId: number | null;
  titleEn: string;
  titleVi: string;
  summaryEn: string;
  summaryVi: string;
  tags: string;
  routeOrUrl: string;
}

export interface DbStats {
  bytes: number;
  counts: {
    chapters: number;
    quizzes: number;
    roadmaps: number;
    roadmapSteps: number;
    chatSessions: number;
    chatMessages: number;
    masteryNotes: number;
    knowledgeItems: number;
  };
}

function nowIso(): string {
  return new Date().toISOString();
}

function makeId(prefix: string): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return `${prefix}_${crypto.randomUUID().slice(0, 8)}`;
  }
  return `${prefix}_${Math.random().toString(36).slice(2, 10)}`;
}

async function resolveDb(customDb?: Database): Promise<{ db: Database; managed: boolean }> {
  if (customDb) return { db: customDb, managed: false };
  return { db: await getDatabase(), managed: true };
}

function queryRows<T extends Record<string, SqlValue>>(
  db: Database,
  sql: string,
  params: SqlValue[] = [],
): T[] {
  const stmt = db.prepare(sql);
  try {
    if (params.length > 0) stmt.bind(params);
    const out: T[] = [];
    while (stmt.step()) {
      out.push(stmt.getAsObject() as T);
    }
    return out;
  } finally {
    stmt.free();
  }
}

function safeJsonParse<T>(raw: unknown, fallback: T): T {
  if (typeof raw !== 'string' || !raw) return fallback;
  try {
    return JSON.parse(raw) as T;
  } catch {
    return fallback;
  }
}

// ---------------------------------------------------------------------------
// Knowledge Index
// ---------------------------------------------------------------------------

export async function seedKnowledgeIndex(
  items: KnowledgeIndexRecord[],
  customDb?: Database,
): Promise<void> {
  const { db, managed } = await resolveDb(customDb);
  db.run('BEGIN TRANSACTION;');
  try {
    const stmt = db.prepare(`
      INSERT OR REPLACE INTO knowledge_index
      (id, kind, topic_id, title_en, title_vi, summary_en, summary_vi, tags, route_or_url)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
    `);
    try {
      for (const item of items) {
        stmt.run([
          item.id,
          item.kind,
          item.topicId,
          item.titleEn,
          item.titleVi,
          item.summaryEn,
          item.summaryVi,
          item.tags,
          item.routeOrUrl,
        ]);
      }
    } finally {
      stmt.free();
    }
    db.run('COMMIT;');
  } catch (err) {
    db.run('ROLLBACK;');
    throw err;
  }
  if (managed) schedulePersist();
}

export async function searchKnowledgeSql(
  query: string,
  kind?: string,
  limit = 12,
  customDb?: Database,
): Promise<KnowledgeIndexRecord[]> {
  const { db } = await resolveDb(customDb);
  const terms = query
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter((t) => t.length > 0)
    .slice(0, 6);

  const clauses: string[] = [];
  const params: SqlValue[] = [];

  if (kind && kind !== 'all') {
    clauses.push('kind = ?');
    params.push(kind);
  }

  for (const term of terms) {
    const pat = `%${term}%`;
    clauses.push(
      '(LOWER(title_en) LIKE ? OR LOWER(title_vi) LIKE ? OR LOWER(summary_en) LIKE ? OR LOWER(summary_vi) LIKE ? OR LOWER(tags) LIKE ? OR LOWER(route_or_url) LIKE ?)',
    );
    params.push(pat, pat, pat, pat, pat, pat);
  }

  const where = clauses.length > 0 ? `WHERE ${clauses.join(' AND ')}` : '';
  params.push(limit);

  const rows = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT id, kind, topic_id, title_en, title_vi, summary_en, summary_vi, tags, route_or_url
     FROM knowledge_index
     ${where}
     ORDER BY CASE kind WHEN 'chapter' THEN 1 WHEN 'error' THEN 2 WHEN 'track' THEN 3 WHEN 'glossary' THEN 4 WHEN 'topic' THEN 5 ELSE 6 END, id
     LIMIT ?`,
    params,
  );

  return rows.map((r) => ({
    id: String(r.id),
    kind: String(r.kind) as KnowledgeIndexRecord['kind'],
    topicId: r.topic_id === null ? null : Number(r.topic_id),
    titleEn: String(r.title_en),
    titleVi: String(r.title_vi),
    summaryEn: String(r.summary_en),
    summaryVi: String(r.summary_vi),
    tags: String(r.tags ?? ''),
    routeOrUrl: String(r.route_or_url),
  }));
}

// ---------------------------------------------------------------------------
// Learner Profile
// ---------------------------------------------------------------------------

export async function getLearnerProfile(customDb?: Database): Promise<LearnerProfileRecord> {
  const { db } = await resolveDb(customDb);
  const rows = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT id, display_name, target_track, experience_level, goals, preferred_locale, updated_at
     FROM learner_profile WHERE id = 'default' LIMIT 1`,
  );

  if (rows.length === 0) {
    return {
      id: 'default',
      displayName: 'Learner',
      targetTrack: 'A',
      experienceLevel: 'absolute_beginner',
      goals: '',
      preferredLocale: 'vi',
      updatedAt: nowIso(),
    };
  }

  const r = rows[0];
  return {
    id: String(r.id),
    displayName: String(r.display_name),
    targetTrack: String(r.target_track) as TrackId,
    experienceLevel: String(r.experience_level) as ExperienceLevel,
    goals: String(r.goals ?? ''),
    preferredLocale: r.preferred_locale === 'en' ? 'en' : 'vi',
    updatedAt: String(r.updated_at),
  };
}

export async function saveLearnerProfile(
  patch: Partial<Omit<LearnerProfileRecord, 'id' | 'updatedAt'>>,
  customDb?: Database,
): Promise<LearnerProfileRecord> {
  const { db, managed } = await resolveDb(customDb);
  const current = await getLearnerProfile(db);
  const next: LearnerProfileRecord = {
    ...current,
    ...patch,
    id: 'default',
    updatedAt: nowIso(),
  };

  db.run(
    `INSERT OR REPLACE INTO learner_profile
     (id, display_name, target_track, experience_level, goals, preferred_locale, updated_at)
     VALUES (?, ?, ?, ?, ?, ?, ?)`,
    [
      next.id,
      next.displayName,
      next.targetTrack,
      next.experienceLevel,
      next.goals,
      next.preferredLocale,
      next.updatedAt,
    ],
  );
  if (managed) schedulePersist();
  return next;
}

// ---------------------------------------------------------------------------
// Progress Synchronization
// ---------------------------------------------------------------------------

export async function syncProgressToSqlite(
  completedSections: Record<string, number[]>,
  completedChapters: string[],
  quizScores: Record<string, { score: number; total: number }>,
  customDb?: Database,
): Promise<void> {
  const { db, managed } = await resolveDb(customDb);
  const ts = nowIso();
  const allChapterIds = new Set([...Object.keys(completedSections), ...completedChapters]);

  db.run('BEGIN TRANSACTION;');
  try {
    db.run('DELETE FROM chapter_progress;');
    const cStmt = db.prepare(
      `INSERT INTO chapter_progress (chapter_id, completed_sections_json, is_completed, updated_at) VALUES (?, ?, ?, ?)`,
    );
    try {
      for (const cid of allChapterIds) {
        cStmt.run([
          cid,
          JSON.stringify(completedSections[cid] ?? []),
          completedChapters.includes(cid) ? 1 : 0,
          ts,
        ]);
      }
    } finally {
      cStmt.free();
    }

    db.run('DELETE FROM quiz_attempts;');
    const qStmt = db.prepare(
      `INSERT INTO quiz_attempts (quiz_id, score, total, attempted_at) VALUES (?, ?, ?, ?)`,
    );
    try {
      for (const [qid, res] of Object.entries(quizScores)) {
        qStmt.run([qid, res.score, res.total, ts]);
      }
    } finally {
      qStmt.free();
    }
    db.run('COMMIT;');
  } catch (err) {
    db.run('ROLLBACK;');
    throw err;
  }
  if (managed) schedulePersist();
}

export async function loadProgressFromSqlite(customDb?: Database): Promise<{
  completedSections: Record<string, number[]>;
  completedChapters: string[];
  quizScores: Record<string, { score: number; total: number }>;
}> {
  const { db } = await resolveDb(customDb);
  const chapterRows = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT chapter_id, completed_sections_json, is_completed FROM chapter_progress`,
  );
  const quizRows = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT quiz_id, score, total FROM quiz_attempts`,
  );

  const completedSections: Record<string, number[]> = {};
  const completedChapters: string[] = [];
  for (const r of chapterRows) {
    const cid = String(r.chapter_id);
    completedSections[cid] = safeJsonParse<number[]>(r.completed_sections_json, []);
    if (Number(r.is_completed) === 1) completedChapters.push(cid);
  }

  const quizScores: Record<string, { score: number; total: number }> = {};
  for (const r of quizRows) {
    quizScores[String(r.quiz_id)] = {
      score: Number(r.score),
      total: Number(r.total),
    };
  }

  return { completedSections, completedChapters, quizScores };
}

// ---------------------------------------------------------------------------
// Dynamic Roadmaps
// ---------------------------------------------------------------------------

function mapRoadmapRow(r: Record<string, SqlValue>): RoadmapRecord {
  return {
    id: String(r.id),
    title: String(r.title),
    targetTrack: String(r.target_track) as TrackId,
    experienceLevel: String(r.experience_level) as ExperienceLevel,
    summary: String(r.summary ?? ''),
    active: Number(r.active) === 1,
    createdAt: String(r.created_at),
    updatedAt: String(r.updated_at),
  };
}

function mapStepRow(r: Record<string, SqlValue>): RoadmapStepRecord {
  return {
    id: String(r.id),
    roadmapId: String(r.roadmap_id),
    position: Number(r.position),
    phase: String(r.phase),
    title: String(r.title),
    rationale: String(r.rationale),
    chapterId: r.chapter_id ? String(r.chapter_id) : null,
    resourceUrl: r.resource_url ? String(r.resource_url) : null,
    resourceTitle: r.resource_title ? String(r.resource_title) : null,
    commandHint: r.command_hint ? String(r.command_hint) : null,
    estMinutes: Number(r.est_minutes ?? 25),
    status: String(r.status) as RoadmapStepStatus,
    notes: String(r.notes ?? ''),
  };
}

export async function listRoadmaps(customDb?: Database): Promise<RoadmapRecord[]> {
  const { db } = await resolveDb(customDb);
  const rows = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT * FROM roadmaps ORDER BY active DESC, updated_at DESC`,
  );
  return rows.map(mapRoadmapRow);
}

export async function getActiveRoadmap(customDb?: Database): Promise<RoadmapWithSteps | null> {
  const { db } = await resolveDb(customDb);
  const rmRows = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT * FROM roadmaps ORDER BY active DESC, updated_at DESC LIMIT 1`,
  );
  if (rmRows.length === 0) return null;
  const roadmap = mapRoadmapRow(rmRows[0]);
  const stepRows = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT * FROM roadmap_steps WHERE roadmap_id = ? ORDER BY position ASC`,
    [roadmap.id],
  );
  return { roadmap, steps: stepRows.map(mapStepRow) };
}

export async function saveRoadmap(
  input: {
    id?: string;
    title: string;
    targetTrack: TrackId;
    experienceLevel: ExperienceLevel;
    summary: string;
    steps: Omit<RoadmapStepRecord, 'id' | 'roadmapId' | 'position'>[];
  },
  customDb?: Database,
): Promise<RoadmapWithSteps> {
  const { db, managed } = await resolveDb(customDb);
  const id = input.id?.trim() || makeId('rm');
  const ts = nowIso();

  db.run('BEGIN TRANSACTION;');
  try {
    db.run('UPDATE roadmaps SET active = 0;');
    db.run(
      `INSERT OR REPLACE INTO roadmaps
       (id, title, target_track, experience_level, summary, active, created_at, updated_at)
       VALUES (?, ?, ?, ?, ?, 1, COALESCE((SELECT created_at FROM roadmaps WHERE id = ?), ?), ?)`,
      [id, input.title, input.targetTrack, input.experienceLevel, input.summary, id, ts, ts],
    );

    db.run(`DELETE FROM roadmap_steps WHERE roadmap_id = ?`, [id]);
    const stepStmt = db.prepare(`
      INSERT INTO roadmap_steps
      (id, roadmap_id, position, phase, title, rationale, chapter_id, resource_url, resource_title, command_hint, est_minutes, status, notes)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
    `);
    try {
      input.steps.forEach((s, idx) => {
        stepStmt.run([
          makeId('rms'),
          id,
          idx + 1,
          s.phase,
          s.title,
          s.rationale,
          s.chapterId ?? null,
          s.resourceUrl ?? null,
          s.resourceTitle ?? null,
          s.commandHint ?? null,
          s.estMinutes ?? 25,
          s.status ?? 'pending',
          s.notes ?? '',
        ]);
      });
    } finally {
      stepStmt.free();
    }
    db.run('COMMIT;');
  } catch (err) {
    db.run('ROLLBACK;');
    throw err;
  }

  if (managed) await persistNow();
  return (await getActiveRoadmap(db))!;
}

export async function setActiveRoadmap(roadmapId: string, customDb?: Database): Promise<void> {
  const { db, managed } = await resolveDb(customDb);
  db.run('BEGIN TRANSACTION;');
  try {
    db.run('UPDATE roadmaps SET active = 0;');
    db.run('UPDATE roadmaps SET active = 1, updated_at = ? WHERE id = ?;', [nowIso(), roadmapId]);
    db.run('COMMIT;');
  } catch (err) {
    db.run('ROLLBACK;');
    throw err;
  }
  if (managed) schedulePersist();
}

export async function updateRoadmapStepStatus(
  stepId: string,
  status: RoadmapStepStatus,
  notes?: string,
  customDb?: Database,
): Promise<boolean> {
  const { db, managed } = await resolveDb(customDb);
  const existing = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT id, roadmap_id, notes FROM roadmap_steps WHERE id = ? LIMIT 1`,
    [stepId],
  );
  if (existing.length === 0) return false;
  const nextNotes = notes !== undefined ? notes : String(existing[0].notes ?? '');
  db.run(`UPDATE roadmap_steps SET status = ?, notes = ? WHERE id = ?`, [status, nextNotes, stepId]);
  db.run(`UPDATE roadmaps SET updated_at = ? WHERE id = ?`, [nowIso(), existing[0].roadmap_id]);
  if (managed) schedulePersist();
  return true;
}

export async function deleteRoadmap(roadmapId: string, customDb?: Database): Promise<void> {
  const { db, managed } = await resolveDb(customDb);
  db.run('PRAGMA foreign_keys = ON;');
  db.run(`DELETE FROM roadmaps WHERE id = ?`, [roadmapId]);
  const remaining = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT id FROM roadmaps ORDER BY updated_at DESC LIMIT 1`,
  );
  if (remaining.length > 0) {
    db.run(`UPDATE roadmaps SET active = 1 WHERE id = ?`, [remaining[0].id]);
  }
  if (managed) schedulePersist();
}

// ---------------------------------------------------------------------------
// Chat Sessions & Messages
// ---------------------------------------------------------------------------

export async function listChatSessions(customDb?: Database): Promise<ChatSessionRecord[]> {
  const { db } = await resolveDb(customDb);
  const rows = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT id, title, created_at, updated_at FROM chat_sessions ORDER BY updated_at DESC`,
  );
  return rows.map((r) => ({
    id: String(r.id),
    title: String(r.title),
    createdAt: String(r.created_at),
    updatedAt: String(r.updated_at),
  }));
}

export async function createChatSession(title: string, customDb?: Database): Promise<ChatSessionRecord> {
  const { db, managed } = await resolveDb(customDb);
  const id = makeId('chat');
  const ts = nowIso();
  db.run(`INSERT INTO chat_sessions (id, title, created_at, updated_at) VALUES (?, ?, ?, ?)`, [
    id,
    title,
    ts,
    ts,
  ]);
  if (managed) schedulePersist();
  return { id, title, createdAt: ts, updatedAt: ts };
}

export async function getChatMessages(
  sessionId: string,
  customDb?: Database,
): Promise<ChatMessageRecord[]> {
  const { db } = await resolveDb(customDb);
  const rows = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT * FROM chat_messages WHERE session_id = ? ORDER BY created_at ASC`,
    [sessionId],
  );
  return rows.map((r) => ({
    id: String(r.id),
    sessionId: String(r.session_id),
    role: String(r.role) as ChatMessageRecord['role'],
    content: String(r.content),
    toolCalls: safeJsonParse<ToolCallRecord[] | undefined>(r.tool_calls_json, undefined),
    toolResults: safeJsonParse<ToolResultRecord[] | undefined>(r.tool_results_json, undefined),
    diagramSpec: safeJsonParse<DiagramSpec | undefined>(r.diagram_spec_json, undefined),
    questionSpec: safeJsonParse<LearnerQuestionSpec | undefined>(r.question_spec_json, undefined),
    activeSkills: safeJsonParse<string[] | undefined>(r.active_skills_json, undefined),
    createdAt: String(r.created_at),
  }));
}

export async function appendChatMessage(
  msg: Omit<ChatMessageRecord, 'id' | 'createdAt'> & { id?: string; createdAt?: string },
  customDb?: Database,
): Promise<ChatMessageRecord> {
  const { db, managed } = await resolveDb(customDb);
  const record: ChatMessageRecord = {
    id: msg.id ?? makeId('msg'),
    sessionId: msg.sessionId,
    role: msg.role,
    content: msg.content,
    toolCalls: msg.toolCalls,
    toolResults: msg.toolResults,
    diagramSpec: msg.diagramSpec,
    questionSpec: msg.questionSpec,
    activeSkills: msg.activeSkills,
    createdAt: msg.createdAt ?? nowIso(),
  };

  db.run(
    `INSERT INTO chat_messages
     (id, session_id, role, content, tool_calls_json, tool_results_json, diagram_spec_json, question_spec_json, active_skills_json, created_at)
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
    [
      record.id,
      record.sessionId,
      record.role,
      record.content,
      record.toolCalls ? JSON.stringify(record.toolCalls) : null,
      record.toolResults ? JSON.stringify(record.toolResults) : null,
      record.diagramSpec ? JSON.stringify(record.diagramSpec) : null,
      record.questionSpec ? JSON.stringify(record.questionSpec) : null,
      record.activeSkills ? JSON.stringify(record.activeSkills) : null,
      record.createdAt,
    ],
  );
  db.run(`UPDATE chat_sessions SET updated_at = ? WHERE id = ?`, [record.createdAt, record.sessionId]);
  if (managed) await persistNow();
  return record;
}

export async function deleteChatSession(sessionId: string, customDb?: Database): Promise<void> {
  const { db, managed } = await resolveDb(customDb);
  db.run('PRAGMA foreign_keys = ON;');
  db.run(`DELETE FROM chat_sessions WHERE id = ?`, [sessionId]);
  if (managed) schedulePersist();
}

// ---------------------------------------------------------------------------
// Mastery Notes
// ---------------------------------------------------------------------------

export async function listMasteryNotes(customDb?: Database): Promise<MasteryNoteRecord[]> {
  const { db } = await resolveDb(customDb);
  const rows = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT * FROM mastery_notes ORDER BY updated_at DESC`,
  );
  return rows.map((r) => ({
    id: String(r.id),
    topic: String(r.topic),
    status: String(r.status) as MasteryNoteRecord['status'],
    note: String(r.note),
    relatedChapterId: r.related_chapter_id ? String(r.related_chapter_id) : null,
    updatedAt: String(r.updated_at),
  }));
}

export async function addMasteryNote(
  note: Omit<MasteryNoteRecord, 'id' | 'updatedAt'>,
  customDb?: Database,
): Promise<MasteryNoteRecord> {
  const { db, managed } = await resolveDb(customDb);
  const rec: MasteryNoteRecord = {
    ...note,
    id: makeId('note'),
    updatedAt: nowIso(),
  };
  db.run(
    `INSERT INTO mastery_notes (id, topic, status, note, related_chapter_id, updated_at) VALUES (?, ?, ?, ?, ?, ?)`,
    [rec.id, rec.topic, rec.status, rec.note, rec.relatedChapterId, rec.updatedAt],
  );
  if (managed) schedulePersist();
  return rec;
}

export async function deleteMasteryNote(id: string, customDb?: Database): Promise<void> {
  const { db, managed } = await resolveDb(customDb);
  db.run(`DELETE FROM mastery_notes WHERE id = ?`, [id]);
  if (managed) schedulePersist();
}

// ---------------------------------------------------------------------------
// AI Config
// ---------------------------------------------------------------------------

export const DEFAULT_AI_CONFIG: AiConfig = {
  providerMode: 'ollama-local',
  baseUrl: 'http://127.0.0.1:11434',
  model: 'gemma4:31b-cloud',
  apiKey: '',
  sessionOnlyKey: false,
  systemStyle: 'ste100',
  temperature: 0.25,
  enabledSkills: ['diagram-design', 'tech-me', 'site-curriculum', 'ste100-clarity', 'grill-me'],
};

export async function getAiConfig(customDb?: Database): Promise<AiConfig> {
  const { db } = await resolveDb(customDb);
  const rows = queryRows<Record<string, SqlValue>>(
    db,
    `SELECT * FROM ai_config WHERE id = 'default' LIMIT 1`,
  );
  if (rows.length === 0) return { ...DEFAULT_AI_CONFIG };
  const r = rows[0];
  return {
    providerMode: String(r.provider_mode) as AiConfig['providerMode'],
    baseUrl: String(r.base_url),
    model: String(r.model),
    apiKey: String(r.api_key ?? ''),
    sessionOnlyKey: false,
    systemStyle: (String(r.system_style) as AiConfig['systemStyle']) || 'ste100',
    temperature: Number(r.temperature ?? 0.25),
    enabledSkills: safeJsonParse<string[]>(r.enabled_skills_json, DEFAULT_AI_CONFIG.enabledSkills),
  };
}

export async function saveAiConfig(cfg: AiConfig, customDb?: Database): Promise<void> {
  const { db, managed } = await resolveDb(customDb);
  const persistedKey = cfg.sessionOnlyKey ? '' : cfg.apiKey;
  db.run(
    `INSERT OR REPLACE INTO ai_config
     (id, provider_mode, base_url, model, api_key, system_style, temperature, enabled_skills_json, updated_at)
     VALUES ('default', ?, ?, ?, ?, ?, ?, ?, ?)`,
    [
      cfg.providerMode,
      cfg.baseUrl.trim(),
      cfg.model.trim(),
      persistedKey,
      cfg.systemStyle,
      cfg.temperature,
      JSON.stringify(cfg.enabledSkills),
      nowIso(),
    ],
  );
  if (managed) await persistNow();
}

// ---------------------------------------------------------------------------
// Database Inspection & Safe Read-Only Queries
// ---------------------------------------------------------------------------

export async function getDbStats(customDb?: Database): Promise<DbStats> {
  const { db } = await resolveDb(customDb);
  const countTable = (table: string): number => {
    const res = db.exec(`SELECT COUNT(*) FROM ${table};`);
    return Number(res[0]?.values?.[0]?.[0] ?? 0);
  };
  return {
    bytes: db.export().byteLength,
    counts: {
      chapters: countTable('chapter_progress'),
      quizzes: countTable('quiz_attempts'),
      roadmaps: countTable('roadmaps'),
      roadmapSteps: countTable('roadmap_steps'),
      chatSessions: countTable('chat_sessions'),
      chatMessages: countTable('chat_messages'),
      masteryNotes: countTable('mastery_notes'),
      knowledgeItems: countTable('knowledge_index'),
    },
  };
}

export type PresetSqlId = 'roadmap_steps' | 'knowledge_top' | 'mastery_notes' | 'chapter_progress';

export async function runReadOnlyPresetQuery(
  presetId: PresetSqlId,
  customDb?: Database,
): Promise<{ sql: string; columns: string[]; rows: SqlValue[][] }> {
  const { db } = await resolveDb(customDb);
  const queries: Record<PresetSqlId, string> = {
    roadmap_steps:
      'SELECT position, phase, title, status, chapter_id, est_minutes FROM roadmap_steps ORDER BY position ASC LIMIT 15;',
    knowledge_top:
      'SELECT id, kind, topic_id, title_en, route_or_url FROM knowledge_index ORDER BY kind, id LIMIT 18;',
    mastery_notes:
      'SELECT topic, status, note, related_chapter_id, updated_at FROM mastery_notes ORDER BY updated_at DESC LIMIT 15;',
    chapter_progress:
      'SELECT chapter_id, is_completed, completed_sections_json, updated_at FROM chapter_progress ORDER BY updated_at DESC LIMIT 15;',
  };
  const sql = queries[presetId];
  const res = db.exec(sql);
  if (res.length === 0) {
    return { sql, columns: [], rows: [] };
  }
  return { sql, columns: res[0].columns, rows: res[0].values };
}
