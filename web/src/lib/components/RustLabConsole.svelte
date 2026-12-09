<script lang="ts">
  import type { RustLabState } from '../rust/types';
  import { appStore } from '../state/store.svelte';

  interface Props {
    labState: RustLabState;
    quickCommands?: string[];
    onExecute: (cmd: string) => void;
    onReset: () => void;
  }

  let { labState, quickCommands = [], onExecute, onReset }: Props = $props();

  let inputVal = $state('');
  let historyCursor = $state(-1);
  let logEl: HTMLDivElement | null = null;

  const cmdHistory = $derived(labState.history.map((h) => h.command));

  $effect(() => {
    if (labState.history.length > 0 && logEl) {
      logEl.scrollTop = logEl.scrollHeight;
    }
  });

  function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    const cmd = inputVal.trim();
    if (!cmd) return;
    onExecute(cmd);
    inputVal = '';
    historyCursor = -1;
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (cmdHistory.length === 0) return;
      const nextIdx = historyCursor === -1 ? cmdHistory.length - 1 : Math.max(0, historyCursor - 1);
      historyCursor = nextIdx;
      inputVal = cmdHistory[nextIdx] ?? '';
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (historyCursor === -1) return;
      const nextIdx = historyCursor + 1;
      if (nextIdx >= cmdHistory.length) {
        historyCursor = -1;
        inputVal = '';
      } else {
        historyCursor = nextIdx;
        inputVal = cmdHistory[nextIdx] ?? '';
      }
    } else if (e.key === 'Tab') {
      e.preventDefault();
      const prefix = inputVal.trim();
      if (!prefix) return;
      const cmds = [
        'alloc', 'let', 'move', 'clone', 'use', 'borrow', 'release', 'drop',
        'scope shrink', 'scope expand', 'pipe run', 'pipe toggle-err', 'pipe filter',
        'spawn', 'send', 'poll', 'step', 'policy', 'rollback', 'rustc --explain E0382',
        'help', 'reset',
      ];
      const hit = cmds.find((c) => c.startsWith(prefix));
      if (hit) inputVal = `${hit} `;
    }
  }
</script>

<section
  class="terminal-panel terminal-surface"
  aria-label={appStore.locale === 'vi' ? 'Console Phòng Lab Rust' : 'Interactive Rust Lab Console'}
>
  <div class="term-header">
    <div class="term-dots" aria-hidden="true">
      <span class="dot rust"></span>
      <span class="dot"></span>
      <span class="dot"></span>
      <span class="term-title mono">rust-lab · {labState.diagramKind}</span>
    </div>
    <button type="button" class="reset-btn mono" onclick={onReset}>
      {appStore.locale === 'vi' ? 'Đặt lại' : 'Reset'}
    </button>
  </div>

  {#if quickCommands.length > 0}
    <div class="quick-bar">
      {#each quickCommands as qcmd, idx (`${idx}:${qcmd}`)}
        <button type="button" class="q-chip mono" onclick={() => onExecute(qcmd)}>
          {qcmd}
        </button>
      {/each}
    </div>
  {/if}

  <div class="term-log" bind:this={logEl}>
    {#if labState.history.length === 0}
      <div class="term-hint mono">
        {appStore.locale === 'vi'
          ? 'Bấm chip lệnh ở trên hoặc gõ `help` để thử Ownership, Borrow Checker, Pipeline, Tokio...'
          : 'Click a command chip above or type `help` to simulate Ownership, Borrow Checker, Pipeline, Tokio...'}
      </div>
    {/if}

    {#each labState.history as item, idx (idx)}
      <div class="term-entry">
        <div class="term-cmd mono"><span class="prompt">rust&gt;</span> {item.command}</div>
        {#if item.output}
          <pre class="term-out mono">{item.output}</pre>
        {/if}
        {#if item.error}
          <pre class="term-err mono">{item.error}</pre>
        {/if}
      </div>
    {/each}
  </div>

  <form class="term-input-row" onsubmit={handleSubmit}>
    <label for="rust-lab-cmd" class="prompt mono">rust&gt;</label>
    <input
      id="rust-lab-cmd"
      type="text"
      class="term-input mono"
      bind:value={inputVal}
      onkeydown={handleKeydown}
      autocomplete="off"
      spellcheck="false"
      placeholder={appStore.locale === 'vi' ? 'move s1 s2, borrow &mut s1, release...' : 'move s1 s2, borrow &mut s1, release...'}
    />
    <button type="submit" class="term-run mono">Run</button>
  </form>
</section>

<style>
  .terminal-panel {
    border-radius: var(--radius-lg);
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

  .term-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 12px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.1);
  }

  .term-dots {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.22);
    flex-shrink: 0;
  }

  .dot.rust {
    background: #f08252;
  }

  .term-title {
    margin-left: 4px;
    font-size: 0.74rem;
    color: #9aa7b4;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .reset-btn {
    border: 1px solid rgba(255, 255, 255, 0.2);
    background: rgba(255, 255, 255, 0.06);
    color: #edf2f6;
    border-radius: 5px;
    padding: 3px 9px;
    font-size: 0.72rem;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .quick-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 8px 12px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }

  .q-chip {
    border: 1px solid rgba(240, 130, 82, 0.35);
    background: rgba(240, 130, 82, 0.12);
    color: #ffd5c2;
    border-radius: 5px;
    padding: 4px 9px;
    font-size: 0.74rem;
    line-height: 1.3;
  }

  .q-chip:hover {
    background: rgba(240, 130, 82, 0.26);
  }

  .term-log {
    padding: 10px 12px;
    min-height: 130px;
    max-height: 220px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 0.78rem;
  }

  .term-hint {
    color: #8c9aa8;
    font-size: 0.75rem;
  }

  .prompt {
    color: #f08252;
    font-weight: 700;
  }

  .term-out {
    margin: 2px 0 0;
    color: #d6e4d2;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    word-break: break-word;
    line-height: 1.48;
  }

  .term-err {
    margin: 2px 0 0;
    color: #fda29b;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    word-break: break-word;
    line-height: 1.48;
  }

  .term-input-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-top: 1px solid rgba(255, 255, 255, 0.1);
    background: rgba(255, 255, 255, 0.03);
  }

  .term-input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: #edf2f6;
    font-size: 0.8rem;
    outline: none;
  }

  .term-run {
    border: 0;
    border-radius: 5px;
    padding: 5px 11px;
    background: #b03d12;
    color: #ffffff;
    font-size: 0.75rem;
    font-weight: 700;
    white-space: nowrap;
    flex-shrink: 0;
  }
</style>
