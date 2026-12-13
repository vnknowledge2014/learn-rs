<script lang="ts">
  import {
    getChapterMeta,
    QUIZ_INDEX,
    REPO_STATS,
    STAGES,
    TOPICS,
  } from '../curriculum/meta';
  import type { RoadmapStepRecord } from '../db/repository';
  import { appStore } from '../state/store.svelte';

  let filterText = $state('');

  const overallPercent = $derived(
    Math.round((appStore.completedChapters.length / appStore.totalChaptersCount) * 100),
  );

  const roadmapStats = $derived.by(() => {
    const rm = appStore.activeRoadmap;
    if (!rm || rm.steps.length === 0) return { done: 0, total: 0, pct: 0 };
    const done = rm.steps.filter((s) => s.status === 'done').length;
    const total = rm.steps.length;
    return { done, total, pct: Math.round((done / total) * 100) };
  });

  const roadmapPhases = $derived.by(() => {
    const rm = appStore.activeRoadmap;
    if (!rm) return [];
    const grouped: { name: string; steps: RoadmapStepRecord[] }[] = [];
    for (const s of rm.steps) {
      let bucket = grouped.find((g) => g.name === s.phase);
      if (!bucket) {
        bucket = { name: s.phase, steps: [] };
        grouped.push(bucket);
      }
      bucket.steps.push(s);
    }
    return grouped;
  });

  const showRoadmapMode = $derived(appStore.sidebarMode === 'roadmap');
  const footerDone = $derived(
    showRoadmapMode && appStore.activeRoadmap
      ? `${roadmapStats.done} / ${roadmapStats.total}`
      : `${appStore.completedChapters.length} / ${appStore.totalChaptersCount}`,
  );
  const footerPct = $derived(
    showRoadmapMode && appStore.activeRoadmap ? roadmapStats.pct : overallPercent,
  );

  const normFilter = $derived(filterText.trim().toLowerCase());

  function topicMatches(topicId: number): boolean {
    if (!normFilter) return true;
    const topic = TOPICS.find((t) => t.id === topicId);
    if (!topic) return false;
    if (
      topic.titleVi.toLowerCase().includes(normFilter) ||
      topic.titleEn.toLowerCase().includes(normFilter) ||
      topic.code.includes(normFilter)
    ) {
      return true;
    }
    return topic.chapterIds.some((cid) => chapterMatches(cid));
  }

  function chapterMatches(chapterId: string): boolean {
    if (!normFilter) return true;
    const cm = getChapterMeta(chapterId);
    if (!cm) return false;
    return (
      cm.id.toLowerCase().includes(normFilter) ||
      cm.shortTitle.toLowerCase().includes(normFilter) ||
      cm.titleVi.toLowerCase().includes(normFilter) ||
      cm.titleEn.toLowerCase().includes(normFilter) ||
      cm.errorCodes.some((e) => e.toLowerCase().includes(normFilter))
    );
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && appStore.sidebarOpen) {
      appStore.sidebarOpen = false;
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if appStore.sidebarOpen}
  <button
    type="button"
    class="drawer-backdrop"
    aria-label={appStore.locale === 'vi' ? 'Đóng thanh bên' : 'Close sidebar'}
    onclick={() => (appStore.sidebarOpen = false)}
  ></button>
{/if}

<aside
  class="sidebar"
  class:open={appStore.sidebarOpen}
  aria-label={appStore.locale === 'vi' ? 'Mục lục giáo trình' : 'Curriculum navigation'}
>
  <div class="sidebar-header">
    <div>
      <div class="sidebar-eyebrow">
        {showRoadmapMode
          ? appStore.locale === 'vi' ? 'LỘ TRÌNH CỦA TÔI' : 'MY ROADMAP'
          : appStore.locale === 'vi' ? 'MỤC LỤC GIÁO TRÌNH' : 'FULL CURRICULUM'}
      </div>
      <div class="sidebar-sub tabular">
        {#if showRoadmapMode && appStore.activeRoadmap}
          {roadmapStats.done}/{roadmapStats.total} {appStore.locale === 'vi' ? 'chặng hoàn thành' : 'steps completed'}
        {:else}
          {REPO_STATS.chapters} {appStore.locale === 'vi' ? 'chương' : 'ch'} · {REPO_STATS.topics} {appStore.locale === 'vi' ? 'chủ đề' : 'topics'} · {QUIZ_INDEX.length} quizzes
        {/if}
      </div>
    </div>
    <button
      type="button"
      class="close-mobile"
      aria-label={appStore.locale === 'vi' ? 'Đóng' : 'Close'}
      onclick={() => (appStore.sidebarOpen = false)}
    >
      ✕
    </button>
  </div>

  <div class="mode-switch" role="group" aria-label={appStore.locale === 'vi' ? 'Chế độ mục lục' : 'Sidebar mode'}>
    <button
      type="button"
      class="mode-btn"
      class:active={showRoadmapMode}
      aria-pressed={showRoadmapMode}
      onclick={() => appStore.setSidebarMode('roadmap')}
    >
      <span>{appStore.locale === 'vi' ? 'Lộ trình' : 'Roadmap'}</span>
      {#if appStore.activeRoadmap}
        <span class="mode-count mono tabular">{roadmapStats.done}/{roadmapStats.total}</span>
      {/if}
    </button>
    <button
      type="button"
      class="mode-btn"
      class:active={!showRoadmapMode}
      aria-pressed={!showRoadmapMode}
      onclick={() => appStore.setSidebarMode('catalog')}
    >
      <span>{appStore.locale === 'vi' ? `Tất cả ${REPO_STATS.chapters}` : `All ${REPO_STATS.chapters} Ch`}</span>
    </button>
  </div>

  {#if showRoadmapMode}
    <nav class="module-list" aria-label={appStore.locale === 'vi' ? 'Lộ trình học cá nhân' : 'Personalized roadmap'}>
      {#if appStore.activeRoadmap}
        {@const rm = appStore.activeRoadmap}
        <div class="rm-banner-head">
          <div class="rm-banner-title-row">
            <span class="rm-track mono">TRACK {rm.roadmap.targetTrack}</span>
            <strong class="rm-title-text">{rm.roadmap.title}</strong>
          </div>
          <button
            type="button"
            class="rm-tune-btn"
            onclick={() =>
              appStore.openAiTutor(
                appStore.locale === 'vi'
                  ? `/grill-me Hãy phỏng vấn nhanh để điều chỉnh lộ trình "${rm.roadmap.title}".`
                  : `/grill-me Interview me to refine my "${rm.roadmap.title}" roadmap.`,
              )}
          >
            {appStore.locale === 'vi' ? 'Tinh chỉnh (/grill-me)' : 'Refine (/grill-me)'}
          </button>
        </div>

        {#each roadmapPhases as phase (phase.name)}
          <div class="rm-phase-block">
            <div class="rm-phase-label">{phase.name}</div>
            <ul class="rm-step-list">
              {#each phase.steps as step (step.id)}
                {@const isDone = step.status === 'done'}
                {@const isActive =
                  Boolean(step.chapterId) &&
                  appStore.activeQuizId === null &&
                  appStore.activeChapterId === step.chapterId}
                {@const kindTag = step.chapterId ? step.chapterId : step.commandHint ? 'Cargo' : 'Docs'}
                <li class="rm-step-row" class:active={isActive} class:done={isDone}>
                  <button
                    type="button"
                    class="rm-check"
                    aria-label={`Toggle ${step.title}`}
                    onclick={() => appStore.toggleRoadmapStepDone(step.id)}
                  >
                    {#if isDone}✓{:else}{step.position}{/if}
                  </button>
                  <button
                    type="button"
                    class="rm-step-link"
                    aria-current={isActive ? 'step' : undefined}
                    onclick={() => appStore.openRoadmapStep(step)}
                  >
                    <span class="rm-step-name">{step.title}</span>
                    <span class="rm-kind mono">{kindTag}</span>
                  </button>
                </li>
              {/each}
            </ul>
          </div>
        {/each}
      {:else}
        <div class="rm-empty-card">
          <h3>{appStore.locale === 'vi' ? 'Chưa có Lộ trình cá nhân' : 'No Active Roadmap Yet'}</h3>
          <p>
            {appStore.locale === 'vi'
              ? `Phỏng vấn AI (/grill-me) hoặc chọn Nhánh A–H để sắp xếp lại ${REPO_STATS.chapters} chương theo mục tiêu của bạn.`
              : `Run /grill-me or pick a Track A–H so this sidebar structures your ${REPO_STATS.chapters} chapters.`}
          </p>
          <div class="rm-empty-actions">
            <button
              type="button"
              class="rm-cta primary"
              onclick={() =>
                appStore.openAiTutor(
                  appStore.locale === 'vi'
                    ? '/grill-me Hãy phỏng vấn tôi từng câu một (tối đa 4 câu) để thiết kế lộ trình Rust phù hợp nhất rồi lưu vào SQLite.'
                    : '/grill-me Interview me one question at a time to build and apply a custom Rust Track roadmap.',
                )}
            >
              {appStore.locale === 'vi' ? 'Phỏng vấn AI (/grill-me)' : 'AI Interview (/grill-me)'}
            </button>
            <button type="button" class="rm-cta" onclick={() => appStore.setTab('roadmap')}>
              {appStore.locale === 'vi' ? 'Chọn Nhánh A–H nhanh' : 'Quick Track Builder'}
            </button>
          </div>
        </div>
      {/if}
    </nav>
  {:else}
    <div class="cat-filter-wrap">
      <label for="sidebar-filter" class="visually-hidden">Filter chapters</label>
      <input
        id="sidebar-filter"
        type="search"
        class="cat-filter"
        bind:value={filterText}
        placeholder={appStore.locale === 'vi' ? `Lọc nhanh ${REPO_STATS.chapters} chương...` : `Filter ${REPO_STATS.chapters} chapters...`}
      />
    </div>

    <nav class="module-list" aria-label={appStore.locale === 'vi' ? `${REPO_STATS.topics} Chủ đề & ${REPO_STATS.chapters} Chương` : `${REPO_STATS.topics} Topics & ${REPO_STATS.chapters} Chapters`}>
      {#each STAGES as stage (stage.id)}
        <div class="track-label mono">{stage.code} · {stage.chapterRange}</div>
        {#each TOPICS.filter((t) => t.stage === stage.id && topicMatches(t.id)) as topic (topic.id)}
          {@const doneCount = topic.chapterIds.filter((id) => appStore.completedChapters.includes(id)).length}
          {@const isExpanded = Boolean(normFilter) || Boolean(appStore.expandedTopics[topic.id])}
          <div class="module-group">
            <button
              type="button"
              class="module-trigger"
              aria-expanded={isExpanded}
              onclick={() => appStore.toggleTopic(topic.id)}
            >
              <span class="mod-code mono">{topic.code}</span>
              <span class="mod-title">{appStore.locale === 'vi' ? topic.titleVi : topic.titleEn}</span>
              <span class="mod-count tabular">{doneCount}/{topic.chapterIds.length}</span>
            </button>

            {#if isExpanded}
              <ul class="lesson-items">
                {#each topic.chapterIds.filter(chapterMatches) as chId (chId)}
                  {@const meta = getChapterMeta(chId)}
                  {#if meta}
                    {@const isActive = appStore.activeQuizId === null && appStore.activeChapterId === chId}
                    {@const isDone = appStore.completedChapters.includes(chId)}
                    <li>
                      <button
                        type="button"
                        class="lesson-link"
                        class:active={isActive}
                        class:done={isDone}
                        aria-current={isActive ? 'step' : undefined}
                        onclick={() => appStore.openChapter(chId, 0)}
                      >
                        <span class="status-dot" aria-hidden="true">
                          {#if isDone}✓{:else if meta.isAppendix}A{:else}{meta.number}{/if}
                        </span>
                        <span class="lesson-name">
                          {appStore.locale === 'vi' ? meta.shortTitle : meta.titleEn}
                        </span>
                        {#if meta.isCapstone}
                          <span class="cap-star" title="Capstone">★</span>
                        {/if}
                      </button>
                    </li>
                  {/if}
                {/each}
              </ul>
            {/if}
          </div>
        {/each}

        {#each QUIZ_INDEX.filter((q) => q.stage === stage.id) as qz (qz.id)}
          {@const qActive = appStore.activeQuizId === qz.id}
          {@const qDone = Boolean(appStore.quizScores[qz.id])}
          <button
            type="button"
            class="quiz-pill"
            class:active={qActive}
            class:done={qDone}
            onclick={() => appStore.openQuiz(qz.id)}
          >
            <span class="mono">QUIZ</span>
            <span>{appStore.t(qz.title)}</span>
          </button>
        {/each}
      {/each}
    </nav>
  {/if}

  <div class="sidebar-footer">
    <div class="footer-row tabular">
      <span>{appStore.locale === 'vi' ? 'Tiến độ' : 'Progress'}</span>
      <span class="mono">{footerDone} ({footerPct}%)</span>
    </div>
    <div class="bar-track" aria-hidden="true">
      <div class="bar-fill" style={`width: ${footerPct}%`}></div>
    </div>
  </div>
</aside>

<style>
  .drawer-backdrop { display: none; }
  .sidebar {
    width: 304px;
    flex-shrink: 0;
    background: var(--paper-card);
    border-right: 1px solid var(--rule);
    display: flex;
    flex-direction: column;
    height: calc(100dvh - 58px);
    position: sticky;
    top: 58px;
  }

  .sidebar-header {
    padding: 12px 14px 8px;
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .sidebar-eyebrow {
    font-size: 0.72rem;
    font-weight: 800;
    letter-spacing: 0.06em;
    color: var(--accent);
  }

  .sidebar-sub {
    font-size: 0.76rem;
    color: var(--muted);
  }

  .close-mobile {
    display: none;
    border: 1px solid var(--rule-strong);
    background: var(--paper-elevated);
    border-radius: 6px;
    padding: 4px 8px;
  }

  .mode-switch {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    margin: 0 12px 8px;
    padding: 3px;
    border-radius: 8px;
    border: 1px solid var(--rule);
    background: var(--paper-elevated);
  }

  .mode-btn {
    border: 0;
    background: transparent;
    padding: 5px 8px;
    border-radius: 6px;
    font-size: 0.78rem;
    font-weight: 600;
    color: var(--muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
  }

  .mode-btn.active {
    background: var(--paper-card);
    color: var(--ink);
    border: 1px solid var(--rule-strong);
  }

  .mode-count {
    font-size: 0.7rem;
    color: var(--accent);
  }

  .cat-filter-wrap {
    padding: 0 12px 8px;
  }

  .cat-filter {
    width: 100%;
    padding: 6px 10px;
    border-radius: 7px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-elevated);
    font-size: 0.8rem;
  }

  .module-list {
    flex: 1;
    overflow-y: auto;
    padding: 0 10px 16px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .track-label {
    flex-shrink: 0;
    font-size: 0.68rem;
    font-weight: 700;
    color: var(--soft);
    padding: 10px 6px 2px;
    letter-spacing: 0.04em;
  }

  .module-group {
    flex-shrink: 0;
    border: 1px solid var(--rule);
    border-radius: var(--radius-sm);
    background: var(--paper);
    overflow: hidden;
  }

  .module-trigger {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 7px 9px;
    border: 0;
    background: transparent;
    text-align: left;
    font-size: 0.8rem;
    font-weight: 650;
  }

  .module-trigger:hover {
    background: var(--paper-elevated);
  }

  .mod-code {
    font-size: 0.7rem;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--paper-elevated);
    color: var(--accent);
    flex-shrink: 0;
  }

  .mod-title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .mod-count {
    font-size: 0.72rem;
    color: var(--muted);
    flex-shrink: 0;
  }

  .lesson-items {
    list-style: none;
    margin: 0;
    padding: 4px;
    border-top: 1px solid var(--rule);
    background: var(--paper-card);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .lesson-link {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 5px 7px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    text-align: left;
    font-size: 0.79rem;
    color: var(--muted);
  }

  .lesson-link:hover {
    background: var(--paper-elevated);
    color: var(--ink);
  }

  .lesson-link.active {
    background: var(--accent-tint);
    color: var(--accent);
    font-weight: 650;
  }

  .status-dot {
    min-width: 22px;
    height: 20px;
    border-radius: 4px;
    background: var(--paper-elevated);
    border: 1px solid var(--rule);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 0.68rem;
    font-family: var(--font-mono);
    font-weight: 700;
    flex-shrink: 0;
  }

  .lesson-link.done .status-dot {
    background: var(--sage-tint);
    border-color: var(--sage);
    color: var(--sage);
  }

  .lesson-link.active .status-dot {
    background: var(--accent-btn);
    border-color: var(--accent-btn);
    color: #ffffff;
  }

  .lesson-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cap-star {
    color: var(--accent);
    font-size: 0.75rem;
  }

  .quiz-pill {
    flex-shrink: 0;
    width: 100%;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    border-radius: 6px;
    border: 1px dashed var(--rule-strong);
    background: var(--paper-card);
    font-size: 0.76rem;
    color: var(--ink);
    text-align: left;
  }

  .quiz-pill.active {
    border-style: solid;
    border-color: var(--accent);
    background: var(--accent-tint);
    color: var(--accent);
    font-weight: 650;
  }

  .quiz-pill.done {
    border-color: var(--sage);
  }

  .rm-banner-head {
    flex-shrink: 0;
    padding: 8px 10px;
    border: 1px solid var(--rule);
    border-radius: var(--radius-sm);
    background: var(--paper-elevated);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .rm-banner-title-row {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .rm-track {
    font-size: 0.68rem;
    font-weight: 700;
    color: var(--accent);
  }

  .rm-title-text {
    font-size: 0.84rem;
    line-height: 1.3;
  }

  .rm-tune-btn {
    align-self: flex-start;
    padding: 3px 8px;
    border-radius: 5px;
    border: 1px solid var(--accent);
    background: var(--accent-tint);
    color: var(--accent);
    font-size: 0.72rem;
    font-weight: 650;
  }

  .rm-phase-block {
    flex-shrink: 0;
    margin-top: 4px;
  }

  .rm-phase-label {
    font-size: 0.71rem;
    font-weight: 700;
    color: var(--soft);
    padding: 4px 4px;
  }

  .rm-step-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .rm-step-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 6px;
    border-radius: 6px;
    border: 1px solid var(--rule);
    background: var(--paper);
  }

  .rm-step-row.active {
    border-color: var(--accent);
    background: var(--accent-tint);
  }

  .rm-check {
    width: 22px;
    height: 22px;
    border-radius: 4px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-card);
    font-size: 0.72rem;
    font-weight: 700;
    flex-shrink: 0;
  }

  .rm-step-row.done .rm-check {
    background: var(--sage-tint);
    border-color: var(--sage);
    color: var(--sage);
  }

  .rm-step-link {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    text-align: left;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: 0.78rem;
  }

  .rm-step-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rm-kind {
    font-size: 0.67rem;
    color: var(--muted);
    flex-shrink: 0;
  }

  .rm-empty-card {
    flex-shrink: 0;
    padding: 14px;
    border: 1px solid var(--rule);
    border-radius: var(--radius-md);
    background: var(--paper);
  }

  .rm-empty-card h3 {
    margin: 0 0 6px;
    font-size: 0.9rem;
  }

  .rm-empty-card p {
    margin: 0 0 10px;
    font-size: 0.8rem;
    color: var(--muted);
  }

  .rm-empty-actions {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .rm-cta {
    padding: 6px 10px;
    border-radius: 6px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-elevated);
    font-size: 0.78rem;
    font-weight: 600;
  }

  .rm-cta.primary {
    background: var(--accent-btn);
    border-color: var(--accent-btn);
    color: #ffffff;
  }

  .sidebar-footer {
    padding: 10px 14px;
    border-top: 1px solid var(--rule);
    background: var(--paper-elevated);
  }

  .footer-row {
    display: flex;
    justify-content: space-between;
    font-size: 0.76rem;
    margin-bottom: 5px;
    color: var(--muted);
  }

  .bar-track {
    height: 6px;
    border-radius: 99px;
    background: var(--rule);
    overflow: hidden;
  }

  .bar-fill {
    height: 100%;
    background: var(--accent);
    transition: width 180ms ease;
  }

  @media (max-width: 960px) {
    .drawer-backdrop {
      display: block;
      position: fixed;
      inset: 58px 0 0 0;
      background: rgba(12, 15, 18, 0.45);
      z-index: 44;
      border: 0;
    }

    .sidebar {
      position: fixed;
      top: 58px;
      left: 0;
      bottom: 0;
      z-index: 45;
      transform: translateX(-100%);
      transition: transform 180ms ease;
    }

    .sidebar.open {
      transform: translateX(0);
    }

    .close-mobile {
      display: inline-flex;
    }
  }
</style>
