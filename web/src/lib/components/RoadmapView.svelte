<script lang="ts">
  import { onMount } from 'svelte';
  import { generateSmartRoadmap } from '../ai/roadmapGenerator';
  import { TRACKS } from '../curriculum/meta';
  import type { TrackId } from '../curriculum/types';
  import {
    deleteRoadmap,
    getActiveRoadmap,
    getLearnerProfile,
    listRoadmaps,
    saveLearnerProfile,
    saveRoadmap,
    setActiveRoadmap,
    updateRoadmapStepStatus,
    type ExperienceLevel,
    type RoadmapRecord,
    type RoadmapStepRecord,
    type RoadmapStepStatus,
    type RoadmapWithSteps,
  } from '../db/repository';
  import { ensureKnowledgeSeeded } from '../db/seed';
  import { appStore } from '../state/store.svelte';

  let loading = $state(true);
  let targetTrack = $state<TrackId>('A');
  let experienceLevel = $state<ExperienceLevel>('absolute_beginner');
  let goals = $state('');
  let allRoadmaps = $state<RoadmapRecord[]>([]);
  let activeData = $state<RoadmapWithSteps | null>(null);
  let lastSeenVersion = appStore.roadmapVersion;

  async function refreshFromSqlite(opts?: { switchToRoadmapMode?: boolean }) {
    const startVer = appStore.roadmapVersion;
    await ensureKnowledgeSeeded();
    appStore.markSqliteSessionLoaded();
    const [profile, list, active] = await Promise.all([
      getLearnerProfile(),
      listRoadmaps(),
      getActiveRoadmap(),
    ]);
    targetTrack = profile.targetTrack;
    experienceLevel = profile.experienceLevel;
    goals = profile.goals;
    allRoadmaps = list;
    activeData = active;
    appStore.setActiveRoadmapSnapshot(active, {
      switchToRoadmapMode: opts?.switchToRoadmapMode,
      silent: true,
    });
    lastSeenVersion = startVer;
    loading = false;
  }

  onMount(() => {
    void refreshFromSqlite();
  });

  $effect(() => {
    const ver = appStore.roadmapVersion;
    if (!loading && ver !== lastSeenVersion) {
      lastSeenVersion = ver;
      void refreshFromSqlite();
    }
  });

  async function generateAndSaveOffline() {
    await saveLearnerProfile({
      targetTrack,
      experienceLevel,
      goals,
      preferredLocale: appStore.locale,
    });
    const generated = generateSmartRoadmap({
      targetTrack,
      experienceLevel,
      goals,
      completedChapters: appStore.completedChapters,
      locale: appStore.locale,
    });
    await saveRoadmap(generated);
    await refreshFromSqlite({ switchToRoadmapMode: true });
    appStore.announce(
      appStore.locale === 'vi'
        ? 'Đã tạo và áp dụng lộ trình vào Sidebar!'
        : 'Roadmap generated and applied to sidebar!',
    );
  }

  function nextStatus(cur: RoadmapStepStatus): RoadmapStepStatus {
    if (cur === 'pending') return 'in_progress';
    if (cur === 'in_progress') return 'done';
    return 'pending';
  }

  async function cycleStepStatus(step: RoadmapStepRecord) {
    await updateRoadmapStepStatus(step.id, nextStatus(step.status));
    await refreshFromSqlite();
  }

  async function selectRoadmap(id: string) {
    await setActiveRoadmap(id);
    await refreshFromSqlite({ switchToRoadmapMode: true });
  }

  async function removeCurrentRoadmap() {
    if (!activeData) return;
    await deleteRoadmap(activeData.roadmap.id);
    await refreshFromSqlite();
  }

  function openInDynamicWorkspace() {
    if (!activeData) return;
    appStore.setActiveRoadmapSnapshot(activeData, { switchToRoadmapMode: true, silent: true });
    const firstPending =
      activeData.steps.find((s) => s.status !== 'done' && s.status !== 'skipped') ??
      activeData.steps[0];
    if (firstPending) {
      appStore.openRoadmapStep(firstPending);
    } else {
      appStore.setTab('learn');
    }
  }

  const phases = $derived.by(() => {
    if (!activeData) return [];
    const grouped: { name: string; steps: RoadmapStepRecord[] }[] = [];
    for (const s of activeData.steps) {
      let bucket = grouped.find((g) => g.name === s.phase);
      if (!bucket) {
        bucket = { name: s.phase, steps: [] };
        grouped.push(bucket);
      }
      bucket.steps.push(s);
    }
    return grouped;
  });

  const doneCount = $derived(activeData?.steps.filter((s) => s.status === 'done').length ?? 0);
  const totalCount = $derived(activeData?.steps.length ?? 0);
  const pct = $derived(totalCount > 0 ? Math.round((doneCount / totalCount) * 100) : 0);
</script>

<section class="roadmap-page">
  <header class="rm-head">
    <div class="rm-head-row">
      <div>
        <h1>{appStore.locale === 'vi' ? 'Lộ trình Học Rust Cá nhân hóa (8 Nhánh A–H)' : 'Personalized Rust Track Roadmap (Tracks A–H)'}</h1>
        <p>
          {appStore.locale === 'vi'
            ? 'Tạo tức thì ngay trên trình duyệt (offline 100%) hoặc để AI Tutor phỏng vấn (/grill-me). Mọi chặng lưu bền vững trong SQLite WASM.'
            : 'Generate offline in milliseconds or run a /grill-me interview with AI Tutor. Saved persistently in client-side SQLite.'}
        </p>
      </div>
      {#if activeData}
        <span class="rm-pct mono tabular">{pct}%</span>
      {/if}
    </div>
    {#if activeData}
      <div class="rm-overall-track" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
        <div class="rm-overall-fill" style={`width: ${pct}%`}></div>
      </div>
    {/if}
  </header>

  <section class="builder card">
    <div class="builder-grid">
      <div class="field">
        <label for="rm-track">{appStore.locale === 'vi' ? 'Nhánh mục tiêu (Track A–H)' : 'Target Track (A–H)'}</label>
        <select id="rm-track" bind:value={targetTrack}>
          {#each TRACKS as tr (tr.id)}
            <option value={tr.id}>{appStore.t(tr.title)}</option>
          {/each}
        </select>
      </div>

      <div class="field">
        <label for="rm-level">{appStore.locale === 'vi' ? 'Trình độ hiện tại' : 'Experience Level'}</label>
        <select id="rm-level" bind:value={experienceLevel}>
          <option value="absolute_beginner">
            {appStore.locale === 'vi' ? 'Chưa từng lập trình (Từ Ch 01)' : 'Absolute beginner (Start Ch 01)'}
          </option>
          <option value="other_lang">
            {appStore.locale === 'vi' ? 'Đã biết ngôn ngữ khác, mới học Rust' : 'Know another language, new to Rust'}
          </option>
          <option value="rust_basics">
            {appStore.locale === 'vi' ? 'Đã vững Ownership, đi thẳng FP & Chuyên sâu' : 'Know Ownership, advance to FP & Track'}
          </option>
        </select>
      </div>

      <div class="field field-wide">
        <label for="rm-goals">{appStore.locale === 'vi' ? 'Mục tiêu cụ thể (tùy chọn)' : 'Specific Goal (optional)'}</label>
        <input
          id="rm-goals"
          type="text"
          bind:value={goals}
          placeholder={appStore.locale === 'vi'
            ? 'Ví dụ: làm backend Tokio + Raft, tự viết LLM GRPO, hoặc dựng tác tử AI thuần hàm...'
            : 'e.g., build Tokio + Raft services, implement LLM RLVR, or Functional Agentic Studio...'}
        />
      </div>
    </div>

    <div class="builder-actions">
      <button type="button" class="btn-primary" onclick={generateAndSaveOffline}>
        {appStore.locale === 'vi' ? 'Tạo Lộ trình thông minh (Offline)' : 'Generate Smart Roadmap (Offline)'}
      </button>
      <button
        type="button"
        class="btn-secondary"
        onclick={() =>
          appStore.openAiTutor(
            appStore.locale === 'vi'
              ? `/grill-me Hãy phỏng vấn tôi từng câu một để thiết kế lộ trình Rust tối ưu (Track ${targetTrack}, level=${experienceLevel}, goal="${goals || 'master Rust'}") rồi lưu vào SQLite.`
              : `/grill-me Interview me one question at a time to tailor my Rust roadmap (Track ${targetTrack}, level=${experienceLevel}, goal="${goals || 'master Rust'}") and save to SQLite.`,
          )}
      >
        {appStore.locale === 'vi' ? 'Phỏng vấn AI (/grill-me)' : 'AI Interview (/grill-me)'}
      </button>
      {#if activeData}
        <button type="button" class="btn-secondary" onclick={openInDynamicWorkspace}>
          {appStore.locale === 'vi' ? 'Mở không gian học' : 'Open Dynamic Workspace'}
        </button>
      {/if}
    </div>
  </section>

  {#if loading}
    <div class="card empty-box">{appStore.locale === 'vi' ? 'Đang khởi tạo SQLite...' : 'Initializing SQLite...'}</div>
  {:else if !activeData}
    <div class="card empty-box">
      <h2>{appStore.locale === 'vi' ? 'Chưa có lộ trình được lưu' : 'No roadmap saved yet'}</h2>
      <p>
        {appStore.locale === 'vi'
          ? 'Chọn Nhánh A–H ở trên và bấm "Tạo Lộ trình thông minh" — hoạt động offline trong 1 giây.'
          : 'Pick a Track above and generate your roadmap offline in milliseconds.'}
      </p>
    </div>
  {:else}
    <div class="active-bar card">
      <div class="active-info">
        <h2>{activeData.roadmap.title}</h2>
        <p>{activeData.roadmap.summary}</p>
      </div>
      <div class="active-tools">
        {#if allRoadmaps.length > 1}
          <select aria-label="Switch saved roadmap" value={activeData.roadmap.id} onchange={(e) => void selectRoadmap((e.currentTarget as HTMLSelectElement).value)}>
            {#each allRoadmaps as rm (rm.id)}
              <option value={rm.id}>{rm.title}</option>
            {/each}
          </select>
        {/if}
        <button type="button" class="btn-secondary" onclick={removeCurrentRoadmap}>
          {appStore.locale === 'vi' ? 'Xóa lộ trình' : 'Delete'}
        </button>
      </div>
    </div>

    <div class="phase-list">
      {#each phases as ph (ph.name)}
        <section class="phase-card card">
          <h3 class="phase-title">{ph.name}</h3>
          <div class="step-rows">
            {#each ph.steps as step (step.id)}
              <div class="step-row" class:done={step.status === 'done'}>
                <button type="button" class="status-pill mono" onclick={() => void cycleStepStatus(step)}>
                  {step.status === 'done' ? '✓ DONE' : step.status === 'in_progress' ? '● ACTIVE' : `${step.position}. TODO`}
                </button>
                <div class="step-main">
                  <div class="step-title-row">
                    <strong>{step.title}</strong>
                    <span class="mono est">~{step.estMinutes}m</span>
                  </div>
                  <p class="step-rat">{step.rationale}</p>
                  {#if step.commandHint}
                    <code class="mono step-cmd">{step.commandHint}</code>
                  {/if}
                </div>
                <button type="button" class="btn-secondary" onclick={() => appStore.openRoadmapStep(step)}>
                  {step.chapterId ? step.chapterId : 'Open'}
                </button>
              </div>
            {/each}
          </div>
        </section>
      {/each}
    </div>
  {/if}
</section>

<style>
  .roadmap-page { max-width: 1080px; margin: 0 auto; display: flex; flex-direction: column; gap: 16px; }
  .rm-head-row { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
  .rm-head h1 { margin: 0; font-size: 1.45rem; letter-spacing: -0.02em; }
  .rm-head p { margin: 4px 0 0; font-size: 0.9rem; color: var(--muted); }
  .rm-pct { font-size: 1.4rem; font-weight: 800; color: var(--accent); }
  .rm-overall-track { height: 7px; border-radius: 99px; background: var(--rule); overflow: hidden; margin-top: 10px; }
  .rm-overall-fill { height: 100%; background: var(--accent); }
  .builder { padding: 16px 18px; display: flex; flex-direction: column; gap: 12px; }
  .builder-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
  .field { display: flex; flex-direction: column; gap: 4px; }
  .field-wide { grid-column: 1 / -1; }
  .field label { font-size: 0.78rem; font-weight: 700; color: var(--muted); }
  .field select, .field input { padding: 8px 10px; border-radius: 7px; border: 1px solid var(--rule-strong); background: var(--paper-elevated); }
  .builder-actions { display: flex; gap: 8px; flex-wrap: wrap; }
  .active-bar { padding: 14px 18px; display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  .active-info h2 { margin: 0; font-size: 1.12rem; }
  .active-info p { margin: 3px 0 0; font-size: 0.85rem; color: var(--muted); }
  .active-tools { display: flex; gap: 8px; align-items: center; }
  .active-tools select { padding: 6px 8px; border-radius: 7px; border: 1px solid var(--rule-strong); background: var(--paper-elevated); }
  .phase-list { display: flex; flex-direction: column; gap: 12px; }
  .phase-card { padding: 14px 16px; }
  .phase-title { margin: 0 0 10px; font-size: 1rem; color: var(--accent); }
  .step-rows { display: flex; flex-direction: column; gap: 8px; }
  .step-row { display: flex; align-items: flex-start; gap: 10px; padding: 10px; border-radius: 8px; border: 1px solid var(--rule); background: var(--paper); }
  .step-row.done { border-color: var(--sage); background: var(--sage-tint); }
  .status-pill { padding: 4px 8px; border-radius: 6px; border: 1px solid var(--rule-strong); background: var(--paper-card); font-size: 0.7rem; font-weight: 700; white-space: nowrap; }
  .step-main { flex: 1; min-width: 0; }
  .step-title-row { display: flex; justify-content: space-between; gap: 8px; }
  .est { font-size: 0.74rem; color: var(--muted); }
  .step-rat { margin: 4px 0; font-size: 0.83rem; color: var(--muted); }
  .step-cmd { font-size: 0.75rem; padding: 2px 6px; border-radius: 4px; background: var(--paper-elevated); }
  .empty-box { padding: 24px; text-align: center; }
  @media (max-width: 720px) { .builder-grid { grid-template-columns: 1fr; } }
</style>
