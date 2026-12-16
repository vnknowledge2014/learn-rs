<script lang="ts">
  import { onDestroy } from 'svelte';
  import type { DiagramKind } from '../../curriculum/types';
  import { ISO_TOURS } from '../../diagrams/tours';
  import type { RustLabState } from '../../rust/types';
  import { appStore } from '../../state/store.svelte';
  import OwnershipMoveIso from './OwnershipMoveIso.svelte';

  interface Props {
    kind: DiagramKind;
    labState: RustLabState;
    onRunCommand?: (cmd: string) => void;
  }

  let { kind, labState, onRunCommand }: Props = $props();

  let expandDialogEl = $state<HTMLDialogElement | null>(null);
  let isExpanded = $state<boolean>(false);

  // Tier B Auto-Tour & Beat Scrubber state (instant handover on manual input)
  let tourPlaying = $state<boolean>(false);
  let tourIndex = $state<number>(-1);
  let tourTimer: ReturnType<typeof setTimeout> | null = null;
  let lastPropKind: DiagramKind | null = null;

  let MemoryDiag = $state<typeof import('./MemoryStackHeapIso.svelte').default | null>(null);
  let BorrowDiag = $state<typeof import('./BorrowCheckerIso.svelte').default | null>(null);
  let LifetimeDiag = $state<typeof import('./LifetimesNllIso.svelte').default | null>(null);
  let IteratorDiag = $state<typeof import('./IteratorFpIso.svelte').default | null>(null);
  let AsyncDiag = $state<typeof import('./AsyncActorIso.svelte').default | null>(null);
  let AgentDiag = $state<typeof import('./AgentPureCoreIso.svelte').default | null>(null);

  const KIND_LABELS: Record<DiagramKind, { vi: string; en: string }> = {
    'memory-stack-heap': { vi: 'Mô phỏng Stack & Heap', en: 'Stack & Heap Memory' },
    'ownership-move': { vi: 'Ownership · Move vs Copy', en: 'Ownership · Move vs Copy' },
    'borrow-checker': { vi: 'Borrow Checker (&T / &mut T)', en: 'Borrow Checker (&T / &mut T)' },
    'lifetimes-nll': { vi: 'Lifetimes & NLL (E0597)', en: 'Lifetimes & NLL (E0597)' },
    'iterator-fp': { vi: 'Iterator & Two-Track Result', en: 'Iterator & Two-Track Result' },
    'async-actor-system': { vi: 'Tokio Task & Bounded mpsc', en: 'Tokio Task & Bounded mpsc' },
    'agent-pure-core': { vi: 'Lõi Thuần Hàm & Vỏ Mệnh Lệnh', en: 'Functional Core & Shell' },
  };

  const effectiveKind = $derived.by<DiagramKind>(() => {
    const act = labState.lastAction;
    if (act.startsWith('borrow') || act === 'release' || labState.lastErrorCode === 'E0502' || labState.lastErrorCode === 'E0499') {
      return 'borrow-checker';
    }
    if (act.startsWith('scope') || labState.lastErrorCode === 'E0597') {
      return 'lifetimes-nll';
    }
    if (act.startsWith('pipe')) {
      return 'iterator-fp';
    }
    if (act.startsWith('spawn') || act.startsWith('send') || act === 'poll' || act === 'backpressure') {
      return 'async-actor-system';
    }
    if (act.startsWith('step') || act.startsWith('policy') || act === 'rollback') {
      return 'agent-pure-core';
    }
    if (act.startsWith('move') || act.startsWith('clone')) {
      return 'ownership-move';
    }
    if (act.startsWith('drop') || labState.lastErrorCode === 'E0382') {
      return kind === 'memory-stack-heap' ? 'memory-stack-heap' : 'ownership-move';
    }
    return kind;
  });

  const activeTitle = $derived(KIND_LABELS[effectiveKind][appStore.locale]);
  const activeBeats = $derived(ISO_TOURS[effectiveKind] ?? []);
  const activeBeat = $derived(tourIndex >= 0 ? activeBeats[tourIndex] ?? null : null);

  function clearTourTimer() {
    if (tourTimer !== null) {
      clearTimeout(tourTimer);
      tourTimer = null;
    }
  }

  function applyBeatDeterministically(idx: number) {
    if (!onRunCommand || activeBeats.length === 0) return;
    const clamped = Math.max(0, Math.min(idx, activeBeats.length - 1));
    for (let i = 0; i <= clamped; i++) {
      onRunCommand(activeBeats[i].cmd);
    }
    tourIndex = clamped;
  }

  function scheduleNextBeat(currentIdx: number) {
    clearTourTimer();
    if (!tourPlaying || activeBeats.length === 0) return;
    const hold = activeBeats[currentIdx]?.durationMs ?? 2400;
    tourTimer = setTimeout(() => {
      if (!tourPlaying) return;
      const nextIdx = (currentIdx + 1) % activeBeats.length;
      applyBeatDeterministically(nextIdx);
      scheduleNextBeat(nextIdx);
    }, hold);
  }

  function toggleAutoTour() {
    if (!onRunCommand || activeBeats.length === 0) return;
    if (tourPlaying) {
      tourPlaying = false;
      clearTourTimer();
      return;
    }
    const startIdx = tourIndex >= 0 && tourIndex < activeBeats.length - 1 ? tourIndex + 1 : 0;
    tourPlaying = true;
    applyBeatDeterministically(startIdx);
    scheduleNextBeat(startIdx);
  }

  function scrubToBeat(idx: number) {
    tourPlaying = false;
    clearTourTimer();
    applyBeatDeterministically(idx);
  }

  function dismissTourBar() {
    tourPlaying = false;
    clearTourTimer();
    tourIndex = -1;
  }

  function handleDiagramCommand(cmd: string) {
    if (tourPlaying) {
      tourPlaying = false;
      clearTourTimer();
    }
    onRunCommand?.(cmd);
  }

  $effect(() => {
    if (lastPropKind !== null && lastPropKind !== kind) {
      tourPlaying = false;
      clearTourTimer();
      tourIndex = -1;
    }
    lastPropKind = kind;
  });

  onDestroy(() => {
    clearTourTimer();
  });

  $effect(() => {
    if (effectiveKind === 'memory-stack-heap' && !MemoryDiag) {
      import('./MemoryStackHeapIso.svelte').then((m) => (MemoryDiag = m.default));
    } else if (effectiveKind === 'borrow-checker' && !BorrowDiag) {
      import('./BorrowCheckerIso.svelte').then((m) => (BorrowDiag = m.default));
    } else if (effectiveKind === 'lifetimes-nll' && !LifetimeDiag) {
      import('./LifetimesNllIso.svelte').then((m) => (LifetimeDiag = m.default));
    } else if (effectiveKind === 'iterator-fp' && !IteratorDiag) {
      import('./IteratorFpIso.svelte').then((m) => (IteratorDiag = m.default));
    } else if (effectiveKind === 'async-actor-system' && !AsyncDiag) {
      import('./AsyncActorIso.svelte').then((m) => (AsyncDiag = m.default));
    } else if (effectiveKind === 'agent-pure-core' && !AgentDiag) {
      import('./AgentPureCoreIso.svelte').then((m) => (AgentDiag = m.default));
    }
  });

  function openExpand() {
    if (!expandDialogEl) return;
    isExpanded = true;
    if (!expandDialogEl.open) {
      expandDialogEl.showModal();
    }
  }

  function closeExpand() {
    isExpanded = false;
    if (expandDialogEl?.open) {
      expandDialogEl.close();
    }
  }

  $effect(() => {
    const dlg = expandDialogEl;
    if (!dlg) return;

    const onClose = () => {
      isExpanded = false;
    };
    dlg.addEventListener('close', onClose);

    if ('closedBy' in HTMLDialogElement.prototype) {
      return () => dlg.removeEventListener('close', onClose);
    }

    const onBackdropClick = (e: MouseEvent) => {
      if (e.target !== dlg) return;
      const rect = dlg.getBoundingClientRect();
      const inside =
        e.clientX >= rect.left &&
        e.clientX <= rect.right &&
        e.clientY >= rect.top &&
        e.clientY <= rect.bottom;
      if (!inside) dlg.close();
    };
    dlg.addEventListener('click', onBackdropClick);
    return () => {
      dlg.removeEventListener('close', onClose);
      dlg.removeEventListener('click', onBackdropClick);
    };
  });
</script>

{#snippet activeDiagram()}
  {#if effectiveKind === 'memory-stack-heap'}
    {#if MemoryDiag}
      <MemoryDiag {labState} onRunCommand={handleDiagramCommand} />
    {/if}
  {:else if effectiveKind === 'borrow-checker'}
    {#if BorrowDiag}
      <BorrowDiag {labState} onRunCommand={handleDiagramCommand} />
    {/if}
  {:else if effectiveKind === 'lifetimes-nll'}
    {#if LifetimeDiag}
      <LifetimeDiag {labState} onRunCommand={handleDiagramCommand} />
    {/if}
  {:else if effectiveKind === 'iterator-fp'}
    {#if IteratorDiag}
      <IteratorDiag {labState} onRunCommand={handleDiagramCommand} />
    {/if}
  {:else if effectiveKind === 'async-actor-system'}
    {#if AsyncDiag}
      <AsyncDiag {labState} onRunCommand={handleDiagramCommand} />
    {/if}
  {:else if effectiveKind === 'agent-pure-core'}
    {#if AgentDiag}
      <AgentDiag {labState} onRunCommand={handleDiagramCommand} />
    {/if}
  {:else}
    <OwnershipMoveIso {labState} onRunCommand={handleDiagramCommand} />
  {/if}
{/snippet}

<figure class="diagram-canvas card">
  <svg width="1" height="1" viewBox="0 0 1 1" class="visually-hidden" aria-hidden="true">
    <defs>
      <pattern id="rust-hatch" width="8" height="8" patternTransform="rotate(45)" patternUnits="userSpaceOnUse">
        <rect width="8" height="8" fill="var(--cube-side)" />
        <line x1="0" y1="0" x2="0" y2="8" stroke="var(--accent-fill)" stroke-width="2.4" />
      </pattern>
      <pattern id="rust-hatch-solid" width="8" height="8" patternTransform="rotate(45)" patternUnits="userSpaceOnUse">
        <rect width="8" height="8" fill="var(--accent-fill)" />
        <line x1="0" y1="0" x2="0" y2="8" stroke="rgba(23, 26, 31, 0.22)" stroke-width="2.2" />
      </pattern>
      <pattern id="rust-hatch-danger" width="8" height="8" patternTransform="rotate(45)" patternUnits="userSpaceOnUse">
        <rect width="8" height="8" fill="var(--danger-tint)" />
        <line x1="0" y1="0" x2="0" y2="8" stroke="var(--danger)" stroke-opacity="0.28" stroke-width="2" />
      </pattern>
    </defs>
  </svg>

  <div class="diag-bar">
    <div class="diag-bar-meta">
      <span class="diag-dot" class:err={Boolean(labState.lastErrorCode)} aria-hidden="true"></span>
      <span class="diag-bar-title">{activeTitle}</span>
      <span class="diag-bar-kind mono">{effectiveKind}</span>
    </div>

    <div class="diag-bar-actions">
      {#if onRunCommand && activeBeats.length > 0}
        <button
          type="button"
          class="diag-tour-btn"
          class:playing={tourPlaying}
          onclick={toggleAutoTour}
          aria-pressed={tourPlaying}
        >
          <span>{tourPlaying ? '⏸' : '▶'}</span>
          <span>{tourPlaying ? (appStore.locale === 'vi' ? 'Tạm dừng' : 'Pause') : 'Auto-Tour'}</span>
        </button>
      {/if}

      <button
        type="button"
        class="diag-expand-btn"
        onclick={openExpand}
        aria-label={appStore.locale === 'vi' ? 'Phóng to sơ đồ tương tác' : 'Expand interactive diagram'}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
          <path d="M9.5 2.5h4v4M13.5 2.5l-4.5 4.5M6.5 13.5h-4v-4M2.5 13.5L7 9" />
        </svg>
        <span>{appStore.locale === 'vi' ? 'Phóng to' : 'Expand'}</span>
      </button>
    </div>
  </div>

  <div class="iso-backdrop">
    {@render activeDiagram()}
  </div>

  {#if activeBeat}
    <div class="tour-strip" role="region" aria-label={appStore.locale === 'vi' ? 'Thanh bước Auto-Tour' : 'Auto-Tour Step Scrubber'}>
      <div class="tour-pills">
        {#each activeBeats as beat, idx (beat.id)}
          <button
            type="button"
            class="tour-pill mono"
            class:active={idx === tourIndex}
            onclick={() => scrubToBeat(idx)}
            aria-label={`${idx + 1}: ${beat.tag}`}
          >
            {idx + 1} · {beat.tag}
          </button>
        {/each}
      </div>
      <div class="tour-caption-row">
        <p class="tour-caption">{activeBeat.caption[appStore.locale]}</p>
        <button type="button" class="tour-close mono" onclick={dismissTourBar} aria-label={appStore.locale === 'vi' ? 'Ẩn thanh Auto-Tour' : 'Hide Auto-Tour bar'}>
          ✕
        </button>
      </div>
    </div>
  {/if}

  <figcaption class="visually-hidden">
    {appStore.locale === 'vi'
      ? `Sơ đồ isometric Rust cập nhật trực tiếp (${effectiveKind})`
      : `Live interactive Rust isometric diagram (${effectiveKind})`}
  </figcaption>
</figure>

<dialog
  bind:this={expandDialogEl}
  class="diag-lightbox"
  closedby="any"
  aria-labelledby="diag-expand-title"
>
  {#if isExpanded}
    <div class="dlb-shell">
      <header class="dlb-head">
        <div>
          <h3 id="diag-expand-title">
            {activeTitle}
          </h3>
          <p class="mono">{labState.chapterId} · {effectiveKind}</p>
        </div>
        <button type="button" class="dlb-close" onclick={closeExpand}>
          {appStore.locale === 'vi' ? 'Đóng' : 'Close'}
        </button>
      </header>
      <div class="dlb-stage">
        <div class="iso-backdrop dlb-canvas">
          {@render activeDiagram()}
        </div>
      </div>
    </div>
  {/if}
</dialog>

<style>
  .diagram-canvas {
    margin: 0;
    padding: 0;
    overflow: hidden;
    position: relative;
    display: flex;
    flex-direction: column;
  }

  .diag-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--rule);
    background: var(--paper-elevated);
    flex-wrap: wrap;
  }

  .diag-bar-meta {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    flex-wrap: wrap;
  }

  .diag-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
    flex-shrink: 0;
  }

  .diag-dot.err {
    background: var(--danger);
  }

  .diag-bar-title {
    font-size: 0.8rem;
    font-weight: 700;
    color: var(--ink);
  }

  .diag-bar-kind {
    font-size: 0.7rem;
    color: var(--muted);
    padding: 1px 6px;
    border-radius: 4px;
    border: 1px solid var(--rule);
    background: var(--paper-card);
  }

  .iso-backdrop {
    width: 100%;
    aspect-ratio: 860 / 480;
    position: relative;
    overflow: hidden;
    background-color: var(--paper);
    background-image:
      radial-gradient(circle at 50% 48%, transparent 60%, var(--paper-card) 100%),
      repeating-linear-gradient(26.565deg, var(--grid-stroke) 0 1px, transparent 1px 32px),
      repeating-linear-gradient(-26.565deg, var(--grid-stroke) 0 1px, transparent 1px 32px);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .iso-backdrop :global(.iso-svg) {
    width: 100%;
    height: 100%;
    display: block;
  }

  .iso-backdrop :global(.svg-mono) {
    font-family: var(--font-mono);
  }

  .iso-backdrop :global(.svg-sans) {
    font-family: var(--font-sans);
  }

  .iso-backdrop :global(.svg-clickable) {
    cursor: pointer;
    transition: opacity 130ms ease;
  }

  .iso-backdrop :global(.svg-clickable:hover) {
    opacity: 0.9;
  }

  .diag-bar-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .diag-tour-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--accent);
    background: var(--accent-tint);
    color: var(--accent);
    font-size: 0.74rem;
    font-weight: 700;
    cursor: pointer;
    white-space: nowrap;
  }

  .diag-tour-btn.playing {
    background: var(--accent-btn);
    border-color: var(--accent-btn);
    color: var(--accent-btn-text);
  }

  .diag-expand-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--rule-strong);
    background: var(--paper-card);
    color: var(--ink);
    font-size: 0.74rem;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .tour-strip {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 12px;
    border-top: 1px solid var(--rule);
    background: var(--paper-elevated);
  }

  .tour-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .tour-pill {
    border: 1px solid var(--rule-strong);
    background: var(--paper-card);
    color: var(--muted);
    border-radius: 5px;
    padding: 2px 8px;
    font-size: 0.7rem;
    cursor: pointer;
    white-space: nowrap;
  }

  .tour-pill.active {
    border-color: var(--accent);
    background: var(--accent-tint);
    color: var(--accent);
    font-weight: 700;
  }

  .tour-caption-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .tour-caption {
    margin: 0;
    font-size: 0.8rem;
    line-height: 1.4;
    color: var(--ink);
  }

  .tour-close {
    border: 1px solid var(--rule);
    background: var(--paper-card);
    color: var(--muted);
    border-radius: 4px;
    padding: 2px 7px;
    font-size: 0.72rem;
    cursor: pointer;
    flex-shrink: 0;
  }

  .diag-expand-btn:hover {
    color: var(--accent);
    border-color: var(--accent);
  }

  .diag-lightbox {
    margin: auto;
    padding: 0;
    width: min(1140px, 95vw);
    max-width: none;
    max-height: 92dvh;
    border: 1px solid var(--rule-strong);
    border-radius: var(--radius-lg);
    background: var(--paper-card);
    color: var(--ink);
    overflow: hidden;
  }

  .diag-lightbox::backdrop {
    background: rgba(12, 15, 18, 0.72);
    backdrop-filter: blur(4px);
  }

  .dlb-shell {
    display: flex;
    flex-direction: column;
    max-height: 92dvh;
  }

  .dlb-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 18px;
    border-bottom: 1px solid var(--rule);
    background: var(--paper-elevated);
  }

  .dlb-head h3 {
    margin: 0;
    font-size: 1rem;
    color: var(--ink);
  }

  .dlb-head p {
    margin: 2px 0 0;
    font-size: 0.78rem;
    color: var(--muted);
  }

  .dlb-close {
    padding: 5px 12px;
    border-radius: 6px;
    border: 1px solid var(--accent);
    background: var(--accent-tint);
    color: var(--accent);
    font-size: 0.8rem;
    font-weight: 600;
    white-space: nowrap;
  }

  .dlb-stage {
    padding: 16px;
    overflow: auto;
    background: var(--paper);
  }

  .dlb-canvas {
    width: 100%;
    max-width: 1060px;
    margin: 0 auto;
    border-radius: var(--radius-md);
    border: 1px solid var(--rule);
  }

  @media (max-width: 520px) {
    .diag-bar-kind {
      display: none;
    }
  }
</style>
