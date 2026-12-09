import type { Database } from 'sql.js';
import { loadGlossaryAndErrors } from '../curriculum/loader';
import { CHAPTER_INDEX, QUIZ_INDEX, TOPICS, TRACKS } from '../curriculum/meta';
import { seedKnowledgeIndex, type KnowledgeIndexRecord } from './repository';
import { getDatabase } from './sqlite';

let seededSingleton = false;

export async function buildKnowledgeRecords(): Promise<KnowledgeIndexRecord[]> {
  const [{ terms, rustcErrors }, { RUST_RESOURCES }] = await Promise.all([
    loadGlossaryAndErrors(),
    import('../curriculum/rustResources'),
  ]);

  const records: KnowledgeIndexRecord[] = [];

  for (const ch of CHAPTER_INDEX) {
    records.push({
      id: `ch:${ch.id}`,
      kind: 'chapter',
      topicId: ch.topicId,
      titleEn: ch.titleEn,
      titleVi: ch.titleVi,
      summaryEn: `${ch.cargoCmd ?? ''} ${ch.errorCodes.join(' ')}`.trim() || `Stage ${ch.stage}`,
      summaryVi: `${ch.shortTitle} — ${ch.cargoCmd ?? ''} ${ch.errorCodes.join(' ')}`.trim(),
      tags: `${ch.id} topic${ch.topicId} stage${ch.stage} ${ch.diagramKind} ${ch.errorCodes.join(' ')}`,
      routeOrUrl: `#/chapter/${ch.id}/1`,
    });
  }

  for (const t of TOPICS) {
    records.push({
      id: `topic:${t.id}`,
      kind: 'topic',
      topicId: t.id,
      titleEn: `Topic ${t.code}: ${t.titleEn}`,
      titleVi: `Chủ đề ${t.code}: ${t.titleVi}`,
      summaryEn: t.description || t.titleEn,
      summaryVi: t.description || t.titleVi,
      tags: `topic${t.id} stage${t.stage} ${t.chapterIds.join(' ')}`,
      routeOrUrl: `#/chapter/${t.chapterIds[0] ?? 'ch01'}/1`,
    });
  }

  for (const q of QUIZ_INDEX) {
    records.push({
      id: `quiz:${q.id}`,
      kind: 'quiz',
      topicId: null,
      titleEn: q.title.en,
      titleVi: q.title.vi,
      summaryEn: `Stage ${q.stage} checkpoint (${q.questionCount} questions)`,
      summaryVi: `Bài kiểm tra Chặng ${q.stage} (${q.questionCount} câu)`,
      tags: `quiz stage${q.stage} ${q.relatedChapterId}`,
      routeOrUrl: `#/quiz/${q.id}`,
    });
  }

  for (const tr of TRACKS) {
    records.push({
      id: `track:${tr.id}`,
      kind: 'track',
      topicId: null,
      titleEn: tr.title.en,
      titleVi: tr.title.vi,
      summaryEn: `${tr.subtitle.en} Capstone: ${tr.capstoneId}`,
      summaryVi: `${tr.subtitle.vi} Capstone: ${tr.capstoneId}`,
      tags: `track ${tr.id} ${tr.capstoneId} ${tr.starterCmd}`,
      routeOrUrl: '#/roadmap',
    });
  }

  for (const term of terms) {
    records.push({
      id: `gl:${term.id}`,
      kind: 'glossary',
      topicId: null,
      titleEn: `${term.en} — ${term.vi}`,
      titleVi: `${term.vi} (${term.en})`,
      summaryEn: term.note || term.category,
      summaryVi: term.note || term.category,
      tags: `glossary ${term.en} ${term.vi} ${term.category}`,
      routeOrUrl: '#/reference',
    });
  }

  for (const err of rustcErrors) {
    records.push({
      id: `err:${err.code}`,
      kind: 'error',
      topicId: null,
      titleEn: `rustc ${err.code}`,
      titleVi: `Lỗi biên dịch ${err.code}`,
      summaryEn: `${err.cause} ${err.fix}`,
      summaryVi: `${err.cause} ${err.fix}`,
      tags: `error rustc ${err.code} ${err.chapters.join(' ')}`,
      routeOrUrl: `#/chapter/${err.chapters[0] ?? 'ch06'}/1`,
    });
  }

  for (const res of RUST_RESOURCES) {
    records.push({
      id: `res:${res.id}`,
      kind: 'resource',
      topicId: null,
      titleEn: res.title,
      titleVi: res.title,
      summaryEn: `${res.summary.en} ${res.whyItMatters.en}`,
      summaryVi: `${res.summary.vi} ${res.whyItMatters.vi}`,
      tags: `${res.category} ${res.level} ${res.tracks.join(' ')}`,
      routeOrUrl: res.url,
    });
  }

  return records;
}

export async function ensureKnowledgeSeeded(customDb?: Database): Promise<void> {
  if (!customDb && seededSingleton) return;
  const db = customDb ?? (await getDatabase());
  const records = await buildKnowledgeRecords();
  await seedKnowledgeIndex(records, db);
  if (!customDb) seededSingleton = true;
}
