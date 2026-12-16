<script lang="ts">
  import { getTopicMeta, REPO_STATS } from '../curriculum/meta';
  import type { ChapterFull } from '../curriculum/types';
  import type { RustLabState } from '../rust/types';
  import { appStore } from '../state/store.svelte';
  import { getReadyTeardownForChapter } from '../teardown/registry';
  import DiagramHost from './diagrams/DiagramHost.svelte';

  interface Props {
    chapter: ChapterFull;
    labState: RustLabState;
    sectionIndex: number;
    onSelectSection: (idx: number) => void;
    onRunCommand: (cmd: string) => void;
    onResetLab: () => void;
  }

  let { chapter, labState, sectionIndex, onSelectSection, onRunCommand, onResetLab }: Props = $props();

  let showSte100 = $state(true);
  let showVisualizer = $state(false);
  let showTeardown = $state(false);
  let TeardownComp = $state<typeof import('./teardown/TeardownHost.svelte').default | null>(null);
  let copiedCargo = $state(false);

  const topicMeta = $derived(getTopicMeta(chapter.topicId));
  const teardownMeta = $derived(getReadyTeardownForChapter(chapter.id));

  $effect(() => {
    void chapter.id;
    showTeardown = false;
  });

  function toggleTeardown() {
    showTeardown = !showTeardown;
    if (showTeardown && !TeardownComp) {
      void import('./teardown/TeardownHost.svelte').then((m) => (TeardownComp = m.default));
    }
  }
  const completedSet = $derived(new Set(appStore.completedSections[chapter.id] ?? []));
  const roadmapEntry = $derived(appStore.getRoadmapStepForChapter(chapter.id));
  const nextRoadmapStep = $derived(
    roadmapEntry ? appStore.getNextRoadmapStepAfter(roadmapEntry.step.id) : null,
  );

  const quickCommandsForChapter = $derived.by(() => {
    switch (chapter.diagramKind) {
      case 'memory-stack-heap':
        return ['alloc title Rust 2024', 'let score:i32 = 99', 'drop title', 'reset'];
      case 'ownership-move':
        return ['move s1 s2', 'use s1', 'clone s2 s3', 'reset'];
      case 'borrow-checker':
        return ['borrow &s1', 'borrow &mut s1', 'release', 'rustc --explain E0502'];
      case 'lifetimes-nll':
        return ['scope shrink', 'scope expand', 'rustc --explain E0597'];
      case 'iterator-fp':
        return ['pipe run', 'pipe filter', 'pipe toggle-err'];
      case 'async-actor-system':
        return ['send jobA', 'send jobB', 'send jobC', 'poll'];
      case 'agent-pure-core':
        return ['step ApplyEdit', 'policy ask', 'policy deny', 'rollback'];
    }
  });

  async function copyCargoCmd() {
    if (!chapter.cargoCmd) return;
    try {
      await navigator.clipboard.writeText(`cd code && ${chapter.cargoCmd}`);
      copiedCargo = true;
      setTimeout(() => (copiedCargo = false), 1600);
    } catch {
      // ignore
    }
  }

  function jumpToSection(idx: number) {
    onSelectSection(idx);
    if (appStore.chapterViewMode === 'full' && typeof document !== 'undefined') {
      document.getElementById(`sec-${idx}`)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
  }
</script>

<div class="chapter-stage">
  {#if roadmapEntry}
    {@const rmStep = roadmapEntry.step}
    <aside class="rm-context-strip" aria-label={appStore.locale === 'vi' ? 'Ngữ cảnh lộ trình cá nhân' : 'Personalized roadmap context'}>
      <div class="rmc-main">
        <div class="rmc-meta mono tabular">
          {rmStep.phase} · {appStore.locale === 'vi' ? 'Chặng' : 'Step'} {roadmapEntry.index + 1}/{roadmapEntry.total}
        </div>
        {#if rmStep.rationale}
          <p class="rmc-why">{rmStep.rationale}</p>
        {/if}
      </div>
      <div class="rmc-actions">
        {#if rmStep.commandHint}
          <button type="button" class="rmc-btn" onclick={() => appStore.openInSandbox('', rmStep.commandHint!)}>
            Lab
          </button>
        {/if}
        {#if nextRoadmapStep}
          <button type="button" class="rmc-btn primary" onclick={() => appStore.openRoadmapStep(nextRoadmapStep)}>
            {appStore.locale === 'vi' ? 'Chặng tiếp theo →' : 'Next Step →'}
          </button>
        {/if}
      </div>
    </aside>
  {/if}

  <header class="chapter-header card">
    <div class="ch-head-top">
      <div class="crumb-row">
        <span class="module-chip mono">STAGE {chapter.stage}</span>
        {#if topicMeta}
          <span class="crumb-text">
            {appStore.locale === 'vi' ? `Chủ đề ${topicMeta.code}: ${topicMeta.titleVi}` : `Topic ${topicMeta.code}: ${topicMeta.titleEn}`}
          </span>
        {/if}
        <span class="crumb-dot" aria-hidden="true">·</span>
        <span class="crumb-lesson mono">
          {chapter.isAppendix ? 'APPENDIX A' : `CH ${chapter.number} / ${REPO_STATS.chapters}`}
        </span>
      </div>

      <div class="ch-mode-pills">
        <button
          type="button"
          class="mini-toggle"
          class:active={appStore.chapterViewMode === 'step'}
          onclick={() => (appStore.chapterViewMode = 'step')}
        >
          {appStore.locale === 'vi' ? 'Từng mục' : 'Step'}
        </button>
        <button
          type="button"
          class="mini-toggle"
          class:active={appStore.chapterViewMode === 'full'}
          onclick={() => (appStore.chapterViewMode = 'full')}
        >
          {appStore.locale === 'vi' ? 'Đọc liền mạch' : 'Full Book'}
        </button>
      </div>
    </div>

    <h1>{appStore.locale === 'vi' ? chapter.titleVi : chapter.titleEn}</h1>

    <div class="ch-toolbar">
      {#if chapter.cargoCmd}
        <button type="button" class="cmd-chip mono" onclick={copyCargoCmd}>
          {copiedCargo ? '✓ Copied' : `cd code && ${chapter.cargoCmd}`}
        </button>
      {/if}
      {#if chapter.testCmd}
        <code class="cmd-chip mono muted">{chapter.testCmd}</code>
      {/if}
      {#each chapter.errorCodes.slice(0, 4) as errCode, idx (`${idx}:${errCode}`)}
        <button
          type="button"
          class="err-chip mono"
          onclick={() => appStore.openReference('errors')}
        >
          {errCode}
        </button>
      {/each}

      <div class="ch-actions-right">
        <button
          type="button"
          class="action-pill"
          class:active={showSte100}
          onclick={() => (showSte100 = !showSte100)}
        >
          80% STE100
        </button>
        <button
          type="button"
          class="action-pill"
          class:active={showVisualizer}
          onclick={() => (showVisualizer = !showVisualizer)}
        >
          {appStore.locale === 'vi' ? 'Mô phỏng Isometric' : 'Isometric Lab'}
        </button>
        {#if teardownMeta}
          <button
            type="button"
            class="action-pill"
            class:active={showTeardown}
            onclick={toggleTeardown}
          >
            {appStore.locale === 'vi' ? '3D Cutaway' : '3D Cutaway'}
          </button>
        {/if}
        <button
          type="button"
          class="action-pill accent"
          onclick={() =>
            appStore.openAiTutor(
              appStore.locale === 'vi'
                ? `/ste Hãy tóm tắt chương ${chapter.id} theo quy tắc 80% ASD-STE100 (câu ngắn, chủ động, tối đa 25 từ/câu) và kiểm chứng bằng \`run_rust_lab\`.`
                : `/ste Summarize chapter ${chapter.id} in 80% ASD-STE100 style and demonstrate a mental-model command via \`run_rust_lab\`.`,
            )}
        >
          {appStore.locale === 'vi' ? 'Hỏi AI (STE100)' : 'Ask AI (STE100)'}
        </button>
      </div>
    </div>
  </header>

  {#if showSte100}
    <section class="ste-card card" aria-label="80% ASD-STE100 Quick Summary">
      <div class="ste-head">
        <span class="ste-kicker mono">80% ASD-STE100 · KARPATHY CLARITY CARD</span>
        <span class="ste-sub">
          {appStore.locale === 'vi' ? 'Cô đọng, chủ động, 1 ý/câu' : 'Active voice, 1 idea/sentence'}
        </span>
      </div>
      <ul class="ste-list">
        {#each chapter.ste100Summary[appStore.locale] as line, idx (idx)}
          <li>{line}</li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if showTeardown && teardownMeta}
    {#if TeardownComp}
      <TeardownComp meta={teardownMeta} initialChapterId={chapter.id} />
    {:else}
      <div class="card" style="padding: 16px; font-size: 0.84rem; color: var(--muted);">
        {appStore.locale === 'vi' ? 'Đang nạp mô phỏng 3D Cutaway...' : 'Loading 3D Cutaway simulator...'}
      </div>
    {/if}
  {/if}

  {#if showVisualizer}
    <div class="vis-drawer">
      <DiagramHost kind={chapter.diagramKind} {labState} {onRunCommand} />
      <div class="vis-quick-bar">
        {#each quickCommandsForChapter as qcmd, idx (`${idx}:${qcmd}`)}
          <button type="button" class="vis-cmd mono" onclick={() => onRunCommand(qcmd)}>
            ▶ {qcmd}
          </button>
        {/each}
        <button type="button" class="vis-cmd" onclick={onResetLab}>
          {appStore.locale === 'vi' ? 'Đặt lại Lab' : 'Reset'}
        </button>
      </div>
    </div>
  {/if}

  <section class="stepper card" aria-label={appStore.locale === 'vi' ? 'Các phần trong chương' : 'In this chapter'}>
    <div class="stepper-head">
      <span class="stepper-kicker">
        {appStore.chapterViewMode === 'step'
          ? appStore.locale === 'vi' ? 'CẤU TRÚC CHƯƠNG NÀY' : 'IN THIS CHAPTER'
          : appStore.locale === 'vi' ? 'CẤU TRÚC CHƯƠNG · NHẢY NHANH' : 'CHAPTER OUTLINE · QUICK JUMP'}
      </span>
      <span class="stepper-meta">
        {#if appStore.chapterViewMode === 'step'}
          <span class="kbd-hint-inline mono">← →</span>
          <span class="mono tabular">{sectionIndex + 1} / {chapter.sections.length}</span>
        {:else}
          <span class="mono tabular">
            {chapter.sections.length} {appStore.locale === 'vi' ? 'phần' : 'sections'}
          </span>
        {/if}
      </span>
    </div>

    <div class="stepper-track">
      {#each chapter.sections as sec, idx (sec.id)}
        {@const active = idx === sectionIndex}
        {@const done = completedSet.has(idx)}
        <button
          type="button"
          class="stepper-node"
          class:active
          class:done
          aria-current={appStore.chapterViewMode === 'step' && active ? 'step' : undefined}
          onclick={() => jumpToSection(idx)}
        >
          <span class="node-circle mono">{done ? '✓' : idx + 1}</span>
          <span class="node-title">{sec.title}</span>
        </button>
      {/each}
    </div>
  </section>
</div>

<style>
  .chapter-stage {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .rm-context-strip {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px;
    padding: 10px 14px;
    border: 1px solid var(--accent-tint-strong);
    border-left: 3px solid var(--accent);
    border-radius: var(--radius-md);
    background: var(--paper-card);
  }

  .rmc-main {
    min-width: 0;
    flex: 1;
  }

  .rmc-meta {
    font-size: 0.74rem;
    font-weight: 700;
    color: var(--accent);
  }

  .rmc-why {
    margin: 2px 0 0;
    font-size: 0.82rem;
    color: var(--muted);
  }

  .rmc-actions {
    display: flex;
    gap: 6px;
  }

  .rmc-btn {
    padding: 4px 10px;
    border-radius: 6px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-elevated);
    font-size: 0.78rem;
    font-weight: 600;
  }

  .rmc-btn.primary {
    background: var(--accent-btn);
    border-color: var(--accent-btn);
    color: #ffffff;
  }

  .chapter-header {
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .ch-head-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  .crumb-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 0.8rem;
    color: var(--muted);
  }

  .module-chip {
    padding: 2px 7px;
    border-radius: 4px;
    background: var(--accent-tint);
    color: var(--accent);
    font-weight: 700;
    font-size: 0.72rem;
  }

  .ch-mode-pills {
    display: inline-flex;
    padding: 2px;
    border-radius: 7px;
    border: 1px solid var(--rule);
    background: var(--paper-elevated);
  }

  .mini-toggle {
    border: 0;
    background: transparent;
    padding: 3px 9px;
    border-radius: 5px;
    font-size: 0.76rem;
    font-weight: 600;
    color: var(--muted);
  }

  .mini-toggle.active {
    background: var(--paper-card);
    color: var(--ink);
    border: 1px solid var(--rule-strong);
  }

  .chapter-header h1 {
    margin: 0;
    font-size: 1.45rem;
    line-height: 1.3;
    letter-spacing: -0.02em;
  }

  .ch-toolbar {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .cmd-chip {
    padding: 4px 9px;
    border-radius: 6px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-elevated);
    font-size: 0.75rem;
    color: var(--ink);
    max-width: 100%;
    overflow-wrap: anywhere;
  }

  .cmd-chip.muted {
    color: var(--muted);
  }

  .err-chip {
    padding: 3px 8px;
    border-radius: 6px;
    border: 1px solid var(--danger);
    background: var(--danger-tint);
    color: var(--danger);
    font-size: 0.74rem;
    font-weight: 700;
  }

  .ch-actions-right {
    margin-left: auto;
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .action-pill {
    padding: 4px 10px;
    border-radius: 6px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-elevated);
    font-size: 0.76rem;
    font-weight: 650;
    color: var(--ink);
  }

  .action-pill.active {
    border-color: var(--accent);
    background: var(--accent-tint);
    color: var(--accent);
  }

  .action-pill.accent {
    background: var(--accent-btn);
    border-color: var(--accent-btn);
    color: #ffffff;
  }

  .ste-card {
    padding: 12px 16px;
    border-left: 3px solid var(--accent);
  }

  .ste-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 6px;
    flex-wrap: wrap;
  }

  .ste-kicker {
    font-size: 0.72rem;
    font-weight: 800;
    color: var(--accent);
    letter-spacing: 0.03em;
  }

  .ste-sub {
    font-size: 0.74rem;
    color: var(--muted);
  }

  .ste-list {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 0.88rem;
  }

  .vis-drawer {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .vis-quick-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
  }

  .vis-cmd {
    padding: 5px 11px;
    border-radius: 6px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-card);
    font-size: 0.77rem;
    font-weight: 600;
    line-height: 1.3;
  }

  .vis-cmd:hover {
    border-color: var(--accent);
    color: var(--accent);
  }

  .stepper {
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .stepper-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 0.76rem;
    color: var(--muted);
  }

  .stepper-kicker {
    font-weight: 800;
    letter-spacing: 0.04em;
    color: var(--soft);
  }

  .stepper-meta {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .kbd-hint-inline {
    padding: 1px 6px;
    border-radius: 4px;
    border: 1px solid var(--rule);
    background: var(--paper-elevated);
    font-size: 0.72rem;
  }

  .stepper-track {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    padding-bottom: 2px;
  }

  .stepper-node {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 6px 10px;
    border-radius: 8px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-elevated);
    font-size: 0.8rem;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .stepper-node.active {
    border-color: var(--accent);
    background: var(--accent-tint);
    color: var(--accent);
    font-weight: 700;
  }

  .stepper-node.done .node-circle {
    background: var(--sage-tint);
    color: var(--sage);
    border-color: var(--sage);
  }

  .node-circle {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    border: 1px solid var(--rule-strong);
    background: var(--paper-card);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 0.7rem;
    font-weight: 700;
  }

  .node-title {
    max-width: 210px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  @media (max-width: 640px) {
    .ch-actions-right {
      margin-left: 0;
    }
  }
</style>
