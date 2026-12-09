import initSqlJs from 'sql.js';
import { describe, expect, it } from 'vitest';
import {
  addMasteryNote,
  appendChatMessage,
  createChatSession,
  deleteRoadmap,
  getActiveRoadmap,
  getAiConfig,
  getChatMessages,
  getDbStats,
  getLearnerProfile,
  listMasteryNotes,
  loadProgressFromSqlite,
  runReadOnlyPresetQuery,
  saveAiConfig,
  saveLearnerProfile,
  saveRoadmap,
  searchKnowledgeSql,
  syncProgressToSqlite,
  updateRoadmapStepStatus,
} from './repository';
import { ensureKnowledgeSeeded } from './seed';
import { createInMemoryTestDb } from './sqlite';

describe('SQLite WASM knowledge index and persistence repository', () => {
  it('seeds full curriculum knowledge index (> 900 items) and searches accurately', async () => {
    const db = await createInMemoryTestDb();
    await ensureKnowledgeSeeded(db);

    const stats = await getDbStats(db);
    expect(stats.counts.knowledgeItems).toBeGreaterThan(900);

    const e0382Hits = await searchKnowledgeSql('E0382', 'all', 10, db);
    expect(e0382Hits.length).toBeGreaterThan(0);

    const monoidHits = await searchKnowledgeSql('Monoid', 'all', 10, db);
    expect(monoidHits.length).toBeGreaterThan(0);

    const ch120Hits = await searchKnowledgeSql('ch120', 'chapter', 5, db);
    expect(ch120Hits.some((h) => h.id === 'ch:ch120')).toBe(true);
    db.close();
  });

  it('defaults AI config to strict STE100 style and round-trips learner state, roadmaps, chat, and SQLite bytes', async () => {
    const db = await createInMemoryTestDb();
    await ensureKnowledgeSeeded(db);

    const defaultCfg = await getAiConfig(db);
    expect(defaultCfg.systemStyle).toBe('ste100');
    await saveAiConfig({ ...defaultCfg, model: 'qwen3:32b' }, db);
    expect((await getAiConfig(db)).model).toBe('qwen3:32b');

    await saveLearnerProfile(
      { targetTrack: 'H', experienceLevel: 'other_lang', goals: 'Build functional AI tools' },
      db,
    );
    const profile = await getLearnerProfile(db);
    expect(profile.targetTrack).toBe('H');
    expect(profile.experienceLevel).toBe('other_lang');

    await syncProgressToSqlite(
      { ch01: [0, 1], ch06: [0] },
      ['ch01'],
      { 'stage-1': { score: 5, total: 5 } },
      db,
    );
    const progress = await loadProgressFromSqlite(db);
    expect(progress.completedChapters).toEqual(['ch01']);
    expect(progress.completedSections.ch06).toEqual([0]);
    expect(progress.quizScores['stage-1']).toEqual({ score: 5, total: 5 });

    const createdRm = await saveRoadmap(
      {
        title: 'Track H Custom Plan',
        targetTrack: 'H',
        experienceLevel: 'other_lang',
        summary: 'Pure functional agent path',
        steps: [
          {
            phase: 'Phase 1',
            title: 'Ownership & Move',
            rationale: 'Master stack vs heap',
            chapterId: 'ch06',
            resourceUrl: null,
            resourceTitle: null,
            commandHint: 'cargo run -p ch06',
            estMinutes: 35,
            status: 'pending',
            notes: '',
          },
        ],
      },
      db,
    );
    const activeRm = await getActiveRoadmap(db);
    expect(activeRm?.roadmap.id).toBe(createdRm.roadmap.id);
    expect(activeRm?.steps).toHaveLength(1);

    const stepId = activeRm!.steps[0].id;
    const updatedOk = await updateRoadmapStepStatus(stepId, 'done', 'Verified E0382', db);
    expect(updatedOk).toBe(true);
    expect((await getActiveRoadmap(db))?.steps[0].status).toBe('done');

    const session = await createChatSession('Test Chat', db);
    await appendChatMessage({ sessionId: session.id, role: 'user', content: 'Explain Move' }, db);
    await appendChatMessage(
      {
        sessionId: session.id,
        role: 'assistant',
        content: 'Move transfers Heap ownership.',
        activeSkills: ['site-curriculum', 'ste100-clarity'],
      },
      db,
    );
    const msgs = await getChatMessages(session.id, db);
    expect(msgs).toHaveLength(2);
    expect(msgs[1].activeSkills).toEqual(['site-curriculum', 'ste100-clarity']);

    await addMasteryNote(
      {
        topic: 'Borrow Checker',
        status: 'mastered',
        note: 'One &mut or many &T',
        relatedChapterId: 'ch07',
      },
      db,
    );
    const notes = await listMasteryNotes(db);
    expect(notes).toHaveLength(1);
    expect(notes[0].topic).toBe('Borrow Checker');

    const preset = await runReadOnlyPresetQuery('mastery_notes', db);
    expect(preset.rows.length).toBeGreaterThanOrEqual(1);

    // Export binary .sqlite blob and verify header + row preservation
    const exported = db.export();
    expect(new TextDecoder().decode(exported.slice(0, 16))).toBe('SQLite format 3\0');
    const SQL = await initSqlJs();
    const reopened = new SQL.Database(exported);
    expect((await listMasteryNotes(reopened)).length).toBe(1);

    await deleteRoadmap(createdRm.roadmap.id, reopened);
    expect(await getActiveRoadmap(reopened)).toBeNull();

    reopened.close();
    db.close();
  });
});
