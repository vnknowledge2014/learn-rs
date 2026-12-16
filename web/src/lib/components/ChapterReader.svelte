<script lang="ts">
  import type { ChapterFull } from '../curriculum/types';
  import { tokenizeRustCode } from '../rust/highlight';
  import { runRustCode, type PlaygroundResult } from '../rust/playground';
  import { appStore } from '../state/store.svelte';
  import ContentBlockRenderer from './ContentBlockRenderer.svelte';

  interface Props {
    chapter: ChapterFull;
    sectionIndex: number;
    onPrev: () => void;
    onNext: () => void;
  }

  let { chapter, sectionIndex, onPrev, onNext }: Props = $props();

  let showCrateSource = $state(false);
  let activeCrateIdx = $state(0);
  let runningCrate = $state(false);
  let crateStatus = $state('');
  let cratePlayRes = $state<PlaygroundResult | null>(null);

  $effect(() => {
    void chapter.id;
    showCrateSource = false;
    activeCrateIdx = 0;
    cratePlayRes = null;
  });

  const currentSection = $derived(chapter.sections[sectionIndex] ?? chapter.sections[0]);
  const isLastSection = $derived(sectionIndex >= chapter.sections.length - 1);
  const nextSection = $derived(chapter.sections[sectionIndex + 1]);
  const nextRoute = $derived(appStore.getNextRouteAfterChapter(chapter.id));

  const crateTabs = $derived.by(() => {
    const out: Array<{ name: string; path: string; source: string }> = [];
    if (chapter.crateSource && chapter.cratePath && chapter.crateName) {
      out.push({ name: chapter.crateName, path: chapter.cratePath, source: chapter.crateSource });
    }
    for (const c of chapter.companionCrates) {
      out.push(c);
    }
    return out;
  });

  const activeCrate = $derived(crateTabs[activeCrateIdx] ?? crateTabs[0] ?? null);

  async function runActiveCrate() {
    if (!activeCrate) return;
    if (appStore.executionEngine === 'offline') {
      appStore.openInSandbox(activeCrate.source);
      return;
    }
    runningCrate = true;
    crateStatus = '';
    cratePlayRes = await runRustCode(activeCrate.source, {
      engine: appStore.executionEngine,
      kind: 'run',
      edition: '2024',
      onProgress: (p) => {
        crateStatus = p.label;
      },
      onStatus: (txt) => {
        crateStatus = txt;
      },
    });
    crateStatus = '';
    runningCrate = false;
  }
</script>

<article class="chapter-reader">
  {#if appStore.chapterViewMode === 'step' && currentSection}
    <section class="section-card card" aria-label={currentSection.title}>
      <div class="sec-meta-row">
        <span class="sec-counter mono tabular">
          {appStore.locale === 'vi' ? 'MỤC' : 'SECTION'} {sectionIndex + 1} / {chapter.sections.length}
        </span>
        <span class="micro-badge mono">{currentSection.kind.toUpperCase()}</span>
      </div>
      <h2>{currentSection.title}</h2>
      <ContentBlockRenderer blocks={currentSection.blocks} />

      <div class="nav-actions">
        <button type="button" class="btn-secondary" disabled={sectionIndex === 0} onclick={onPrev}>
          ← {appStore.locale === 'vi' ? 'Mục trước' : 'Previous'}
        </button>

        <button type="button" class="btn-primary" onclick={onNext}>
          {#if !isLastSection && nextSection}
            {appStore.locale === 'vi' ? 'Tiếp:' : 'Next:'} {nextSection.title} →
          {:else if nextRoute?.kind === 'chapter'}
            {appStore.locale === 'vi' ? 'Hoàn thành & Sang chương kế →' : 'Complete & Next Chapter →'}
          {:else}
            {appStore.locale === 'vi' ? 'Hoàn thành & Mở Lab →' : 'Complete & Open Lab →'}
          {/if}
        </button>
      </div>
    </section>
  {:else}
    {#each chapter.sections as sec, idx (sec.id)}
      <section
        id={`sec-${idx}`}
        class="section-card card"
        class:deferred-section={idx >= 2}
        aria-label={sec.title}
      >
        <div class="sec-meta-row">
          <span class="sec-counter mono tabular">{idx + 1} / {chapter.sections.length}</span>
          <span class="micro-badge mono">{sec.kind.toUpperCase()}</span>
        </div>
        <h2>{sec.title}</h2>
        <ContentBlockRenderer blocks={sec.blocks} />
      </section>
    {/each}

    <div class="full-mode-foot">
      <button type="button" class="btn-primary" onclick={() => appStore.markChapterCompleted(chapter.id)}>
        ✓ {appStore.locale === 'vi' ? 'Đánh dấu hoàn thành chương này' : 'Mark Chapter Completed'}
      </button>
      <button type="button" class="btn-secondary" onclick={onNext}>
        {appStore.locale === 'vi' ? 'Sang chương kế tiếp →' : 'Next Chapter →'}
      </button>
    </div>
  {/if}

  {#if crateTabs.length > 0 && activeCrate}
    <section class="crate-drawer card" aria-label={appStore.locale === 'vi' ? 'Mã nguồn Cargo Crate thật' : 'Workspace Cargo Crate Source'}>
      <div class="crate-head">
        <div>
          <span class="mono crate-kicker">CARGO CRATE SOURCE · {activeCrate.path}</span>
        </div>
        <div class="crate-btns">
          <button
            type="button"
            class="btn-secondary"
            onclick={() => (showCrateSource = !showCrateSource)}
          >
            {showCrateSource
              ? appStore.locale === 'vi' ? 'Thu gọn mã crate' : 'Hide Crate Source'
              : appStore.locale === 'vi'
                ? `Xem mã thật (${activeCrate.name} · ${activeCrate.source.split('\n').length} dòng)`
                : `Inspect Crate (${activeCrate.name} · ${activeCrate.source.split('\n').length} lines)`}
          </button>
        </div>
      </div>

      {#if showCrateSource}
        {#if crateTabs.length > 1}
          <div class="crate-tab-row">
            {#each crateTabs as tab, tIdx (tab.name)}
              <button
                type="button"
                class="crate-tab mono"
                class:active={activeCrateIdx === tIdx}
                onclick={() => {
                  activeCrateIdx = tIdx;
                  cratePlayRes = null;
                }}
              >
                {tab.name}
              </button>
            {/each}
          </div>
        {/if}

        <div class="crate-actions-bar terminal-surface">
          <span class="mono">{activeCrate.path} ({activeCrate.source.split('\n').length} lines)</span>
          <div class="crate-bar-btns">
            <button type="button" class="code-btn run" disabled={runningCrate} onclick={runActiveCrate}>
              {runningCrate
                ? crateStatus || '...'
                : appStore.executionEngine === 'wasm'
                  ? appStore.locale === 'vi' ? '▶ Chạy WASM 2024' : '▶ Run WASM'
                  : appStore.executionEngine === 'cloud'
                    ? appStore.locale === 'vi' ? '▶ Chạy trên Playground' : '▶ Run on Playground'
                    : appStore.locale === 'vi' ? 'Mở trong Lab' : 'Open in Lab'}
            </button>
            <button type="button" class="code-btn" onclick={() => appStore.openInSandbox(activeCrate.source)}>
              {appStore.locale === 'vi' ? 'Mở trong Lab' : 'Open in Lab'}
            </button>
          </div>
        </div>

        <pre class="crate-pre terminal-surface mono"><code>{#each tokenizeRustCode(activeCrate.source) as tok, idx (idx)}{#if tok.kind === 'plain'}{tok.text}{:else}<span class={`tok-${tok.kind === 'comment' ? 'cm' : tok.kind === 'string' ? 'str' : tok.kind === 'lifetime' ? 'lt' : tok.kind === 'macro' ? 'mac' : tok.kind === 'keyword' ? 'kw' : tok.kind === 'type' ? 'ty' : 'num'}`}>{tok.text}</span>{/if}{/each}</code></pre>

        {#if cratePlayRes}
          <div class="play-out terminal-surface" class:err={!cratePlayRes.ok}>
            <div class="play-out-head mono">
              <span>
                {cratePlayRes.ok
                  ? cratePlayRes.engine === 'wasm'
                    ? '✓ WASM rustc 2024'
                    : '✓ Rust 2024 Playground'
                  : '✕ Compiler / Playground Output'}
              </span>
              <span>{cratePlayRes.durationMs}ms</span>
            </div>
            {#if cratePlayRes.stdout}<pre class="play-out-pre mono">{cratePlayRes.stdout}</pre>{/if}
            {#if cratePlayRes.stderr}<pre class="play-out-pre err mono">{cratePlayRes.stderr}</pre>{/if}
          </div>
        {/if}
      {/if}
    </section>
  {/if}
</article>

<style>
  .chapter-reader {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .section-card {
    padding: 20px 22px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    scroll-margin-top: 72px;
  }

  .sec-meta-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .sec-counter {
    font-size: 0.74rem;
    font-weight: 700;
    color: var(--accent);
  }

  .section-card h2 {
    margin: 0 0 4px;
    font-size: 1.24rem;
    letter-spacing: -0.015em;
  }

  .nav-actions {
    margin-top: 10px;
    padding-top: 14px;
    border-top: 1px solid var(--rule);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  .full-mode-foot {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    flex-wrap: wrap;
  }

  .crate-drawer {
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .crate-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  .crate-kicker {
    font-size: 0.76rem;
    font-weight: 700;
    color: var(--muted);
  }

  .crate-tab-row {
    display: flex;
    gap: 6px;
  }

  .crate-tab {
    padding: 4px 10px;
    border-radius: 6px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-elevated);
    font-size: 0.76rem;
  }

  .crate-tab.active {
    border-color: var(--accent);
    background: var(--accent-tint);
    color: var(--accent);
    font-weight: 700;
  }

  .crate-actions-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    font-size: 0.76rem;
    color: #9aa7b4;
    gap: 8px;
    flex-wrap: wrap;
  }

  .crate-bar-btns {
    display: flex;
    gap: 6px;
  }

  .code-btn {
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.06);
    color: #edf2f6;
    border-radius: 5px;
    padding: 3px 9px;
    font-size: 0.73rem;
    font-weight: 600;
  }

  .code-btn.run {
    background: var(--accent-btn);
    border-color: var(--accent-btn);
    color: #ffffff;
  }

  .crate-pre {
    margin: -10px 0 0;
    padding: 14px;
    max-height: 460px;
    overflow: auto;
    font-size: 0.8rem;
    line-height: 1.5;
    border-radius: 0 0 var(--radius-sm) var(--radius-sm);
    white-space: pre;
  }

  .play-out {
    padding: 10px 12px;
    border-radius: var(--radius-sm);
  }

  .play-out-head {
    display: flex;
    justify-content: space-between;
    font-size: 0.72rem;
    color: #63c795;
    margin-bottom: 4px;
  }

  .play-out.err .play-out-head {
    color: #f97066;
  }

  .play-out-pre {
    margin: 0;
    font-size: 0.78rem;
    white-space: pre-wrap;
    color: #edf2f6;
  }

  .play-out-pre.err {
    color: #fda29b;
  }
</style>
