<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { evaluateCpuModel } from '../../teardown/models/cpuModel';
  import { evaluateDbModel } from '../../teardown/models/dbModel';
  import { evaluateGpuModel } from '../../teardown/models/gpuModel';
  import { evaluateHwModel } from '../../teardown/models/hwModel';
  import { evaluateLlmModel } from '../../teardown/models/llmModel';
  import { evaluateMemSecModel } from '../../teardown/models/memSecModel';
  import { getDefaultParamsForChapter } from '../../teardown/registry';
  import { createStage3d, type Stage3dController } from '../../teardown/stage3d';
  import type {
    CameraPreset,
    CutawayMode,
    QualityTier,
    TeardownMeta,
    TeardownParams,
    TeardownSceneHandle,
    TeardownStateEval,
  } from '../../teardown/types';
  import { appStore } from '../../state/store.svelte';

  interface Props {
    meta: TeardownMeta;
    initialChapterId?: string;
  }

  let { meta, initialChapterId }: Props = $props();

  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let cutaway = $state<CutawayMode>('glass');
  let cameraPreset = $state<CameraPreset>('iso');
  let quality = $state<QualityTier>('high');
  let isExpanded = $state(false);
  let webglFailed = $state(false);

  let params = $state<TeardownParams>({});
  let tourPlaying = $state(false);
  let tourIndex = $state(-1);

  let stage: Stage3dController | null = null;
  let sceneHandle: TeardownSceneHandle | null = null;
  let rafId = 0;
  let tourTimer: ReturnType<typeof setTimeout> | null = null;
  let lastMetaKey = '';
  let mountToken = 0;

  const evaluated = $derived.by<TeardownStateEval>(() => {
    switch (meta.id) {
      case 'gpu-sm-banks':
        return evaluateGpuModel(params);
      case 'db-storage-engine':
        return evaluateDbModel(params);
      case 'mcu-fpga-slice':
        return evaluateHwModel(params);
      case 'llm-paged-attention':
        return evaluateLlmModel(params);
      case 'memory-rop-tower':
        return evaluateMemSecModel(params);
      default:
        return evaluateCpuModel(params);
    }
  });

  const activeBeat = $derived(tourIndex >= 0 ? meta.tourBeats[tourIndex] ?? null : null);

  function clearTourTimer() {
    if (tourTimer !== null) {
      clearTimeout(tourTimer);
      tourTimer = null;
    }
  }

  function stopAutoTour() {
    tourPlaying = false;
    clearTourTimer();
    stage?.setAutoDrift(false);
  }

  function applyTourBeat(idx: number) {
    const beat = meta.tourBeats[idx];
    if (!beat) return;
    tourIndex = idx;
    cutaway = beat.cutaway;
    cameraPreset = beat.camera;
    params = { ...params, ...beat.patch };
    stage?.setCameraPreset(beat.camera);
  }

  function scheduleTourStep(idx: number) {
    clearTourTimer();
    if (!tourPlaying || meta.tourBeats.length === 0) return;
    const holdMs = meta.tourBeats[idx]?.holdMs ?? 3200;
    tourTimer = setTimeout(() => {
      if (!tourPlaying) return;
      const next = (idx + 1) % meta.tourBeats.length;
      applyTourBeat(next);
      scheduleTourStep(next);
    }, holdMs);
  }

  function toggleAutoTour() {
    if (meta.tourBeats.length === 0) return;
    if (tourPlaying) {
      stopAutoTour();
      return;
    }
    const startIdx = tourIndex >= 0 && tourIndex < meta.tourBeats.length - 1 ? tourIndex + 1 : 0;
    tourPlaying = true;
    stage?.setAutoDrift(true);
    applyTourBeat(startIdx);
    scheduleTourStep(startIdx);
  }

  function scrubBeat(idx: number) {
    stopAutoTour();
    applyTourBeat(idx);
  }

  function setCutaway(mode: CutawayMode) {
    stopAutoTour();
    cutaway = mode;
  }

  function selectCamera(preset: CameraPreset) {
    stopAutoTour();
    cameraPreset = preset;
    stage?.setCameraPreset(preset);
  }

  function updateParam(key: string, val: number | string | boolean) {
    stopAutoTour();
    params = { ...params, [key]: val };
  }

  function toggleQuality() {
    quality = quality === 'high' ? 'lite' : 'high';
    stage?.setQuality(quality);
  }

  function resetMachine() {
    stopAutoTour();
    tourIndex = -1;
    cutaway = 'glass';
    cameraPreset = 'iso';
    params = getDefaultParamsForChapter(meta, initialChapterId);
    stage?.setCameraPreset('iso');
  }

  async function mountSceneForMeta(targetStage: Stage3dController, id: TeardownMeta['id']) {
    const token = ++mountToken;
    sceneHandle?.dispose();
    sceneHandle = null;
    targetStage.machineRoot.clear();

    let nextHandle: TeardownSceneHandle | null = null;
    if (id === 'cpu-cache-pipeline') {
      const { buildCpuScene } = await import('../../teardown/scenes/cpuScene');
      if (stage !== targetStage || token !== mountToken) return;
      targetStage.machineRoot.clear();
      nextHandle = buildCpuScene(targetStage);
    } else if (id === 'gpu-sm-banks') {
      const { buildGpuScene } = await import('../../teardown/scenes/gpuScene');
      if (stage !== targetStage || token !== mountToken) return;
      targetStage.machineRoot.clear();
      nextHandle = buildGpuScene(targetStage);
    } else if (id === 'db-storage-engine') {
      const { buildDbScene } = await import('../../teardown/scenes/dbScene');
      if (stage !== targetStage || token !== mountToken) return;
      targetStage.machineRoot.clear();
      nextHandle = buildDbScene(targetStage);
    } else if (id === 'mcu-fpga-slice') {
      const { buildHwScene } = await import('../../teardown/scenes/hwScene');
      if (stage !== targetStage || token !== mountToken) return;
      targetStage.machineRoot.clear();
      nextHandle = buildHwScene(targetStage);
    } else if (id === 'llm-paged-attention') {
      const { buildLlmScene } = await import('../../teardown/scenes/llmScene');
      if (stage !== targetStage || token !== mountToken) return;
      targetStage.machineRoot.clear();
      nextHandle = buildLlmScene(targetStage);
    } else if (id === 'memory-rop-tower') {
      const { buildMemSecScene } = await import('../../teardown/scenes/memSecScene');
      if (stage !== targetStage || token !== mountToken) return;
      targetStage.machineRoot.clear();
      nextHandle = buildMemSecScene(targetStage);
    }
    sceneHandle = nextHandle;
    sceneHandle?.update(params, cutaway, appStore.theme, 0.016);
  }

  onMount(() => {
    if (!canvasEl) return;
    const ctrl = createStage3d(canvasEl, {
      theme: appStore.theme,
      quality,
      onUserInteract: () => {
        if (tourPlaying) stopAutoTour();
      },
    });
    if (!ctrl) {
      webglFailed = true;
      return;
    }
    lastMetaKey = `${meta.id}:${initialChapterId ?? ''}`;
    params = getDefaultParamsForChapter(meta, initialChapterId);
    stage = ctrl;
    void mountSceneForMeta(ctrl, meta.id);

    let lastTs = performance.now();
    const tick = (now: number) => {
      const dt = Math.min(0.1, Math.max(0.001, (now - lastTs) / 1000));
      lastTs = now;
      if (sceneHandle) {
        sceneHandle.update(params, cutaway, appStore.theme, dt);
      }
      ctrl.stepCamera(dt);
      ctrl.renderFrame();
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
  });

  $effect(() => {
    const key = `${meta.id}:${initialChapterId ?? ''}`;
    if (key !== lastMetaKey) {
      lastMetaKey = key;
      stopAutoTour();
      tourIndex = -1;
      cutaway = 'glass';
      cameraPreset = 'iso';
      params = getDefaultParamsForChapter(meta, initialChapterId);
      if (stage) {
        stage.setCameraPreset('iso');
        void mountSceneForMeta(stage, meta.id);
      }
    }
  });

  $effect(() => {
    if (stage) {
      stage.setTheme(appStore.theme);
    }
  });

  onDestroy(() => {
    clearTourTimer();
    if (rafId) cancelAnimationFrame(rafId);
    sceneHandle?.dispose();
    sceneHandle = null;
    stage?.dispose();
    stage = null;
  });

  function onWindowKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && isExpanded) {
      isExpanded = false;
    }
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

{#if isExpanded}
  <button
    type="button"
    class="td-fs-backdrop"
    aria-label={appStore.locale === 'vi' ? 'Đóng phóng to 3D' : 'Exit 3D fullscreen'}
    onclick={() => (isExpanded = false)}
  ></button>
{/if}

<section class="td-host card" class:expanded={isExpanded} aria-label={meta.title[appStore.locale]}>
  <div class="td-topbar">
    <div class="td-title-wrap">
      <span class="td-badge mono">{meta.badge}</span>
      <div>
        <h3 class="td-title">{meta.title[appStore.locale]}</h3>
        <p class="td-sub">{meta.subtitle[appStore.locale]}</p>
      </div>
    </div>

    <div class="td-top-actions">
      <div class="td-seg" role="group" aria-label="Cutaway Mode">
        {#each ['solid', 'glass', 'exploded'] as m (m)}
          <button
            type="button"
            class="td-seg-btn"
            class:active={cutaway === m}
            onclick={() => setCutaway(m as CutawayMode)}
          >
            {m === 'solid'
              ? appStore.locale === 'vi' ? 'Vỏ kín' : 'Solid'
              : m === 'glass'
                ? appStore.locale === 'vi' ? 'Cắt kính' : 'Glass'
                : appStore.locale === 'vi' ? 'Tách lớp' : 'Exploded'}
          </button>
        {/each}
      </div>

      <button
        type="button"
        class="td-btn accent"
        class:playing={tourPlaying}
        onclick={toggleAutoTour}
      >
        {tourPlaying ? '⏸ Pause Tour' : '▶ Auto-Tour'}
      </button>

      <button type="button" class="td-btn mono" onclick={toggleQuality} title="GPU Quality Tier">
        {quality === 'high' ? 'GPU: HIGH' : 'GPU: LITE'}
      </button>

      <button type="button" class="td-btn" onclick={() => (isExpanded = !isExpanded)}>
        {isExpanded
          ? appStore.locale === 'vi' ? '✕ Thu gọn' : '✕ Exit'
          : appStore.locale === 'vi' ? '⤢ Phóng to' : '⤢ Expand'}
      </button>
    </div>
  </div>

  <div class="td-split">
    <div class="td-stage-col">
      <div class="td-viewport-wrap">
        {#if webglFailed}
          <div class="td-fallback">
            {appStore.locale === 'vi'
              ? 'Trình duyệt hiện chưa bật WebGL — số liệu telemetry bên cạnh vẫn cập nhật đầy đủ theo mô hình toán học.'
              : 'WebGL is unavailable in this browser context — live math telemetry on the right still computes all hardware states.'}
          </div>
        {:else}
          <canvas
            bind:this={canvasEl}
            class="td-canvas"
            aria-label={meta.title[appStore.locale]}
          ></canvas>
        {/if}

        <div class="td-cam-overlay">
          {#each [
            { id: 'iso', vi: '3/4', en: '3/4' },
            { id: 'front', vi: 'Mặt cắt', en: 'Front' },
            { id: 'top', vi: 'Trên xuống', en: 'Top' },
            { id: 'inside', vi: 'Soi sát', en: 'Inside' },
          ] as cam (cam.id)}
            <button
              type="button"
              class="td-cam-pill mono"
              class:active={cameraPreset === cam.id}
              onclick={() => selectCamera(cam.id as CameraPreset)}
            >
              {appStore.locale === 'vi' ? cam.vi : cam.en}
            </button>
          {/each}
        </div>
      </div>

      {#if meta.tourBeats.length > 0}
        <div class="td-beat-bar">
          <div class="td-beat-pills">
            {#each meta.tourBeats as beat, idx (beat.id)}
              <button
                type="button"
                class="td-beat-pill mono"
                class:active={idx === tourIndex}
                onclick={() => scrubBeat(idx)}
              >
                {idx + 1}. {beat.label[appStore.locale]}
              </button>
            {/each}
            <button type="button" class="td-beat-pill mono" onclick={resetMachine}>
              ↺ {appStore.locale === 'vi' ? 'Đặt lại' : 'Reset'}
            </button>
          </div>
          {#if activeBeat}
            <p class="td-beat-caption">{activeBeat.caption[appStore.locale]}</p>
          {:else}
            <p class="td-beat-caption muted">
              {appStore.locale === 'vi'
                ? 'Kéo chuột để xoay 3D · Cuộn để zoom · Bấm ▶ Auto-Tour hoặc chọn từng nhịp bên trên.'
                : 'Drag to orbit 3D · Scroll to zoom · Click ▶ Auto-Tour or select any step above.'}
            </p>
          {/if}
        </div>
      {/if}
    </div>

    <aside class="td-console">
      <div class="td-verdict" class:good={evaluated.verdict.tone === 'good'} class:danger={evaluated.verdict.tone === 'danger'}>
        <strong class="td-v-title">{evaluated.verdict.title[appStore.locale]}</strong>
        <p class="td-v-detail">{evaluated.verdict.detail[appStore.locale]}</p>
      </div>

      <div class="td-metrics-grid">
        {#each evaluated.metrics as m (m.id)}
          <div class="td-metric" class:good={m.tone === 'good'} class:danger={m.tone === 'danger'} class:accent={m.tone === 'accent'}>
            <div class="td-m-label">{m.label[appStore.locale]}</div>
            <div class="td-m-val tabular mono">
              <span>{m.value}</span>
              {#if m.unit}<small>{m.unit}</small>{/if}
            </div>
            {#if typeof m.barPct === 'number'}
              <div class="td-m-track" aria-hidden="true">
                <div class="td-m-fill" style={`width: ${Math.max(4, Math.min(100, m.barPct))}%`}></div>
              </div>
            {/if}
          </div>
        {/each}
      </div>

      <div class="td-controls">
        {#each meta.controls as ctrl (ctrl.key)}
          {#if ctrl.kind === 'choice'}
            <div class="td-ctrl-block">
              <div class="td-ctrl-label">{ctrl.label[appStore.locale]}</div>
              <div class="td-choice-row">
                {#each ctrl.options as opt (opt.value)}
                  <button
                    type="button"
                    class="td-choice-btn"
                    class:active={params[ctrl.key] === opt.value}
                    onclick={() => updateParam(ctrl.key, opt.value)}
                  >
                    {opt.label[appStore.locale]}
                  </button>
                {/each}
              </div>
            </div>
          {:else if ctrl.kind === 'slider'}
            <div class="td-ctrl-block">
              <div class="td-slider-head">
                <label for={`td-sl-${meta.id}-${ctrl.key}`} class="td-ctrl-label">
                  {ctrl.label[appStore.locale]}
                </label>
                <span class="td-slider-val mono tabular">
                  {params[ctrl.key]}{ctrl.unit ?? ''}
                </span>
              </div>
              <input
                id={`td-sl-${meta.id}-${ctrl.key}`}
                type="range"
                class="td-range"
                min={ctrl.min}
                max={ctrl.max}
                step={ctrl.step}
                value={Number(params[ctrl.key] ?? ctrl.min)}
                oninput={(e) => updateParam(ctrl.key, Number((e.target as HTMLInputElement).value))}
              />
            </div>
          {:else if ctrl.kind === 'toggle'}
            <button
              type="button"
              class="td-toggle-btn"
              class:on={Boolean(params[ctrl.key])}
              aria-pressed={Boolean(params[ctrl.key])}
              onclick={() => updateParam(ctrl.key, !Boolean(params[ctrl.key]))}
            >
              <span>{ctrl.label[appStore.locale]}</span>
              <span class="mono td-toggle-state">{Boolean(params[ctrl.key]) ? 'ON' : 'OFF'}</span>
            </button>
          {/if}
        {/each}
      </div>
    </aside>
  </div>
</section>

<style>
  .td-fs-backdrop {
    position: fixed;
    inset: 0;
    z-index: 59;
    border: 0;
    background: rgba(12, 15, 18, 0.78);
    backdrop-filter: blur(4px);
  }

  .td-host {
    padding: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

  .td-host.expanded {
    position: fixed;
    inset: 16px;
    z-index: 60;
    max-height: calc(100dvh - 32px);
  }

  .td-topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--rule);
    background: var(--paper-elevated);
    flex-wrap: wrap;
  }

  .td-title-wrap {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .td-badge {
    font-size: 0.68rem;
    font-weight: 800;
    padding: 3px 7px;
    border-radius: 5px;
    background: var(--accent-tint);
    border: 1px solid var(--accent-tint-strong);
    color: var(--accent);
    white-space: nowrap;
  }

  .td-title {
    margin: 0;
    font-size: 0.94rem;
    line-height: 1.25;
  }

  .td-sub {
    margin: 2px 0 0;
    font-size: 0.76rem;
    color: var(--muted);
    line-height: 1.35;
  }

  .td-top-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .td-seg {
    display: inline-flex;
    padding: 2px;
    border-radius: 7px;
    border: 1px solid var(--rule-strong);
    background: var(--paper-card);
  }

  .td-seg-btn {
    border: 0;
    background: transparent;
    color: var(--muted);
    font-size: 0.74rem;
    font-weight: 600;
    padding: 4px 8px;
    border-radius: 5px;
    cursor: pointer;
    white-space: nowrap;
  }

  .td-seg-btn.active {
    background: var(--accent-btn);
    color: #ffffff;
  }

  .td-btn {
    border: 1px solid var(--rule-strong);
    background: var(--paper-card);
    color: var(--ink);
    border-radius: 7px;
    padding: 4px 10px;
    font-size: 0.74rem;
    font-weight: 650;
    cursor: pointer;
    white-space: nowrap;
  }

  .td-btn.accent {
    border-color: var(--accent);
    color: var(--accent);
    background: var(--accent-tint);
  }

  .td-btn.accent.playing {
    background: var(--accent-btn);
    color: #ffffff;
  }

  .td-split {
    display: grid;
    grid-template-columns: minmax(0, 1.45fr) minmax(300px, 0.95fr);
    min-height: 0;
    flex: 1;
  }

  .td-host.expanded .td-split {
    overflow: hidden;
  }

  .td-stage-col {
    display: flex;
    flex-direction: column;
    min-width: 0;
    border-right: 1px solid var(--rule);
  }

  .td-viewport-wrap {
    position: relative;
    width: 100%;
    min-height: 360px;
    flex: 1;
    background: var(--paper);
    overflow: hidden;
  }

  .td-canvas {
    display: block;
    width: 100%;
    height: 100%;
    cursor: grab;
    touch-action: none;
  }

  .td-canvas:active {
    cursor: grabbing;
  }

  .td-fallback {
    padding: 32px 20px;
    text-align: center;
    color: var(--muted);
    font-size: 0.88rem;
  }

  .td-cam-overlay {
    position: absolute;
    left: 10px;
    bottom: 10px;
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
    z-index: 3;
  }

  .td-cam-pill {
    border: 1px solid var(--rule-strong);
    background: color-mix(in srgb, var(--paper-card) 88%, transparent);
    backdrop-filter: blur(4px);
    color: var(--ink);
    border-radius: 5px;
    padding: 3px 8px;
    font-size: 0.7rem;
    font-weight: 650;
    cursor: pointer;
    white-space: nowrap;
  }

  .td-cam-pill.active {
    border-color: var(--accent);
    background: var(--accent-btn);
    color: #ffffff;
  }

  .td-beat-bar {
    padding: 8px 12px;
    border-top: 1px solid var(--rule);
    background: var(--paper-elevated);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .td-beat-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .td-beat-pill {
    border: 1px solid var(--rule-strong);
    background: var(--paper-card);
    color: var(--muted);
    border-radius: 5px;
    padding: 3px 8px;
    font-size: 0.7rem;
    cursor: pointer;
    white-space: nowrap;
  }

  .td-beat-pill.active {
    border-color: var(--accent);
    background: var(--accent-tint);
    color: var(--accent);
    font-weight: 700;
  }

  .td-beat-caption {
    margin: 0;
    font-size: 0.8rem;
    line-height: 1.4;
    color: var(--ink);
  }

  .td-beat-caption.muted {
    color: var(--muted);
    font-size: 0.75rem;
  }

  .td-console {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow-y: auto;
    background: var(--paper-card);
  }

  .td-verdict {
    padding: 10px 11px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--accent);
    background: var(--accent-tint);
  }

  .td-verdict.good {
    border-color: var(--sage);
    background: var(--sage-tint);
  }

  .td-verdict.danger {
    border-color: var(--danger);
    background: var(--danger-tint);
  }

  .td-v-title {
    display: block;
    font-size: 0.82rem;
    line-height: 1.3;
    margin-bottom: 3px;
  }

  .td-v-detail {
    margin: 0;
    font-size: 0.77rem;
    line-height: 1.42;
    color: var(--ink);
  }

  .td-metrics-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }

  .td-metric {
    padding: 8px 9px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--rule);
    background: var(--paper-elevated);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .td-m-label {
    font-size: 0.69rem;
    color: var(--muted);
    line-height: 1.25;
  }

  .td-m-val {
    font-size: 0.98rem;
    font-weight: 800;
    display: flex;
    align-items: baseline;
    gap: 4px;
    flex-wrap: wrap;
  }

  .td-m-val small {
    font-size: 0.68rem;
    font-weight: 600;
    color: var(--muted);
  }

  .td-metric.good .td-m-val span {
    color: var(--sage);
  }

  .td-metric.danger .td-m-val span {
    color: var(--danger);
  }

  .td-metric.accent .td-m-val span {
    color: var(--accent);
  }

  .td-m-track {
    height: 4px;
    border-radius: 99px;
    background: var(--rule);
    overflow: hidden;
  }

  .td-m-fill {
    height: 100%;
    background: var(--accent);
    transition: width 160ms ease;
  }

  .td-metric.good .td-m-fill {
    background: var(--sage);
  }

  .td-metric.danger .td-m-fill {
    background: var(--danger);
  }

  .td-controls {
    display: flex;
    flex-direction: column;
    gap: 9px;
  }

  .td-ctrl-block {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .td-ctrl-label {
    font-size: 0.74rem;
    font-weight: 650;
    color: var(--muted);
  }

  .td-choice-row {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .td-choice-btn {
    border: 1px solid var(--rule-strong);
    background: var(--paper);
    color: var(--ink);
    border-radius: 6px;
    padding: 4px 9px;
    font-size: 0.74rem;
    font-weight: 600;
    cursor: pointer;
  }

  .td-choice-btn.active {
    border-color: var(--accent);
    background: var(--accent-tint);
    color: var(--accent);
    font-weight: 700;
  }

  .td-slider-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .td-slider-val {
    font-size: 0.76rem;
    font-weight: 700;
    color: var(--accent);
  }

  .td-range {
    width: 100%;
    accent-color: var(--accent);
  }

  .td-toggle-btn {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--rule-strong);
    background: var(--paper);
    color: var(--ink);
    font-size: 0.76rem;
    font-weight: 650;
    cursor: pointer;
  }

  .td-toggle-btn.on {
    border-color: var(--sage);
    background: var(--sage-tint);
  }

  .td-toggle-state {
    font-size: 0.7rem;
    padding: 1px 6px;
    border-radius: 4px;
    background: var(--paper-card);
    border: 1px solid var(--rule);
  }

  @media (max-width: 980px) {
    .td-split {
      grid-template-columns: 1fr;
    }
    .td-stage-col {
      border-right: 0;
      border-bottom: 1px solid var(--rule);
    }
    .td-viewport-wrap {
      min-height: 290px;
    }
  }

  @media (max-width: 640px) {
    .td-title-wrap {
      flex-direction: column;
      align-items: flex-start;
      gap: 4px;
    }
  }
</style>
