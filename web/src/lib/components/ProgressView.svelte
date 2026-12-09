<script lang="ts">
  import { onMount } from 'svelte';
  import type { SqlValue } from 'sql.js';
  import { QUIZ_INDEX, STAGES, TOPICS } from '../curriculum/meta';
  import {
    deleteMasteryNote,
    getDbStats,
    listMasteryNotes,
    runReadOnlyPresetQuery,
    syncProgressToSqlite,
    type DbStats,
    type MasteryNoteRecord,
    type PresetSqlId,
  } from '../db/repository';
  import { ensureKnowledgeSeeded } from '../db/seed';
  import { exportSqliteBytes, importSqliteBytes } from '../db/sqlite';
  import { appStore } from '../state/store.svelte';

  const overallPct = $derived(
    Math.round((appStore.completedChapters.length / appStore.totalChaptersCount) * 100),
  );

  let confirmReset = $state(false);
  let stats = $state<DbStats | null>(null);
  let masteryNotes = $state<MasteryNoteRecord[]>([]);
  let importMsg = $state<string | null>(null);
  let sqlResult = $state<{ sql: string; columns: string[]; rows: SqlValue[][] } | null>(null);
  let activePreset = $state<PresetSqlId>('roadmap_steps');

  async function refreshDbPanel() {
    await ensureKnowledgeSeeded();
    appStore.markSqliteSessionLoaded();
    await syncProgressToSqlite(
      appStore.completedSections,
      appStore.completedChapters,
      appStore.quizScores,
    );
    const [s, notes, q] = await Promise.all([
      getDbStats(),
      listMasteryNotes(),
      runReadOnlyPresetQuery(activePreset),
    ]);
    stats = s;
    masteryNotes = notes;
    sqlResult = q;
  }

  onMount(() => {
    void refreshDbPanel();
  });

  async function runPreset(id: PresetSqlId) {
    activePreset = id;
    sqlResult = await runReadOnlyPresetQuery(id);
  }

  async function handleExportSqlite() {
    const bytes = await exportSqliteBytes();
    const copy = new Uint8Array(bytes.byteLength);
    copy.set(bytes);
    const blob = new Blob([copy.buffer], { type: 'application/x-sqlite3' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `learn-rs-lab-${new Date().toISOString().slice(0, 10)}.sqlite`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  async function handleImportSqlite(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    try {
      const buf = new Uint8Array(await file.arrayBuffer());
      await importSqliteBytes(buf);
      await refreshDbPanel();
      appStore.notifyRoadmapUpdated();
      importMsg = appStore.locale === 'vi' ? 'Đã khôi phục SQLite thành công.' : 'SQLite database imported.';
    } catch (err) {
      importMsg = err instanceof Error ? err.message : String(err);
    } finally {
      input.value = '';
    }
  }

  async function removeNote(id: string) {
    await deleteMasteryNote(id);
    await refreshDbPanel();
  }
</script>

<section class="progress-page">
  <header class="pg-head">
    <div class="pg-head-row">
      <div>
        <h1>{appStore.locale === 'vi' ? 'Tiến độ Học tập & SQLite Nội bộ' : 'Learning Progress & Client SQLite'}</h1>
        <p class="pg-summary">
          {appStore.locale === 'vi'
            ? `Hoàn thành ${appStore.completedChapters.length} / ${appStore.totalChaptersCount} chương (${overallPct}%).`
            : `Completed ${appStore.completedChapters.length} of ${appStore.totalChaptersCount} chapters (${overallPct}%).`}
        </p>
      </div>
      <span class="pg-pct mono tabular">{overallPct}%</span>
    </div>
    <div class="overall-track" role="progressbar" aria-valuenow={overallPct} aria-valuemin={0} aria-valuemax={100}>
      <div class="overall-fill" style={`width: ${overallPct}%`}></div>
    </div>
  </header>

  {#each STAGES as stage (stage.id)}
    <section class="track-block">
      <h2 class="track-heading">{appStore.t(stage.title)} ({stage.chapterRange})</h2>
      <div class="track-list card">
        {#each TOPICS.filter((t) => t.stage === stage.id) as topic (topic.id)}
          {@const done = topic.chapterIds.filter((id) => appStore.completedChapters.includes(id)).length}
          {@const pct = Math.round((done / topic.chapterIds.length) * 100)}
          <div class="mod-row">
            <span class="mod-code mono tabular">{topic.code}</span>
            <div class="mod-copy">
              <h3>{appStore.locale === 'vi' ? topic.titleVi : topic.titleEn}</h3>
              <p>{topic.chapterIds[0]} .. {topic.chapterIds[topic.chapterIds.length - 1]}</p>
            </div>
            <div class="mod-meter">
              <div class="meter-meta mono tabular">
                <span>{done}/{topic.chapterIds.length}</span>
                <span>{pct}%</span>
              </div>
              <div class="bar-track" aria-hidden="true">
                <div class="bar-fill" style={`width: ${pct}%`}></div>
              </div>
            </div>
            <button type="button" class="btn-secondary" onclick={() => appStore.openChapter(topic.chapterIds[0], 0)}>
              {appStore.locale === 'vi' ? 'Mở' : 'Study'}
            </button>
          </div>
        {/each}
      </div>
    </section>
  {/each}

  <section class="quizzes-card card">
    <h2>{appStore.locale === 'vi' ? 'Điểm Checkpoint Quizzes' : 'Checkpoint Quizzes'}</h2>
    <div class="qz-grid">
      {#each QUIZ_INDEX as qz (qz.id)}
        {@const score = appStore.quizScores[qz.id]}
        <div class="qz-row">
          <div>
            <strong>{appStore.t(qz.title)}</strong>
            <div class="mono qz-score">
              {score ? `${score.score}/${score.total}` : appStore.locale === 'vi' ? 'Chưa làm' : 'Not taken'}
            </div>
          </div>
          <button type="button" class="btn-secondary" onclick={() => appStore.openQuiz(qz.id)}>
            {appStore.locale === 'vi' ? 'Làm Quiz' : 'Take Quiz'}
          </button>
        </div>
      {/each}
    </div>
  </section>

  <section class="sqlite-panel card" aria-labelledby="sqlite-panel-heading">
    <div class="sq-head">
      <div>
        <h2 id="sqlite-panel-heading">
          {appStore.locale === 'vi' ? 'Kho dữ liệu SQLite WASM (IndexedDB)' : 'Client-Side SQLite Database'}
        </h2>
        {#if stats}
          <p class="sq-meta mono tabular">
            {(stats.bytes / 1024).toFixed(1)} KB · {stats.counts.knowledgeItems} indexed · {stats.counts.roadmaps} roadmaps · {stats.counts.chatSessions} chats · {stats.counts.masteryNotes} notes
          </p>
        {/if}
      </div>
      <div class="sq-actions">
        <button type="button" class="btn-secondary" onclick={handleExportSqlite}>
          {appStore.locale === 'vi' ? 'Xuất .sqlite' : 'Export .sqlite'}
        </button>
        <label class="btn-secondary import-label">
          {appStore.locale === 'vi' ? 'Nhập .sqlite' : 'Import .sqlite'}
          <input type="file" accept=".sqlite,.db" onchange={handleImportSqlite} class="visually-hidden" />
        </label>
      </div>
    </div>

    {#if importMsg}
      <div class="sq-msg">{importMsg}</div>
    {/if}

    {#if masteryNotes.length > 0}
      <div class="notes-list">
        <h3>{appStore.locale === 'vi' ? 'Ghi chú Nắm vững (AI Tutor)' : 'AI Tutor Mastery Notes'}</h3>
        {#each masteryNotes as note (note.id)}
          <div class="note-row">
            <div>
              <strong class="mono">{note.topic}</strong>
              <span class="note-status mono">[{note.status}]</span>
              <p>{note.note}</p>
            </div>
            <button type="button" class="btn-secondary" onclick={() => void removeNote(note.id)}>✕</button>
          </div>
        {/each}
      </div>
    {/if}

    <details class="sq-inspector">
      <summary>{appStore.locale === 'vi' ? 'Kiểm tra bảng SQL nội bộ' : 'Inspect local SQL tables'}</summary>
      <div class="sq-inspector-body">
        <div class="preset-bar">
          {#each ['roadmap_steps', 'knowledge_top', 'mastery_notes', 'chapter_progress'] as pid (pid)}
            <button
              type="button"
              class="mini-pill mono"
              class:active={activePreset === pid}
              onclick={() => void runPreset(pid as PresetSqlId)}
            >
              {pid}
            </button>
          {/each}
        </div>
        {#if sqlResult}
          <code class="sql-query mono">{sqlResult.sql}</code>
          <div class="sql-table-wrap">
            <table>
              <thead>
                <tr>{#each sqlResult.columns as c (c)}<th class="mono">{c}</th>{/each}</tr>
              </thead>
              <tbody>
                {#each sqlResult.rows as row, rIdx (rIdx)}
                  <tr>{#each row as cell, cIdx (cIdx)}<td class="mono">{String(cell ?? '')}</td>{/each}</tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </div>
    </details>

    <div class="reset-row">
      {#if !confirmReset}
        <button type="button" class="btn-secondary" onclick={() => (confirmReset = true)}>
          {appStore.locale === 'vi' ? 'Đặt lại tiến độ học' : 'Reset Learning Progress'}
        </button>
      {:else}
        <button
          type="button"
          class="btn-primary"
          onclick={() => {
            appStore.resetAllProgress();
            confirmReset = false;
            void refreshDbPanel();
          }}
        >
          {appStore.locale === 'vi' ? 'Xác nhận xóa tiến độ?' : 'Confirm Reset?'}
        </button>
        <button type="button" class="btn-secondary" onclick={() => (confirmReset = false)}>
          {appStore.locale === 'vi' ? 'Hủy' : 'Cancel'}
        </button>
      {/if}
    </div>
  </section>
</section>

<style>
  .progress-page { max-width: 1080px; margin: 0 auto; display: flex; flex-direction: column; gap: 18px; }
  .pg-head-row { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
  .pg-head h1 { margin: 0; font-size: 1.45rem; }
  .pg-summary { margin: 4px 0 0; color: var(--muted); font-size: 0.9rem; }
  .pg-pct { font-size: 1.45rem; font-weight: 800; color: var(--accent); }
  .overall-track { height: 7px; border-radius: 99px; background: var(--rule); overflow: hidden; margin-top: 10px; }
  .overall-fill { height: 100%; background: var(--accent); }
  .track-heading { margin: 0 0 8px; font-size: 1.04rem; color: var(--accent); }
  .track-list { overflow: hidden; }
  .mod-row { display: flex; align-items: center; gap: 12px; padding: 10px 14px; border-top: 1px solid var(--rule); flex-wrap: wrap; }
  .mod-row:first-child { border-top: 0; }
  .mod-code { padding: 3px 7px; border-radius: 5px; background: var(--paper-elevated); font-weight: 700; font-size: 0.78rem; color: var(--accent); }
  .mod-copy { flex: 1; min-width: 220px; }
  .mod-copy h3 { margin: 0; font-size: 0.92rem; }
  .mod-copy p { margin: 2px 0 0; font-size: 0.78rem; color: var(--muted); }
  .mod-meter { min-width: 130px; }
  .meter-meta { display: flex; justify-content: space-between; font-size: 0.72rem; color: var(--muted); margin-bottom: 3px; }
  .bar-track { height: 5px; border-radius: 99px; background: var(--rule); overflow: hidden; }
  .bar-fill { height: 100%; background: var(--accent); }
  .quizzes-card, .sqlite-panel { padding: 16px 18px; display: flex; flex-direction: column; gap: 12px; }
  .quizzes-card h2, .sqlite-panel h2 { margin: 0; font-size: 1.08rem; }
  .qz-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 10px; }
  .qz-row { display: flex; justify-content: space-between; align-items: center; gap: 10px; padding: 10px; border-radius: 8px; border: 1px solid var(--rule); background: var(--paper); }
  .qz-score { font-size: 0.78rem; color: var(--accent); margin-top: 2px; }
  .sq-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; flex-wrap: wrap; }
  .sq-meta { margin: 3px 0 0; font-size: 0.76rem; color: var(--muted); }
  .sq-actions { display: flex; gap: 8px; flex-wrap: wrap; }
  .import-label { cursor: pointer; }
  .sq-msg { padding: 8px 10px; border-radius: 6px; background: var(--sage-tint); color: var(--sage); font-size: 0.84rem; }
  .notes-list { display: flex; flex-direction: column; gap: 6px; }
  .notes-list h3 { margin: 0; font-size: 0.92rem; }
  .note-row { display: flex; justify-content: space-between; align-items: flex-start; gap: 10px; padding: 8px 10px; border-radius: 7px; border: 1px solid var(--rule); background: var(--paper); }
  .note-row p { margin: 3px 0 0; font-size: 0.82rem; color: var(--muted); }
  .note-status { font-size: 0.74rem; color: var(--accent); margin-left: 6px; }
  .sq-inspector summary { cursor: pointer; font-weight: 650; font-size: 0.88rem; }
  .sq-inspector-body { margin-top: 10px; display: flex; flex-direction: column; gap: 8px; }
  .preset-bar { display: flex; gap: 6px; flex-wrap: wrap; }
  .mini-pill { padding: 4px 9px; border-radius: 6px; border: 1px solid var(--rule-strong); background: var(--paper-elevated); font-size: 0.75rem; }
  .mini-pill.active { background: var(--accent-btn); border-color: var(--accent-btn); color: #ffffff; }
  .sql-query { padding: 7px 10px; border-radius: 6px; background: var(--paper-elevated); font-size: 0.75rem; display: block; overflow-x: auto; }
  .sql-table-wrap { overflow-x: auto; border: 1px solid var(--rule); border-radius: 6px; }
  table { width: 100%; border-collapse: collapse; font-size: 0.74rem; text-align: left; }
  th, td { padding: 6px 8px; border-top: 1px solid var(--rule); }
  th { background: var(--paper-elevated); border-top: 0; }
  .reset-row { display: flex; gap: 8px; }
</style>
