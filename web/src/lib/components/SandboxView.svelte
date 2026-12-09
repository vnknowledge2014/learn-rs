<script lang="ts">
  import { onMount } from 'svelte';
  import type { DiagramKind } from '../curriculum/types';
  import { runRustCode, type ExecutionEngine, type PlaygroundResult } from '../rust/playground';
  import { createLabScenario, runRustLabCommand } from '../rust/simulator';
  import type { WasmRustcJobKind, WasmRustcProgress } from '../rust/wasmRustcHelpers';
  import type { RustLabState } from '../rust/types';
  import { appStore } from '../state/store.svelte';
  import { getReadyTeardowns } from '../teardown/registry';
  import type { TeardownId } from '../teardown/types';
  import DiagramHost from './diagrams/DiagramHost.svelte';
  import RustLabConsole from './RustLabConsole.svelte';
  import TelemetryCard from './TelemetryCard.svelte';

  let labTab = $state<'iso' | 'teardown'>('iso');
  const availableTeardowns = $derived(getReadyTeardowns());
  let selectedTeardownId = $state<TeardownId>('cpu-cache-pipeline');
  let TeardownComp = $state<typeof import('./teardown/TeardownHost.svelte').default | null>(null);

  let selectedKind = $state<DiagramKind>('ownership-move');
  let labState = $state<RustLabState>(createLabScenario('ownership-move', 'ch06'));

  const PRESETS: Array<{ id: string; label: string; kind: DiagramKind; code: string; cmds: string[] }> = [
    {
      id: 'ownership',
      label: 'Ownership & E0382',
      kind: 'ownership-move',
      cmds: ['move s1 s2', 'use s1', 'clone s2 s3', 'reset'],
      code: `fn main() {\n    let s1 = String::from("Rust 2024");\n    let s2 = s1.clone(); // Remove .clone() to see E0382!\n    println!("s1 = {s1}, s2 = {s2}");\n}`,
    },
    {
      id: 'borrow',
      label: 'Borrow Checker E0502',
      kind: 'borrow-checker',
      cmds: ['borrow &s1', 'borrow &mut s1', 'release', 'borrow &mut s1'],
      code: `fn main() {\n    let mut v = vec![10, 20, 30];\n    let r1 = &v;\n    println!("len = {}", r1.len()); // NLL ends r1 here\n    v.push(40);\n    println!("after = {:?}", v);\n}`,
    },
    {
      id: 'lifetimes',
      label: 'Lifetimes E0597',
      kind: 'lifetimes-nll',
      cmds: ['scope shrink', 'scope expand', 'rustc --explain E0597'],
      code: `fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {\n    if x.len() >= y.len() { x } else { y }\n}\n\nfn main() {\n    let a = String::from("Rust");\n    let b = String::from("Masterclass");\n    println!("Longest: {}", longest(&a, &b));\n}`,
    },
    {
      id: 'fp',
      label: 'Iterator & Result',
      kind: 'iterator-fp',
      cmds: ['pipe run', 'pipe filter', 'pipe toggle-err'],
      code: `fn parse_even(s: &str) -> Result<i32, &'static str> {\n    let n: i32 = s.parse().map_err(|_| "parse error")?;\n    if n % 2 == 0 { Ok(n * 10) } else { Err("odd number") }\n}\n\nfn main() {\n    let out: Result<Vec<_>, _> = ["2", "4", "6"].into_iter().map(parse_even).collect();\n    println!("{out:?}");\n}`,
    },
    {
      id: 'memory',
      label: 'Stack vs Heap',
      kind: 'memory-stack-heap',
      cmds: ['alloc buf Hello', 'let x:i32 = 42', 'drop buf', 'reset'],
      code: `fn main() {\n    let stack_num: i32 = 42;\n    let heap_text = String::from("Stored on Heap");\n    println!("{stack_num} -> {heap_text} ({} bytes)", heap_text.len());\n}`,
    },
    {
      id: 'async',
      label: 'Actor & mpsc',
      kind: 'async-actor-system',
      cmds: ['send req1', 'send req2', 'send req3', 'poll'],
      code: `use std::sync::mpsc;\n\nfn main() {\n    let (tx, rx) = mpsc::sync_channel(2);\n    tx.send("job-1").unwrap();\n    tx.send("job-2").unwrap();\n    println!("Received: {}, {}", rx.recv().unwrap(), rx.recv().unwrap());\n}`,
    },
    {
      id: 'pure-core',
      label: 'Pure Core (Ch 120)',
      kind: 'agent-pure-core',
      cmds: ['step EditFile', 'policy ask', 'policy deny', 'step EditFile', 'rollback'],
      code: `#[derive(Debug, Clone)]\nenum Effect { Log(&'static str) }\n\nfn step(turn: u32, ev: &'static str) -> (u32, Vec<Effect>) {\n    (turn + 1, vec![Effect::Log(ev)])\n}\n\nfn main() {\n    let (next_turn, effects) = step(0, "ApplyHashlineEdit");\n    println!("turn={next_turn}, effects={effects:?}");\n}`,
    },
  ];

  const UNIT_TEST_SAMPLE = `fn add_checked(a: i32, b: i32) -> Option<i32> {
    a.checked_add(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_safely() {
        assert_eq!(add_checked(20, 22), Some(42));
    }

    #[test]
    fn catches_overflow() {
        assert_eq!(add_checked(i32::MAX, 1), None);
    }
}`;

  let activePresetId = $state('ownership');
  let editorCode = $state(PRESETS[0].code);
  let playResult = $state<PlaygroundResult | null>(null);
  let isRunningPlay = $state(false);
  let wasmProgress = $state<WasmRustcProgress | null>(null);
  let wasmStatusText = $state('');
  let wasmCached = $state(false);
  let wasmSizeMb = $state<number | null>(null);

  async function refreshWasmCacheBadge() {
    try {
      const { getWasmRustcCacheStatus } = await import('../rust/wasmRustc');
      const st = await getWasmRustcCacheStatus();
      wasmCached = st.cached;
      wasmSizeMb = st.totalGzMb > 0 ? st.totalGzMb : null;
    } catch {
      wasmCached = false;
    }
  }

  onMount(() => {
    void refreshWasmCacheBadge();
  });

  $effect(() => {
    const preCode = appStore.sandboxPrefillCode;
    const preCmd = appStore.sandboxPrefillCmd;
    if (preCode) {
      editorCode = preCode;
      appStore.sandboxPrefillCode = '';
    }
    if (preCmd) {
      execute(preCmd);
      appStore.sandboxPrefillCmd = '';
    }
  });

  function selectPreset(p: (typeof PRESETS)[number]) {
    activePresetId = p.id;
    selectedKind = p.kind;
    labState = createLabScenario(p.kind);
    editorCode = p.code;
    playResult = null;
  }

  function openTeardownMode(id?: TeardownId) {
    labTab = 'teardown';
    if (id) selectedTeardownId = id;
    if (!TeardownComp) {
      void import('./teardown/TeardownHost.svelte').then((m) => (TeardownComp = m.default));
    }
  }

  const activeTeardownMeta = $derived(
    availableTeardowns.find((t) => t.id === selectedTeardownId) ?? availableTeardowns[0],
  );

  function execute(cmd: string) {
    const res = runRustLabCommand(labState, cmd);
    labState = res.nextState;
  }

  async function runPlayground(kind: WasmRustcJobKind = 'run', forceEngine?: ExecutionEngine) {
    const engine = forceEngine ?? appStore.executionEngine;
    isRunningPlay = true;
    wasmProgress = null;
    wasmStatusText = '';
    playResult = await runRustCode(editorCode, {
      engine,
      kind,
      edition: '2024',
      onProgress: (p) => {
        wasmProgress = p;
      },
      onStatus: (txt) => {
        wasmStatusText = txt;
      },
    });
    wasmProgress = null;
    wasmStatusText = '';
    isRunningPlay = false;
    if (engine === 'wasm') {
      void refreshWasmCacheBadge();
    }
  }

  async function stopWasmRun() {
    const { cancelActiveWasmJob } = await import('../rust/wasmRustc');
    cancelActiveWasmJob();
  }

  async function purgeWasmCache() {
    const { clearWasmRustcCache } = await import('../rust/wasmRustc');
    await clearWasmRustcCache();
    await refreshWasmCacheBadge();
    appStore.announce(
      appStore.locale === 'vi' ? 'Đã xóa cache toolchain rustc.wasm' : 'Cleared rustc.wasm toolchain cache',
    );
  }

  function loadUnitTestSample() {
    editorCode = UNIT_TEST_SAMPLE;
    playResult = null;
  }

  const currentPreset = $derived(PRESETS.find((p) => p.id === activePresetId) ?? PRESETS[0]);
</script>

<div class="sb-mode-bar" role="tablist" aria-label="Lab Mode">
  <button
    type="button"
    role="tab"
    aria-selected={labTab === 'iso'}
    class="pill"
    class:active={labTab === 'iso'}
    onclick={() => (labTab = 'iso')}
  >
    {appStore.locale === 'vi' ? '7 Mô phỏng Isometric (SVG)' : '7 Isometric Labs (SVG)'}
  </button>
  <button
    type="button"
    role="tab"
    aria-selected={labTab === 'teardown'}
    class="pill"
    class:active={labTab === 'teardown'}
    onclick={() => openTeardownMode()}
  >
    {appStore.locale === 'vi'
      ? `${availableTeardowns.length} Mô phỏng 3D Cutaway (Teardown)`
      : `${availableTeardowns.length} 3D Cutaways (Teardown)`}
  </button>
</div>

{#if labTab === 'teardown'}
  <section class="td-sandbox-wrap">
    <div class="preset-row" role="group" aria-label="3D Teardown machines">
      {#each availableTeardowns as td (td.id)}
        <button
          type="button"
          class="pill"
          class:active={activeTeardownMeta?.id === td.id}
          onclick={() => openTeardownMode(td.id)}
        >
          <span class="mono" style="font-size:0.7rem; opacity:0.75;">{td.badge}</span>
          <span>{td.title[appStore.locale].split('(')[0].trim()}</span>
        </button>
      {/each}
    </div>

    {#if TeardownComp && activeTeardownMeta}
      <TeardownComp meta={activeTeardownMeta} />
    {:else}
      <div class="card" style="padding: 28px; text-align:center; color:var(--muted);">
        {appStore.locale === 'vi' ? 'Đang nạp Three.js 3D Teardown...' : 'Loading Three.js 3D Teardown...'}
      </div>
    {/if}
  </section>
{:else}
<section class="sandbox-layout">
  <div class="sandbox-stage">
    <div class="sb-header">
      <div>
        <h1>{appStore.locale === 'vi' ? 'Phòng Lab Rust Tương tác' : 'Interactive Rust Lab'}</h1>
        <p class="sb-sub">
          {appStore.locale === 'vi'
            ? 'Mô phỏng Isometric offline 100% + trình biên dịch rustc.wasm (Edition 2024) chạy thẳng trên trình duyệt không cần server.'
            : '100% offline Isometric mental-model simulator + real in-browser rustc.wasm (Edition 2024) compiler — zero backend server required.'}
        </p>
      </div>

      <div class="engine-seg" role="group" aria-label={appStore.locale === 'vi' ? 'Động cơ biên dịch Rust' : 'Rust Execution Engine'}>
        <button
          type="button"
          class="eng-btn mono"
          class:active={appStore.executionEngine === 'wasm'}
          onclick={() => appStore.setExecutionEngine('wasm')}
        >
          ● WASM Local (rustc 2024)
        </button>
        <button
          type="button"
          class="eng-btn mono"
          class:active={appStore.executionEngine === 'cloud'}
          onclick={() => appStore.setExecutionEngine('cloud')}
        >
          Play.rust-lang.org
        </button>
        <button
          type="button"
          class="eng-btn mono"
          class:active={appStore.executionEngine === 'offline'}
          onclick={() => appStore.setExecutionEngine('offline')}
        >
          Offline Mock
        </button>
      </div>
    </div>

    <div class="preset-row" role="group" aria-label="Lab scenarios">
      {#each PRESETS as p (p.id)}
        <button
          type="button"
          class="pill"
          class:active={activePresetId === p.id}
          onclick={() => selectPreset(p)}
        >
          {p.label}
        </button>
      {/each}
    </div>

    <DiagramHost kind={selectedKind} {labState} onRunCommand={execute} />

    <section class="playground-card card" aria-label="Rust 2024 Playground">
      <div class="pg-bar">
        <div class="pg-title-group">
          <span class="mono pg-title">RUST 2024 COMPILER EDITOR</span>
          {#if appStore.executionEngine === 'wasm'}
            <span class="wasm-pill mono" class:cached={wasmCached}>
              {wasmCached
                ? '✓ Cached offline'
                : wasmSizeMb
                  ? `Zero-Server · ~${wasmSizeMb} MB once`
                  : 'Zero-Server · WASM'}
            </span>
            {#if wasmCached}
              <button type="button" class="mini-link mono" onclick={purgeWasmCache}>
                {appStore.locale === 'vi' ? 'Xóa cache' : 'Clear cache'}
              </button>
            {/if}
          {:else if appStore.executionEngine === 'cloud'}
            <span class="wasm-pill mono">Cloud API · play.rust-lang.org</span>
          {:else}
            <span class="wasm-pill mono">Offline Simulator only</span>
          {/if}
        </div>

        <div class="pg-actions">
          <button type="button" class="btn-secondary pg-action-btn" onclick={loadUnitTestSample}>
            {appStore.locale === 'vi' ? 'Mẫu #[test]' : 'Sample #[test]'}
          </button>
          {#if appStore.executionEngine === 'wasm'}
            <button
              type="button"
              class="btn-secondary pg-action-btn"
              disabled={isRunningPlay}
              onclick={() => runPlayground('check')}
            >
              {appStore.locale === 'vi' ? '✓ Kiểm tra kiểu' : '✓ Type-Check'}
            </button>
            <button
              type="button"
              class="btn-secondary pg-action-btn"
              disabled={isRunningPlay}
              onclick={() => runPlayground('tests')}
            >
              🧪 Unit Tests
            </button>
          {/if}
          {#if isRunningPlay && appStore.executionEngine === 'wasm'}
            <button type="button" class="btn-danger pg-run-btn" onclick={stopWasmRun}>
              {appStore.locale === 'vi' ? '⏹ Dừng' : '⏹ Stop'}
            </button>
          {/if}
          <button
            type="button"
            class="btn-primary pg-run-btn"
            disabled={isRunningPlay}
            onclick={() => runPlayground('run')}
          >
            {isRunningPlay
              ? wasmStatusText || (appStore.locale === 'vi' ? 'Đang biên dịch...' : 'Compiling...')
              : appStore.locale === 'vi' ? '▶ Biên dịch & Chạy' : '▶ Compile & Run'}
          </button>
        </div>
      </div>

      {#if isRunningPlay && wasmProgress}
        <div class="wasm-progress" aria-live="polite">
          <div class="wasm-prog-head mono">
            <span>{wasmProgress.label}</span>
            {#if wasmProgress.totalBytes > 0}
              <span>{Math.min(100, Math.round((wasmProgress.loadedBytes / wasmProgress.totalBytes) * 100))}%</span>
            {/if}
          </div>
          <div class="wasm-prog-track">
            <div
              class="wasm-prog-fill"
              style={`width: ${wasmProgress.totalBytes > 0 ? Math.min(100, (wasmProgress.loadedBytes / wasmProgress.totalBytes) * 100) : 25}%`}
            ></div>
          </div>
        </div>
      {/if}

      <label for="sandbox-rust-editor" class="visually-hidden">Rust source code editor</label>
      <textarea
        id="sandbox-rust-editor"
        class="pg-textarea terminal-surface mono"
        bind:value={editorCode}
        rows="9"
        spellcheck="false"
      ></textarea>

      {#if playResult}
        <div class="pg-output terminal-surface" class:err={!playResult.ok}>
          <div class="pg-out-meta mono">
            <div class="pg-out-badges">
              <span>
                {playResult.ok
                  ? playResult.kind === 'tests' && typeof playResult.passed === 'number'
                    ? `✓ Unit Tests: ${playResult.passed} passed · ${playResult.failed ?? 0} failed`
                    : playResult.kind === 'check'
                      ? '✓ Type-Check Pass (Edition 2024)'
                      : '✓ Exit 0 (Edition 2024)'
                  : '✕ Compilation / Execution Notice'}
              </span>
              <span class="out-chip">
                {playResult.engine === 'wasm'
                  ? 'WASM rustc 2024'
                  : playResult.engine === 'cloud'
                    ? 'Cloud API'
                    : 'Offline'}
              </span>
              {#if playResult.fromCache}
                <span class="out-chip">Cache</span>
              {/if}
            </div>
            <span>
              {#if playResult.engine === 'wasm' && typeof playResult.compileMs === 'number'}
                compile {playResult.compileMs}ms{playResult.linkMs != null ? ` · link ${playResult.linkMs}ms` : ''}{playResult.execMs ? ` · run ${playResult.execMs}ms` : ''}
              {:else}
                {playResult.durationMs}ms
              {/if}
            </span>
          </div>
          {#if playResult.stdout}
            <pre class="pg-out-pre mono">{playResult.stdout}</pre>
          {/if}
          {#if playResult.stderr}
            <pre class="pg-out-pre err mono">{playResult.stderr}</pre>
          {/if}
          {#if playResult.unsupported === 'threads'}
            <div class="pg-fallback-row">
              <button
                type="button"
                class="btn-secondary"
                onclick={() => runPlayground('run', 'cloud')}
              >
                {appStore.locale === 'vi'
                  ? 'Bài này cần OS Threads (WASI chưa hỗ trợ) → Chạy ngay qua Play.rust-lang.org'
                  : 'Requires OS Threads (WASI single-thread) → Run via Play.rust-lang.org'}
              </button>
            </div>
          {/if}
        </div>
      {/if}
    </section>
  </div>

  <div class="sandbox-rail">
    <RustLabConsole
      {labState}
      quickCommands={currentPreset.cmds}
      onExecute={execute}
      onReset={() => (labState = createLabScenario(selectedKind))}
    />
    <TelemetryCard {labState} />
  </div>
</section>
{/if}

<style>
  .sb-mode-bar,
  .td-sandbox-wrap {
    max-width: 1320px;
    margin: 0 auto 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .sb-mode-bar {
    flex-direction: row;
    flex-wrap: wrap;
    gap: 8px;
  }
  .sandbox-layout {
    max-width: 1320px;
    margin: 0 auto;
    display: grid;
    grid-template-columns: minmax(0, 1.35fr) minmax(320px, 0.95fr);
    gap: 18px;
    align-items: start;
  }

  .sandbox-stage {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .sb-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
    flex-wrap: wrap;
  }

  .sb-header h1 {
    margin: 0;
    font-size: 1.45rem;
    letter-spacing: -0.02em;
  }

  .sb-sub {
    margin: 4px 0 0;
    font-size: 0.88rem;
    color: var(--muted);
  }

  .engine-seg {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 3px;
    border-radius: 10px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-card);
  }

  .eng-btn {
    padding: 5px 10px;
    border-radius: 7px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--muted);
    font-size: 0.72rem;
    font-weight: 700;
    white-space: nowrap;
  }

  .eng-btn.active {
    border-color: var(--sage);
    background: var(--sage-tint);
    color: var(--sage);
  }

  .preset-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .pill {
    padding: 6px 12px;
    border-radius: 7px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-card);
    font-size: 0.8rem;
    font-weight: 600;
    line-height: 1.3;
  }

  .pill.active {
    background: var(--accent-btn);
    border-color: var(--accent-btn);
    color: #ffffff;
  }

  .playground-card {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .pg-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  .pg-title-group {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .pg-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }

  .pg-action-btn {
    padding: 6px 10px;
    font-size: 0.75rem;
  }

  .wasm-pill {
    padding: 2px 8px;
    border-radius: 99px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-elevated);
    color: var(--muted);
    font-size: 0.68rem;
    font-weight: 700;
  }

  .wasm-pill.cached {
    border-color: var(--sage);
    background: var(--sage-tint);
    color: var(--sage);
  }

  .mini-link {
    background: transparent;
    border: 0;
    color: var(--muted);
    font-size: 0.68rem;
    text-decoration: underline;
    padding: 2px 4px;
  }

  .btn-danger {
    padding: 7px 12px;
    border-radius: 8px;
    border: 1px solid #d93829;
    background: #d93829;
    color: #fff;
    font-size: 0.78rem;
    font-weight: 700;
  }

  .wasm-progress {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--paper-elevated);
    border: 1px solid var(--rule);
  }

  .wasm-prog-head {
    display: flex;
    justify-content: space-between;
    font-size: 0.7rem;
    color: var(--muted);
  }

  .wasm-prog-track {
    height: 5px;
    border-radius: 99px;
    background: var(--rule);
    overflow: hidden;
  }

  .wasm-prog-fill {
    height: 100%;
    background: var(--sage);
    transition: width 120ms linear;
  }

  .pg-title {
    font-size: 0.74rem;
    font-weight: 700;
    color: var(--muted);
  }

  .pg-run-btn {
    white-space: nowrap;
    flex-shrink: 0;
  }

  .pg-textarea {
    width: 100%;
    padding: 12px;
    border-radius: var(--radius-sm);
    font-size: 0.82rem;
    line-height: 1.5;
    resize: vertical;
  }

  .pg-output {
    padding: 10px 12px;
    border-radius: var(--radius-sm);
  }

  .pg-out-meta {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    font-size: 0.74rem;
    color: #63c795;
    margin-bottom: 6px;
  }

  .pg-out-badges {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }

  .out-chip {
    padding: 1px 6px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.08);
    color: #cbd5e1;
    font-size: 0.68rem;
  }

  .pg-fallback-row {
    margin-top: 8px;
  }

  .pg-output.err .pg-out-meta {
    color: #f97066;
  }

  .pg-out-pre {
    margin: 0;
    font-size: 0.78rem;
    white-space: pre-wrap;
    overflow-x: auto;
    overflow-wrap: anywhere;
    line-height: 1.48;
    color: #edf2f6;
  }

  .pg-out-pre.err {
    color: #fda29b;
  }

  .sandbox-rail {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  @media (max-width: 1024px) {
    .sandbox-layout {
      grid-template-columns: 1fr;
    }
  }
</style>
