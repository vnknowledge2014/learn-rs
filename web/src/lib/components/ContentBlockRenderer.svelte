<script lang="ts">
  import type { ContentBlock } from '../curriculum/types';
  import { tokenizeRustCode } from '../rust/highlight';
  import { runRustCode, type PlaygroundResult } from '../rust/playground';
  import type { WasmRustcProgress } from '../rust/wasmRustcHelpers';
  import { appStore } from '../state/store.svelte';
  import ContentBlockRenderer from './ContentBlockRenderer.svelte';
  import AsciiDynamicDiagram from './diagrams/AsciiDynamicDiagram.svelte';
  import InlineNodesRenderer from './InlineNodesRenderer.svelte';

  interface Props {
    blocks: ContentBlock[];
  }

  let { blocks }: Props = $props();

  let copiedIndex = $state<number | null>(null);
  let runningIndex = $state<number | null>(null);
  let runStatusLabel = $state<string>('');
  let playResults = $state<Record<number, PlaygroundResult>>({});

  async function copyCode(idx: number, code: string) {
    try {
      await navigator.clipboard.writeText(code);
      copiedIndex = idx;
      setTimeout(() => {
        if (copiedIndex === idx) copiedIndex = null;
      }, 1600);
    } catch {
      // clipboard unavailable
    }
  }

  async function runCode(idx: number, code: string) {
    if (appStore.executionEngine === 'offline') {
      appStore.openInSandbox(code);
      return;
    }
    runningIndex = idx;
    runStatusLabel = '';
    const res = await runRustCode(code, {
      engine: appStore.executionEngine,
      kind: 'run',
      edition: '2024',
      onProgress: (p: WasmRustcProgress) => {
        runStatusLabel = p.label;
      },
      onStatus: (txt) => {
        runStatusLabel = txt;
      },
    });
    playResults = { ...playResults, [idx]: res };
    runningIndex = null;
    runStatusLabel = '';
  }
</script>

<div class="ast-blocks">
  {#each blocks as block, bIdx (bIdx)}
    {#if block.kind === 'heading'}
      {#if block.level === 3}
        <h3 class="ast-h3"><InlineNodesRenderer nodes={block.spans} /></h3>
      {:else}
        <h4 class="ast-h4"><InlineNodesRenderer nodes={block.spans} /></h4>
      {/if}
    {:else if block.kind === 'paragraph'}
      <p class="ast-p"><InlineNodesRenderer nodes={block.spans} /></p>
    {:else if block.kind === 'hr'}
      <hr class="ast-hr" />
    {:else if block.kind === 'math'}
      <div class="ast-math-block">
        {#if block.mathml}
          {@html block.mathml}
        {:else}
          <code class="mono">{block.tex}</code>
        {/if}
      </div>
    {:else if block.kind === 'code'}
      {#if block.isAsciiDiagram}
        <AsciiDynamicDiagram code={block.code} />
      {:else}
        <div class="ast-code-wrap terminal-surface" class:compile-fail={block.isCompileFail}>
          <div class="ast-code-bar">
            <span class="ast-lang mono">
              {block.lang}
              {#if block.isCompileFail}
                <span class="fail-pill">❌ compile_fail</span>
              {/if}
            </span>
            <div class="ast-code-actions">
              {#if block.runnable}
                <button
                  type="button"
                  class="code-btn run"
                  disabled={runningIndex === bIdx}
                  onclick={() => void runCode(bIdx, block.code)}
                >
                  {runningIndex === bIdx
                    ? runStatusLabel || '...'
                    : appStore.executionEngine !== 'offline'
                      ? appStore.locale === 'vi'
                        ? appStore.executionEngine === 'wasm'
                          ? '▶ Chạy WASM'
                          : '▶ Chạy Cloud'
                        : '▶ Run'
                      : appStore.locale === 'vi' ? 'Mở Lab' : 'Open Lab'}
                </button>
                <button
                  type="button"
                  class="code-btn"
                  onclick={() => appStore.openInSandbox(block.code)}
                >
                  {appStore.locale === 'vi' ? 'Sửa ở Lab' : 'Edit in Lab'}
                </button>
              {/if}
              <button
                type="button"
                class="code-btn"
                onclick={() => void copyCode(bIdx, block.code)}
              >
                {copiedIndex === bIdx
                  ? '✓'
                  : appStore.locale === 'vi' ? 'Chép' : 'Copy'}
              </button>
            </div>
          </div>

          <pre class="ast-pre mono"><code>{#if block.lang === 'rust'}{#each tokenizeRustCode(block.code) as tok, tIdx (tIdx)}{#if tok.kind === 'plain'}{tok.text}{:else}<span class={`tok-${tok.kind === 'comment' ? 'cm' : tok.kind === 'string' ? 'str' : tok.kind === 'lifetime' ? 'lt' : tok.kind === 'macro' ? 'mac' : tok.kind === 'keyword' ? 'kw' : tok.kind === 'type' ? 'ty' : 'num'}`}>{tok.text}</span>{/if}{/each}{:else}{block.code}{/if}</code></pre>

          {#if playResults[bIdx]}
            {@const pr = playResults[bIdx]}
            <div class="play-out" class:err={!pr.ok}>
              <div class="play-out-head mono">
                <span>
                  {pr.ok
                    ? pr.engine === 'wasm'
                      ? '✓ WASM rustc 2024'
                      : '✓ Rust 2024 Cloud'
                    : '✕ Compiler / Notice'}
                </span>
                <span>
                  {pr.engine === 'wasm' && typeof pr.compileMs === 'number'
                    ? `${pr.compileMs}ms${pr.execMs ? ` + ${pr.execMs}ms` : ''}`
                    : `${pr.durationMs}ms`}
                </span>
              </div>
              {#if pr.stdout}
                <pre class="play-out-pre mono">{pr.stdout}</pre>
              {/if}
              {#if pr.stderr}
                <pre class="play-out-pre err mono">{pr.stderr}</pre>
              {/if}
            </div>
          {/if}
        </div>
      {/if}
    {:else if block.kind === 'list'}
      {#if block.ordered}
        <ol class="ast-list">
          {#each block.items as item, iIdx (iIdx)}
            <li>
              <InlineNodesRenderer nodes={item.spans} />
              {#if item.subItems.length > 0}
                <ul class="ast-sublist">
                  {#each item.subItems as sub, sIdx (sIdx)}
                    <li><InlineNodesRenderer nodes={sub} /></li>
                  {/each}
                </ul>
              {/if}
              {#if item.blocks.length > 0}
                <ContentBlockRenderer blocks={item.blocks} />
              {/if}
            </li>
          {/each}
        </ol>
      {:else}
        <ul class="ast-list">
          {#each block.items as item, iIdx (iIdx)}
            <li>
              <InlineNodesRenderer nodes={item.spans} />
              {#if item.subItems.length > 0}
                <ul class="ast-sublist">
                  {#each item.subItems as sub, sIdx (sIdx)}
                    <li><InlineNodesRenderer nodes={sub} /></li>
                  {/each}
                </ul>
              {/if}
              {#if item.blocks.length > 0}
                <ContentBlockRenderer blocks={item.blocks} />
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    {:else if block.kind === 'blockquote'}
      <blockquote class="ast-quote">
        <ContentBlockRenderer blocks={block.blocks} />
      </blockquote>
    {:else if block.kind === 'table'}
      <div class="ast-table-wrap">
        <table class="ast-table">
          <thead>
            <tr>
              {#each block.headers as cell, hIdx (hIdx)}
                <th><InlineNodesRenderer nodes={cell} /></th>
              {/each}
            </tr>
          </thead>
          <tbody>
            {#each block.rows as row, rIdx (rIdx)}
              <tr>
                {#each row as cell, cIdx (cIdx)}
                  <td><InlineNodesRenderer nodes={cell} /></td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else if block.kind === 'details'}
      <details class="ast-details">
        <summary>{block.summary}</summary>
        <div class="ast-details-body">
          <ContentBlockRenderer blocks={block.blocks} />
        </div>
      </details>
    {/if}
  {/each}
</div>

<style>
  .ast-blocks {
    display: flex;
    flex-direction: column;
    gap: 11px;
  }

  .ast-h3 {
    margin: 10px 0 2px;
    font-size: 1.08rem;
    font-weight: 700;
    letter-spacing: -0.015em;
    color: var(--ink);
  }

  .ast-h4 {
    margin: 8px 0 2px;
    font-size: 0.96rem;
    font-weight: 700;
    color: var(--ink);
  }

  .ast-p {
    margin: 0;
    font-size: 0.95rem;
    line-height: 1.66;
    color: var(--ink);
  }

  .ast-hr {
    border: 0;
    border-top: 1px solid var(--rule);
    margin: 6px 0;
  }

  .ast-math-block {
    padding: 12px 14px;
    border-radius: var(--radius-sm);
    background: var(--paper-elevated);
    border: 1px solid var(--rule);
    overflow-x: auto;
    text-align: center;
  }

  .ast-ascii-box {
    margin: 4px 0;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: var(--paper-elevated);
    border: 1px solid var(--rule-strong);
    overflow-x: auto;
  }

  .ast-ascii-pre {
    margin: 0;
    font-size: 0.78rem;
    line-height: 1.24;
    color: var(--ink);
    white-space: pre;
  }

  .ast-code-wrap {
    border-radius: var(--radius-md);
    overflow: hidden;
  }

  .ast-code-wrap.compile-fail {
    border-color: rgba(249, 112, 102, 0.45);
  }

  .ast-code-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 12px;
    background: rgba(255, 255, 255, 0.04);
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    gap: 8px;
  }

  .ast-lang {
    font-size: 0.74rem;
    color: #9aa7b4;
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .fail-pill {
    color: #fda29b;
    font-weight: 700;
  }

  .ast-code-actions {
    display: flex;
    gap: 6px;
  }

  .code-btn {
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.06);
    color: #edf2f6;
    border-radius: 5px;
    padding: 2px 8px;
    font-size: 0.72rem;
    font-weight: 600;
  }

  .code-btn.run {
    background: var(--accent-btn);
    border-color: var(--accent-btn);
    color: #ffffff;
  }

  .ast-pre {
    margin: 0;
    padding: 12px 14px;
    font-size: 0.82rem;
    line-height: 1.5;
    overflow-x: auto;
    white-space: pre;
  }

  .play-out {
    border-top: 1px solid rgba(255, 255, 255, 0.12);
    background: #080b0e;
    padding: 8px 12px;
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
    line-height: 1.45;
    white-space: pre-wrap;
    color: #edf2f6;
  }

  .play-out-pre.err {
    color: #fda29b;
  }

  .ast-list {
    margin: 0;
    padding-left: 22px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 0.94rem;
    line-height: 1.6;
  }

  .ast-sublist {
    margin-top: 4px;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .ast-quote {
    margin: 2px 0;
    padding: 10px 14px;
    border-left: 3px solid var(--accent);
    background: var(--accent-tint);
    border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
  }

  .ast-table-wrap {
    overflow-x: auto;
    border: 1px solid var(--rule-strong);
    border-radius: var(--radius-md);
  }

  .ast-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.86rem;
    text-align: left;
  }

  .ast-table th {
    background: var(--paper-elevated);
    padding: 8px 10px;
    font-weight: 700;
    border-bottom: 1px solid var(--rule-strong);
    white-space: nowrap;
  }

  .ast-table td {
    padding: 8px 10px;
    border-top: 1px solid var(--rule);
    vertical-align: top;
    line-height: 1.5;
  }

  .ast-details {
    border: 1px solid var(--rule-strong);
    border-radius: var(--radius-md);
    background: var(--paper-elevated);
    padding: 8px 12px;
  }

  .ast-details summary {
    cursor: pointer;
    font-weight: 650;
    font-size: 0.9rem;
    color: var(--ink);
  }

  .ast-details[open] summary {
    margin-bottom: 10px;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--rule);
  }

  .ast-details-body {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
</style>
