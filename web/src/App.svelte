<script lang="ts">
  import { onMount } from 'svelte';
  import ChapterReader from './lib/components/ChapterReader.svelte';
  import ChapterStage from './lib/components/ChapterStage.svelte';
  import SearchDialog from './lib/components/SearchDialog.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import TopBar from './lib/components/TopBar.svelte';
  import { getCachedChapter, loadChapter, loadQuiz } from './lib/curriculum/loader';
  import type { ChapterFull, QuizDef } from './lib/curriculum/types';
  import { createLabScenario, runRustLabCommand } from './lib/rust/simulator';
  import type { RustLabState } from './lib/rust/types';
  import { appStore } from './lib/state/store.svelte';

  let activeChapter = $state<ChapterFull | null>(getCachedChapter(appStore.activeChapterId) ?? null);
  let activeQuiz = $state<QuizDef | null>(null);
  let labState = $state<RustLabState>(createLabScenario('memory-stack-heap', 'ch01'));

  let RoadmapComp = $state<typeof import('./lib/components/RoadmapView.svelte').default | null>(null);
  let HubComp = $state<typeof import('./lib/components/RustHubView.svelte').default | null>(null);
  let ReferenceComp = $state<typeof import('./lib/components/ReferenceView.svelte').default | null>(null);
  let SandboxComp = $state<typeof import('./lib/components/SandboxView.svelte').default | null>(null);
  let ProgressComp = $state<typeof import('./lib/components/ProgressView.svelte').default | null>(null);
  let QuizComp = $state<typeof import('./lib/components/QuizView.svelte').default | null>(null);
  let AiTutorComp = $state<typeof import('./lib/components/AiTutorDrawer.svelte').default | null>(null);

  onMount(() => {
    appStore.init();
    return () => appStore.destroy();
  });

  $effect(() => {
    const id = appStore.activeChapterId;
    const cached = getCachedChapter(id);
    if (cached) {
      activeChapter = cached;
      labState = createLabScenario(cached.diagramKind, cached.id);
    } else {
      loadChapter(id).then((loaded) => {
        if (loaded && appStore.activeChapterId === id) {
          activeChapter = loaded;
          labState = createLabScenario(loaded.diagramKind, loaded.id);
        }
      });
    }
  });

  $effect(() => {
    const qId = appStore.activeQuizId;
    if (!qId) {
      activeQuiz = null;
      return;
    }
    loadQuiz(qId).then((loaded) => {
      if (loaded && appStore.activeQuizId === qId) activeQuiz = loaded;
    });
    if (!QuizComp) {
      import('./lib/components/QuizView.svelte').then((m) => (QuizComp = m.default));
    }
  });

  $effect(() => {
    if (appStore.activeTab === 'roadmap' && !RoadmapComp) {
      import('./lib/components/RoadmapView.svelte').then((m) => (RoadmapComp = m.default));
    } else if (appStore.activeTab === 'hub' && !HubComp) {
      import('./lib/components/RustHubView.svelte').then((m) => (HubComp = m.default));
    } else if (appStore.activeTab === 'reference' && !ReferenceComp) {
      import('./lib/components/ReferenceView.svelte').then((m) => (ReferenceComp = m.default));
    } else if (appStore.activeTab === 'sandbox' && !SandboxComp) {
      import('./lib/components/SandboxView.svelte').then((m) => (SandboxComp = m.default));
    } else if (appStore.activeTab === 'progress' && !ProgressComp) {
      import('./lib/components/ProgressView.svelte').then((m) => (ProgressComp = m.default));
    }
  });

  $effect(() => {
    if (appStore.aiTutorOpen && !AiTutorComp) {
      import('./lib/components/AiTutorDrawer.svelte').then((m) => (AiTutorComp = m.default));
    }
  });

  const clampedSection = $derived(
    activeChapter
      ? Math.min(Math.max(0, appStore.activeSectionIndex), Math.max(0, activeChapter.sections.length - 1))
      : 0,
  );

  function executeLab(cmd: string): { output: string; error: string | null } {
    const res = runRustLabCommand(labState, cmd);
    labState = res.nextState;
    return { output: res.output, error: res.error };
  }

  function resetLab() {
    if (!activeChapter) return;
    labState = createLabScenario(activeChapter.diagramKind, activeChapter.id);
    appStore.announce(appStore.locale === 'vi' ? 'Đã đặt lại Rust Lab' : 'Rust Lab reset');
  }

  function selectSection(idx: number) {
    if (!activeChapter) return;
    const clamped = Math.min(Math.max(0, idx), activeChapter.sections.length - 1);
    appStore.markSectionCompleted(activeChapter.id, clampedSection, activeChapter.sections.length);
    appStore.setSection(clamped);
  }

  function prevSection() {
    if (clampedSection > 0) selectSection(clampedSection - 1);
  }

  function nextSection() {
    if (!activeChapter) return;
    appStore.markSectionCompleted(activeChapter.id, clampedSection, activeChapter.sections.length);
    if (appStore.chapterViewMode === 'step' && clampedSection + 1 < activeChapter.sections.length) {
      appStore.setSection(clampedSection + 1);
    } else {
      appStore.markChapterCompleted(activeChapter.id);
      const nextRoute = appStore.getNextRouteAfterChapter(activeChapter.id);
      if (nextRoute?.kind === 'chapter') appStore.openChapter(nextRoute.id, 0);
      else if (nextRoute?.kind === 'sandbox') appStore.openInSandbox('', nextRoute.commandHint ?? '');
      else if (nextRoute?.kind === 'roadmap') appStore.setTab('roadmap');
      else appStore.setTab('sandbox');
    }
  }

  function onGlobalKeydown(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      appStore.searchOpen = !appStore.searchOpen;
      return;
    }
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'j') {
      e.preventDefault();
      appStore.aiTutorOpen = !appStore.aiTutorOpen;
      return;
    }
    if (
      appStore.searchOpen ||
      appStore.aiTutorOpen ||
      appStore.activeTab !== 'learn' ||
      appStore.activeQuizId ||
      appStore.chapterViewMode !== 'step'
    ) {
      return;
    }
    const target = e.target as HTMLElement | null;
    const tag = target?.tagName?.toLowerCase();
    if (tag === 'input' || tag === 'textarea' || tag === 'select' || target?.isContentEditable) return;

    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      prevSection();
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      nextSection();
    }
  }
</script>

<svelte:window onkeydown={onGlobalKeydown} />

<a href="#main-content" class="skip-link">
  {appStore.locale === 'vi' ? 'Chuyển tới nội dung chính' : 'Skip to main content'}
</a>

<TopBar />

<div class="app-shell" class:tutor-open={appStore.aiTutorOpen}>
  {#if appStore.activeTab === 'learn'}
    <Sidebar />
  {/if}

  <main id="main-content" class="main-area" tabindex="-1">
    {#if appStore.activeTab === 'learn'}
      {#if appStore.activeQuizId && activeQuiz && QuizComp}
        <QuizComp quiz={activeQuiz} />
      {:else if activeChapter}
        <div class="learn-stack">
          <ChapterStage
            chapter={activeChapter}
            {labState}
            sectionIndex={clampedSection}
            onSelectSection={selectSection}
            onRunCommand={executeLab}
            onResetLab={resetLab}
          />
          <ChapterReader
            chapter={activeChapter}
            sectionIndex={clampedSection}
            onPrev={prevSection}
            onNext={nextSection}
          />
        </div>
      {:else}
        <div class="loading-box card">
          {appStore.locale === 'vi' ? 'Đang tải chương sách...' : 'Loading chapter...'}
        </div>
      {/if}
    {:else if appStore.activeTab === 'roadmap'}
      {#if RoadmapComp}<RoadmapComp />{:else}<div class="loading-box card">Loading Roadmap...</div>{/if}
    {:else if appStore.activeTab === 'hub'}
      {#if HubComp}<HubComp />{:else}<div class="loading-box card">Loading Rust Hub...</div>{/if}
    {:else if appStore.activeTab === 'sandbox' && SandboxComp}
      <SandboxComp />
    {:else if appStore.activeTab === 'reference'}
      {#if ReferenceComp}<ReferenceComp />{:else}<div class="loading-box card">Loading Reference...</div>{/if}
    {:else if appStore.activeTab === 'progress'}
      {#if ProgressComp}<ProgressComp />{:else}<div class="loading-box card">Loading Progress & SQLite...</div>{/if}
    {/if}
  </main>
</div>

{#if appStore.aiTutorOpen && AiTutorComp}
  <button
    type="button"
    class="tutor-backdrop"
    aria-label={appStore.locale === 'vi' ? 'Đóng AI Tutor' : 'Close AI Tutor'}
    onclick={() => (appStore.aiTutorOpen = false)}
  ></button>
  <AiTutorComp onRunLabCommand={appStore.activeTab === 'learn' ? executeLab : undefined} />
{/if}

<SearchDialog />

<div class="visually-hidden" aria-live="polite" aria-atomic="true">
  {appStore.announcement}
</div>

<style>
  .app-shell {
    display: flex;
    min-height: calc(100dvh - 58px);
  }

  .main-area {
    flex: 1;
    min-width: 0;
    padding: 20px 24px 40px;
    outline: none;
    transition: padding-right 180ms ease;
  }

  .learn-stack {
    max-width: 980px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .tutor-backdrop {
    display: none;
  }

  @media (min-width: 1280px) {
    .app-shell.tutor-open .main-area {
      padding-right: 452px;
    }
  }

  @media (max-width: 1279px) {
    .tutor-backdrop {
      display: block;
      position: fixed;
      inset: 58px 0 0 0;
      z-index: 47;
      border: 0;
      background: rgba(12, 15, 18, 0.42);
    }
  }

  .loading-box {
    max-width: 480px;
    margin: 40px auto;
    padding: 28px;
    text-align: center;
    color: var(--muted);
  }

  @media (max-width: 640px) {
    .main-area {
      padding: 14px 12px 28px;
    }
  }
</style>
