<script lang="ts">
  import type { RustLabState } from '../rust/types';
  import { appStore } from '../state/store.svelte';

  interface Props {
    labState: RustLabState;
  }

  let { labState }: Props = $props();

  const activeStack = $derived(labState.stackFrames.filter((f) => !f.moved).length);
  const activeHeap = $derived(labState.heapBlocks.filter((h) => !h.freed).length);
  const primaryHeap = $derived(labState.heapBlocks.find((h) => !h.freed));
</script>

<section class="telemetry card" aria-label={appStore.locale === 'vi' ? 'Trạng thái Rust Lab' : 'Live Rust Lab telemetry'}>
  <div class="tele-head">
    <span class="tele-title">
      {appStore.locale === 'vi' ? 'Trạng thái Bộ nhớ & Máy ảo' : 'Live Memory & Runtime State'}
    </span>
    <span class="mono tele-badge" class:err={Boolean(labState.lastErrorCode)}>
      {labState.lastErrorCode ?? labState.lastAction.toUpperCase()}
    </span>
  </div>

  <div class="tele-grid mono">
    <div class="tele-pill">
      <span class="k">Stack Active</span>
      <span class="v">{activeStack}/{labState.stackFrames.length}</span>
    </div>
    <div class="tele-pill">
      <span class="k">Heap Active</span>
      <span class="v">{activeHeap}</span>
    </div>
    <div class="tele-pill" class:highlight={Boolean(primaryHeap?.mutableBorrow)}>
      <span class="k">Borrows</span>
      <span class="v">
        {primaryHeap
          ? `${primaryHeap.immutableBorrows.length} &T / ${primaryHeap.mutableBorrow ? '1 &mut' : '0 &mut'}`
          : '0 &T / 0 &mut'}
      </span>
    </div>
  </div>
</section>

<style>
  .telemetry {
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .tele-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }

  .tele-title {
    font-size: 0.8rem;
    font-weight: 700;
    color: var(--ink);
  }

  .tele-badge {
    font-size: 0.71rem;
    padding: 2px 8px;
    border-radius: 4px;
    background: var(--paper-elevated);
    border: 1px solid var(--rule);
    color: var(--accent);
    font-weight: 700;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tele-badge.err {
    background: var(--danger-tint);
    border-color: var(--danger);
    color: var(--danger);
  }

  .tele-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(108px, 1fr));
    gap: 8px;
  }

  .tele-pill {
    min-width: 0;
    padding: 7px 9px;
    border-radius: 6px;
    background: var(--paper-elevated);
    border: 1px solid var(--rule);
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .tele-pill.highlight {
    border-color: var(--accent);
    background: var(--accent-tint);
  }

  .tele-pill .k {
    font-size: 0.7rem;
    color: var(--muted);
    line-height: 1.25;
  }

  .tele-pill .v {
    font-size: 0.82rem;
    font-weight: 700;
    color: var(--ink);
    line-height: 1.3;
    white-space: nowrap;
  }
</style>
