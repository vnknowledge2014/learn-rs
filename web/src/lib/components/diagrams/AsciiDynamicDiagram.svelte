<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import {
    parseAsciiDiagram,
    type AsciiNode,
    type AsciiNodeAccent,
    type ParsedAsciiScene,
  } from '../../diagrams/asciiParser';
  import { acquireWebglSlot, releaseWebglSlot } from '../../diagrams/webglPool';
  import { appStore } from '../../state/store.svelte';

  let { code }: { code: string } = $props();

  type ViewMode = '2d' | '3d' | 'ascii';

  const instanceId = `ascii-diag-${Math.random().toString(36).slice(2, 10)}`;

  const scene: ParsedAsciiScene = $derived(parseAsciiDiagram(code));

  let mode = $state<ViewMode>('2d');
  let playing = $state(true);
  let activeStep = $state(0);
  let selectedNodeId = $state<string | null>(null);
  let expanded = $state(false);
  let copied = $state(false);
  let isVisible = $state(true);
  let isTabHidden = $state(false);
  let reducedMotion = $state(false);

  // Lazy-loaded 3D component
  let Scene3DComp = $state<typeof import('./AsciiScene3D.svelte').default | null>(null);
  let loading3D = $state(false);
  let load3DErr = $state('');

  let cardEl: HTMLElement | undefined = $state();
  let dialogEl: HTMLDialogElement | undefined = $state();
  let stageEl: HTMLDivElement | undefined = $state();

  interface ComputedEdgePath {
    id: string;
    d: string;
    labelX: number;
    labelY: number;
    label?: string;
    active: boolean;
    bidirectional: boolean;
  }

  let edgePaths = $state<ComputedEdgePath[]>([]);
  let stageDims = $state({ w: 600, h: 240 });

  const topologyLabel = $derived.by(() => {
    const vi = appStore.locale === 'vi';
    switch (scene.topology) {
      case 'comparison-grid':
        return vi ? 'Lưới đối chiếu' : 'Comparison Grid';
      case 'flow-graph':
        return vi ? 'Luồng kiến trúc' : 'Architecture Flow';
      case 'tree':
        return vi ? 'Cây phân cấp' : 'Tree Hierarchy';
      case 'pipeline':
        return vi ? 'Đường ống' : 'Pipeline';
      case 'layered-card':
        return vi ? 'Thẻ phân tầng' : 'Layered Card';
    }
  });

  const activeNode = $derived.by<AsciiNode | null>(() => {
    if (selectedNodeId) {
      const sel = scene.nodes.find((n) => n.id === selectedNodeId);
      if (sel) return sel;
    }
    return (
      scene.nodes.find((n) => n.stepOrder === activeStep) ??
      scene.nodes[activeStep % Math.max(1, scene.nodes.length)] ??
      scene.nodes[0] ??
      null
    );
  });

  const flowLayers = $derived.by(() => {
    const map = new Map<number, AsciiNode[]>();
    for (const node of scene.nodes) {
      const arr = map.get(node.layer) ?? [];
      arr.push(node);
      map.set(node.layer, arr);
    }
    return [...map.entries()]
      .sort((a, b) => a[0] - b[0])
      .map(([layer, nodes]) => ({
        layer,
        nodes: [...nodes].sort((a, b) => a.x - b.x),
      }));
  });

  const ACCENT_COLORS: Record<AsciiNodeAccent, string> = {
    primary: 'var(--accent)',
    memory: '#0284c7',
    success: 'var(--sage)',
    warn: '#d97706',
    danger: 'var(--danger)',
    neutral: 'var(--muted)',
  };

  function stepPrev() {
    const total = Math.max(1, scene.totalSteps);
    activeStep = (activeStep - 1 + total) % total;
    selectedNodeId = null;
  }

  function stepNext() {
    const total = Math.max(1, scene.totalSteps);
    activeStep = (activeStep + 1) % total;
    selectedNodeId = null;
  }

  function togglePlay() {
    playing = !playing;
  }

  async function switchMode(next: ViewMode) {
    if (next === mode) return;
    if (next !== '3d') {
      releaseWebglSlot(instanceId);
      mode = next;
      if (next === '2d') {
        await tick();
        recomputeFlowEdges();
      }
      return;
    }

    acquireWebglSlot(instanceId, () => {
      if (mode === '3d') {
        mode = '2d';
      }
    });
    mode = '3d';
    if (!Scene3DComp && !loading3D) {
      loading3D = true;
      load3DErr = '';
      try {
        const mod = await import('./AsciiScene3D.svelte');
        Scene3DComp = mod.default;
      } catch (err) {
        load3DErr = err instanceof Error ? err.message : 'Failed to load 3D engine';
      } finally {
        loading3D = false;
      }
    }
  }

  async function copyAscii() {
    try {
      await navigator.clipboard?.writeText(code);
      copied = true;
      setTimeout(() => {
        copied = false;
      }, 1600);
    } catch {
      // Clipboard unavailable in restricted context
    }
  }

  function openLightbox() {
    if (!dialogEl) return;
    expanded = true;
    if (!dialogEl.open) {
      dialogEl.showModal();
    }
  }

  function closeLightbox() {
    if (dialogEl?.open) {
      dialogEl.close();
    }
    expanded = false;
  }

  function recomputeFlowEdges() {
    if (!stageEl || scene.topology !== 'flow-graph') {
      edgePaths = [];
      return;
    }
    const baseRect = stageEl.getBoundingClientRect();
    if (baseRect.width < 20 || baseRect.height < 20) return;
    stageDims = { w: baseRect.width, h: baseRect.height };

    const cardEls = stageEl.querySelectorAll<HTMLElement>('[data-fg-node]');
    const rectMap = new Map<string, { cx: number; cy: number; left: number; right: number; top: number; bottom: number }>();
    for (const el of cardEls) {
      const id = el.dataset.fgNode;
      if (!id) continue;
      const r = el.getBoundingClientRect();
      const left = r.left - baseRect.left;
      const top = r.top - baseRect.top;
      rectMap.set(id, {
        cx: left + r.width / 2,
        cy: top + r.height / 2,
        left,
        right: left + r.width,
        top,
        bottom: top + r.height,
      });
    }

    const out: ComputedEdgePath[] = [];
    for (const edge of scene.edges) {
      const a = rectMap.get(edge.from);
      const b = rectMap.get(edge.to);
      if (!a || !b) continue;

      const sameRow = Math.abs(a.cy - b.cy) < 28;
      let x1: number;
      let y1: number;
      let x2: number;
      let y2: number;
      let d: string;

      if (sameRow) {
        if (a.cx <= b.cx) {
          x1 = a.right + 2;
          x2 = b.left - 2;
        } else {
          x1 = a.left - 2;
          x2 = b.right + 2;
        }
        y1 = a.cy;
        y2 = b.cy;
        const mx = (x1 + x2) / 2;
        d = `M ${x1.toFixed(1)} ${y1.toFixed(1)} C ${mx.toFixed(1)} ${y1.toFixed(1)}, ${mx.toFixed(1)} ${y2.toFixed(1)}, ${x2.toFixed(1)} ${y2.toFixed(1)}`;
      } else {
        if (a.cy <= b.cy) {
          y1 = a.bottom + 2;
          y2 = b.top - 2;
        } else {
          y1 = a.top - 2;
          y2 = b.bottom + 2;
        }
        x1 = a.cx;
        x2 = b.cx;
        const my = (y1 + y2) / 2;
        d = `M ${x1.toFixed(1)} ${y1.toFixed(1)} C ${x1.toFixed(1)} ${my.toFixed(1)}, ${x2.toFixed(1)} ${my.toFixed(1)}, ${x2.toFixed(1)} ${y2.toFixed(1)}`;
      }

      out.push({
        id: edge.id,
        d,
        labelX: (x1 + x2) / 2,
        labelY: (y1 + y2) / 2,
        label: edge.label,
        active: edge.stepOrder === activeStep,
        bidirectional: edge.direction === 'bidirectional',
      });
    }
    edgePaths = out;
  }

  // Step timer respecting visibility, hidden tab, reduced motion, and mode
  $effect(() => {
    if (!playing || !isVisible || isTabHidden || reducedMotion || mode === 'ascii' || scene.totalSteps <= 1) {
      return;
    }
    const timer = window.setInterval(() => {
      activeStep = (activeStep + 1) % Math.max(1, scene.totalSteps);
    }, 2400);
    return () => window.clearInterval(timer);
  });

  // Reset state cleanly if `code` prop changes across chapters
  $effect(() => {
    void scene;
    activeStep = 0;
    selectedNodeId = null;
    tick().then(recomputeFlowEdges);
  });

  $effect(() => {
    void activeStep;
    void mode;
    tick().then(recomputeFlowEdges);
  });

  onMount(() => {
    const mql = window.matchMedia('(prefers-reduced-motion: reduce)');
    reducedMotion = mql.matches;
    if (reducedMotion) playing = false;
    const onMotion = () => {
      reducedMotion = mql.matches;
      if (reducedMotion) playing = false;
    };
    mql.addEventListener('change', onMotion);

    const onVisChange = () => {
      isTabHidden = document.hidden;
    };
    document.addEventListener('visibilitychange', onVisChange);

    let cleanupVisibility: (() => void) | null = null;
    if (cardEl) {
      if ('contentVisibility' in document.documentElement.style) {
        const onCvChange = (ev: Event) => {
          const cvEvent = ev as Event & { skipped?: boolean };
          isVisible = !cvEvent.skipped;
        };
        cardEl.addEventListener('contentvisibilityautostatechange', onCvChange);
        cleanupVisibility = () => cardEl?.removeEventListener('contentvisibilityautostatechange', onCvChange);
      } else if ('IntersectionObserver' in window) {
        const io = new IntersectionObserver(
          (entries) => {
            isVisible = entries.some((e) => e.isIntersecting);
          },
          { rootMargin: '180px 0px' },
        );
        io.observe(cardEl);
        cleanupVisibility = () => io.disconnect();
      }
    }

    let ro: ResizeObserver | null = null;
    if (stageEl && 'ResizeObserver' in window) {
      ro = new ResizeObserver(() => recomputeFlowEdges());
      ro.observe(stageEl);
    }

    tick().then(recomputeFlowEdges);

    return () => {
      mql.removeEventListener('change', onMotion);
      document.removeEventListener('visibilitychange', onVisChange);
      cleanupVisibility?.();
      ro?.disconnect();
    };
  });

  onDestroy(() => {
    releaseWebglSlot(instanceId);
  });
</script>

<figure
  class="ascii-dyn-card"
  bind:this={cardEl}
  aria-label={scene.title}
>
  <header class="ascii-dyn-head">
    <div class="ascii-dyn-title-wrap">
      <span class="ascii-topo-badge">{topologyLabel}</span>
      <strong class="ascii-dyn-title">{scene.title}</strong>
    </div>

    <div class="ascii-dyn-controls">
      <div
        class="ascii-mode-tabs"
        role="tablist"
        aria-label={appStore.locale === 'vi' ? 'Chế độ hiển thị sơ đồ' : 'Diagram display mode'}
      >
        <button
          type="button"
          role="tab"
          aria-selected={mode === '2d'}
          class="ascii-tab-btn"
          class:active={mode === '2d'}
          onclick={() => switchMode('2d')}
        >
          {appStore.locale === 'vi' ? 'Động 2D' : '2D Flow'}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={mode === '3d'}
          class="ascii-tab-btn"
          class:active={mode === '3d'}
          onclick={() => switchMode('3d')}
        >
          3D
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={mode === 'ascii'}
          class="ascii-tab-btn"
          class:active={mode === 'ascii'}
          onclick={() => switchMode('ascii')}
        >
          ASCII
        </button>
      </div>

      {#if mode !== 'ascii'}
        <div class="ascii-play-group">
          <button
            type="button"
            class="ascii-icon-btn"
            onclick={stepPrev}
            aria-label={appStore.locale === 'vi' ? 'Bước trước' : 'Previous step'}
          >
            ◀
          </button>
          <button
            type="button"
            class="ascii-play-btn"
            onclick={togglePlay}
          >
            {playing
              ? appStore.locale === 'vi'
                ? 'Tạm dừng'
                : 'Pause'
              : appStore.locale === 'vi'
                ? 'Phát'
                : 'Play'}
          </button>
          <button
            type="button"
            class="ascii-icon-btn"
            onclick={stepNext}
            aria-label={appStore.locale === 'vi' ? 'Bước kế tiếp' : 'Next step'}
          >
            ▶
          </button>
          <span class="ascii-step-pill mono">
            {activeStep + 1}/{scene.totalSteps}
          </span>
        </div>
      {/if}

      <div class="ascii-util-group">
        <button
          type="button"
          class="ascii-util-btn"
          onclick={openLightbox}
          title={appStore.locale === 'vi' ? 'Mở rộng toàn màn hình' : 'Expand diagram'}
        >
          {appStore.locale === 'vi' ? 'Mở rộng' : 'Expand'}
        </button>
        <button
          type="button"
          class="ascii-util-btn"
          onclick={copyAscii}
          title={appStore.locale === 'vi' ? 'Sao chép nguồn ASCII' : 'Copy ASCII source'}
        >
          {copied
            ? appStore.locale === 'vi'
              ? '✓ Đã chép'
              : '✓ Copied'
            : appStore.locale === 'vi'
              ? 'Sao chép'
              : 'Copy'}
        </button>
      </div>
    </div>
  </header>

  <div class="ascii-dyn-body">
    {#if mode === 'ascii'}
      <pre class="ast-ascii-pre mono">{code}</pre>
    {:else if mode === '3d'}
      {#if expanded}
        <div class="ascii-3d-placeholder">
          {appStore.locale === 'vi'
            ? 'Đang hiển thị mô hình 3D trong hộp thoại mở rộng…'
            : 'Rendering 3D model inside expanded dialog…'}
        </div>
      {:else if loading3D}
        <div class="ascii-3d-placeholder">
          {appStore.locale === 'vi' ? 'Đang khởi tạo bộ dựng 3D Three.js…' : 'Initializing 3D Three.js scene…'}
        </div>
      {:else if load3DErr}
        <div class="ascii-3d-err">{load3DErr}</div>
      {:else if Scene3DComp}
        <Scene3DComp
          {scene}
          {activeStep}
          {playing}
          visible={isVisible && !isTabHidden}
          {selectedNodeId}
          onSelectNode={(id) => (selectedNodeId = id)}
        />
      {/if}
    {:else}
      <!-- Động 2D Interactive Topologies -->
      {#if scene.topology === 'comparison-grid'}
        <div class="topo-grid">
          {#each scene.nodes as node (node.id)}
            {@const active = node.stepOrder === activeStep || node.id === selectedNodeId}
            <button
              type="button"
              class="topo-card"
              class:active
              style={`--node-accent: ${ACCENT_COLORS[node.accent]}`}
              onclick={() => (selectedNodeId = node.id)}
            >
              <div class="topo-card-stripe"></div>
              <div class="topo-card-head">
                <span class="topo-step-num mono">#{node.stepOrder + 1}</span>
                <span class="topo-card-title">{node.title}</span>
              </div>
              <ul class="topo-lines">
                {#each node.lines as line, lIdx (lIdx)}
                  <li class="mono">{line}</li>
                {/each}
              </ul>
            </button>
          {/each}
        </div>
      {:else if scene.topology === 'pipeline'}
        <div class="topo-pipeline">
          {#each scene.nodes as node, idx (node.id)}
            {@const active = node.stepOrder === activeStep || node.id === selectedNodeId}
            <button
              type="button"
              class="pipe-node"
              class:active
              style={`--node-accent: ${ACCENT_COLORS[node.accent]}`}
              onclick={() => (selectedNodeId = node.id)}
            >
              <span class="topo-step-num mono">#{idx + 1}</span>
              <span class="pipe-title">{node.title}</span>
              {#if node.lines.length > 0}
                <span class="pipe-detail mono">{node.lines[0]}</span>
              {/if}
            </button>
            {#if idx < scene.nodes.length - 1}
              {@const edge = scene.edges[idx]}
              <div
                class="pipe-arrow"
                class:active={edge?.stepOrder === activeStep}
                aria-hidden="true"
              >
                <span class="pipe-line"></span>
                {#if edge?.label}
                  <span class="pipe-arrow-lbl">{edge.label}</span>
                {/if}
                <span class="pipe-tip">►</span>
              </div>
            {/if}
          {/each}
        </div>
      {:else if scene.topology === 'tree'}
        <div class="topo-tree">
          {#each scene.nodes as node (node.id)}
            {@const active = node.stepOrder === activeStep || node.id === selectedNodeId}
            <button
              type="button"
              class="tree-row"
              class:active
              style={`--tree-depth: ${node.layer}; --node-accent: ${ACCENT_COLORS[node.accent]}`}
              onclick={() => (selectedNodeId = node.id)}
            >
              {#if node.layer > 0}
                <span class="tree-elbow mono" aria-hidden="true">└─</span>
              {:else}
                <span class="tree-root-dot" aria-hidden="true">●</span>
              {/if}
              <span class="tree-title">{node.title}</span>
              {#if node.lines.length > 0}
                <span class="tree-meta mono">{node.lines.join(' · ')}</span>
              {/if}
            </button>
          {/each}
        </div>
      {:else if scene.topology === 'layered-card'}
        <div class="topo-stack">
          {#each scene.nodes as node, idx (node.id)}
            {@const active = node.stepOrder === activeStep || node.id === selectedNodeId}
            <button
              type="button"
              class="stack-slab"
              class:active
              style={`--node-accent: ${ACCENT_COLORS[node.accent]}`}
              onclick={() => (selectedNodeId = node.id)}
            >
              <div class="stack-head">
                <span class="topo-step-num mono">L{idx + 1}</span>
                <span class="stack-title">{node.title}</span>
              </div>
              {#if node.lines.length > 0}
                <div class="stack-lines mono">
                  {#each node.lines as line, lIdx (lIdx)}
                    <div>{line}</div>
                  {/each}
                </div>
              {/if}
            </button>
            {#if idx < scene.nodes.length - 1}
              <div
                class="stack-connector"
                class:active={scene.edges[idx]?.stepOrder === activeStep}
                aria-hidden="true"
              >
                ▼
              </div>
            {/if}
          {/each}
        </div>
      {:else}
        <!-- flow-graph: responsive HTML card layers + dynamically measured curved SVG edges -->
        <div class="fg-stage" bind:this={stageEl}>
          {#if edgePaths.length > 0}
            <svg
              class="fg-edges-svg"
              viewBox={`0 0 ${Math.max(100, stageDims.w)} ${Math.max(80, stageDims.h)}`}
              aria-hidden="true"
            >
              <defs>
                <marker
                  id={`${instanceId}-arrow`}
                  viewBox="0 0 10 10"
                  refX="8"
                  refY="5"
                  markerWidth="6"
                  markerHeight="6"
                  orient="auto-start-reverse"
                >
                  <path d="M 0 1 L 10 5 L 0 9 z" fill="currentColor" />
                </marker>
              </defs>
              {#each edgePaths as ep (ep.id)}
                <g class="fg-edge" class:active={ep.active}>
                  <path
                    d={ep.d}
                    fill="none"
                    class="fg-edge-path"
                    marker-end={`url(#${instanceId}-arrow)`}
                    marker-start={ep.bidirectional ? `url(#${instanceId}-arrow)` : undefined}
                  />
                  {#if ep.active && playing && !reducedMotion && isVisible && !isTabHidden}
                    <circle r="4" class="fg-packet">
                      <animateMotion dur="1.4s" repeatCount="indefinite" path={ep.d} />
                    </circle>
                  {/if}
                  {#if ep.label}
                    <text x={ep.labelX} y={ep.labelY - 5} class="fg-edge-label" text-anchor="middle">
                      {ep.label}
                    </text>
                  {/if}
                </g>
              {/each}
            </svg>
          {/if}

          <div class="fg-layers">
            {#each flowLayers as layerRow (layerRow.layer)}
              <div class="fg-row">
                {#each layerRow.nodes as node (node.id)}
                  {@const active = node.stepOrder === activeStep || node.id === selectedNodeId}
                  <button
                    type="button"
                    data-fg-node={node.id}
                    class="fg-node-card"
                    class:active
                    style={`--node-accent: ${ACCENT_COLORS[node.accent]}`}
                    onclick={() => (selectedNodeId = node.id)}
                  >
                    <div class="topo-card-stripe"></div>
                    <div class="topo-card-head">
                      <span class="topo-step-num mono">#{node.stepOrder + 1}</span>
                      <span class="topo-card-title">{node.title}</span>
                    </div>
                    {#if node.subtitle}
                      <div class="fg-node-sub">{node.subtitle}</div>
                    {/if}
                    {#if node.lines.length > 0}
                      <ul class="topo-lines compact">
                        {#each node.lines.slice(0, 5) as line, lIdx (lIdx)}
                          <li class="mono">{line}</li>
                        {/each}
                      </ul>
                    {/if}
                  </button>
                {/each}
              </div>
            {/each}
          </div>
        </div>
      {/if}

      {#if activeNode}
        <div class="ascii-inspector">
          <span class="inspector-badge mono" style={`background: ${ACCENT_COLORS[activeNode.accent]}`}>
            #{activeNode.stepOrder + 1}
          </span>
          <strong class="inspector-title">{activeNode.title}</strong>
          {#if activeNode.lines.length > 0}
            <span class="inspector-sep">—</span>
            <span class="inspector-detail mono">{activeNode.lines.join(' · ')}</span>
          {/if}
        </div>
      {/if}
    {/if}
  </div>
</figure>

<!-- Native top-layer modal dialog (modern web standard — never clipped by content-visibility) -->
<dialog class="ascii-dialog" bind:this={dialogEl} onclose={() => (expanded = false)}>
  <div class="ascii-dialog-head">
    <div>
      <span class="ascii-topo-badge">{topologyLabel}</span>
      <strong class="ascii-dyn-title">{scene.title}</strong>
    </div>
    <button type="button" class="ascii-util-btn" onclick={closeLightbox}>
      {appStore.locale === 'vi' ? 'Đóng (Esc)' : 'Close (Esc)'}
    </button>
  </div>
  <div class="ascii-dialog-body">
    {#if mode === '3d' && Scene3DComp && expanded}
      <Scene3DComp
        {scene}
        {activeStep}
        {playing}
        visible={!isTabHidden}
        {selectedNodeId}
        onSelectNode={(id) => (selectedNodeId = id)}
      />
    {:else}
      <pre class="ast-ascii-pre mono">{code}</pre>
    {/if}
  </div>
</dialog>

<style>
  .ascii-dyn-card {
    margin: 0.9rem 0;
    border: 1px solid var(--rule);
    border-radius: 10px;
    background: var(--paper-card);
    overflow: hidden;
    content-visibility: auto;
    contain-intrinsic-size: auto none auto 360px;
  }

  .ascii-dyn-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.55rem;
    padding: 0.55rem 0.85rem;
    border-bottom: 1px solid var(--rule);
    background: var(--paper-elevated);
  }

  .ascii-dyn-title-wrap {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
  }

  .ascii-topo-badge {
    font-size: 0.68rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 0.16rem 0.45rem;
    border-radius: 5px;
    background: var(--accent);
    color: #fff;
    white-space: nowrap;
  }

  .ascii-dyn-title {
    font-size: 0.84rem;
    color: var(--ink);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ascii-dyn-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem;
  }

  .ascii-mode-tabs {
    display: inline-flex;
    border: 1px solid var(--rule);
    border-radius: 7px;
    overflow: hidden;
    background: var(--paper-card);
  }

  .ascii-tab-btn {
    border: 0;
    background: transparent;
    color: var(--muted);
    padding: 0.25rem 0.6rem;
    font-size: 0.74rem;
    font-weight: 600;
    cursor: pointer;
  }

  .ascii-tab-btn.active {
    background: var(--accent);
    color: #fff;
  }

  .ascii-play-group,
  .ascii-util-group {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
  }

  .ascii-icon-btn,
  .ascii-play-btn,
  .ascii-util-btn {
    border: 1px solid var(--rule);
    background: var(--paper-card);
    color: var(--ink);
    border-radius: 6px;
    padding: 0.22rem 0.52rem;
    font-size: 0.74rem;
    font-weight: 600;
    cursor: pointer;
  }

  .ascii-icon-btn:hover,
  .ascii-play-btn:hover,
  .ascii-util-btn:hover {
    border-color: var(--accent);
    color: var(--accent);
  }

  .ascii-step-pill {
    font-size: 0.72rem;
    color: var(--muted);
    padding: 0 0.25rem;
  }

  .ascii-dyn-body {
    padding: 0.85rem;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }

  .ast-ascii-pre {
    margin: 0;
    font-size: 0.77rem;
    line-height: 1.24;
    color: var(--ink);
    white-space: pre;
    overflow-x: auto;
    padding: 0.4rem 0.25rem;
  }

  /* Topology: comparison-grid */
  .topo-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 0.7rem;
  }

  .topo-card,
  .fg-node-card {
    text-align: left;
    border: 1px solid var(--rule);
    border-radius: 9px;
    background: var(--paper-elevated);
    padding: 0.65rem 0.75rem 0.7rem;
    position: relative;
    overflow: hidden;
    cursor: pointer;
    transition: border-color 180ms ease, transform 180ms ease;
    color: var(--ink);
  }

  .topo-card-stripe {
    position: absolute;
    inset: 0 0 auto 0;
    height: 3px;
    background: var(--node-accent, var(--accent));
  }

  .topo-card.active,
  .fg-node-card.active,
  .pipe-node.active,
  .tree-row.active,
  .stack-slab.active {
    border-color: var(--node-accent, var(--accent));
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--node-accent, var(--accent)) 22%, transparent);
  }

  @media (prefers-reduced-motion: no-preference) {
    .topo-card.active,
    .fg-node-card.active,
    .pipe-node.active {
      transform: translateY(-2px);
    }
  }

  .topo-card-head {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    margin-bottom: 0.4rem;
  }

  .topo-step-num {
    font-size: 0.68rem;
    font-weight: 700;
    padding: 0.08rem 0.35rem;
    border-radius: 4px;
    background: var(--node-accent, var(--accent));
    color: #fff;
    flex-shrink: 0;
  }

  .topo-card-title {
    font-size: 0.82rem;
    font-weight: 700;
    color: var(--ink);
    line-height: 1.3;
  }

  .topo-lines {
    margin: 0;
    padding-left: 0.95rem;
    font-size: 0.73rem;
    line-height: 1.45;
    color: var(--muted);
  }

  .topo-lines.compact {
    font-size: 0.71rem;
  }

  /* Topology: pipeline */
  .topo-pipeline {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem;
  }

  .pipe-node {
    flex: 1 1 135px;
    min-width: 120px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.25rem;
    border: 1px solid var(--rule);
    border-left: 3px solid var(--node-accent, var(--accent));
    border-radius: 8px;
    background: var(--paper-elevated);
    padding: 0.5rem 0.65rem;
    cursor: pointer;
    color: var(--ink);
    text-align: left;
    transition: border-color 180ms ease, transform 180ms ease;
  }

  .pipe-title {
    font-size: 0.8rem;
    font-weight: 700;
  }

  .pipe-detail {
    font-size: 0.69rem;
    color: var(--muted);
  }

  .pipe-arrow {
    display: inline-flex;
    align-items: center;
    gap: 0.2rem;
    color: var(--muted);
    font-size: 0.72rem;
  }

  .pipe-line {
    width: 18px;
    height: 2px;
    background: currentColor;
  }

  .pipe-arrow.active {
    color: var(--accent);
  }

  .pipe-arrow-lbl {
    font-size: 0.68rem;
    padding: 0.05rem 0.25rem;
    border-radius: 4px;
    background: var(--paper-card);
  }

  /* Topology: tree */
  .topo-tree {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }

  .tree-row {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.45rem;
    margin-left: calc(var(--tree-depth, 0) * 1.15rem);
    border: 1px solid var(--rule);
    border-left: 3px solid var(--node-accent, var(--accent));
    border-radius: 7px;
    background: var(--paper-elevated);
    padding: 0.4rem 0.65rem;
    cursor: pointer;
    color: var(--ink);
    text-align: left;
  }

  .tree-elbow,
  .tree-root-dot {
    color: var(--node-accent, var(--accent));
    font-weight: 700;
    font-size: 0.78rem;
  }

  .tree-title {
    font-size: 0.81rem;
    font-weight: 700;
  }

  .tree-meta {
    font-size: 0.72rem;
    color: var(--muted);
  }

  /* Topology: layered-card */
  .topo-stack {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 0.3rem;
  }

  .stack-slab {
    border: 1px solid var(--rule);
    border-left: 4px solid var(--node-accent, var(--accent));
    border-radius: 8px;
    background: var(--paper-elevated);
    padding: 0.55rem 0.75rem;
    text-align: left;
    cursor: pointer;
    color: var(--ink);
  }

  .stack-head {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }

  .stack-title {
    font-size: 0.82rem;
    font-weight: 700;
  }

  .stack-lines {
    margin-top: 0.32rem;
    font-size: 0.72rem;
    line-height: 1.45;
    color: var(--muted);
  }

  .stack-connector {
    text-align: center;
    font-size: 0.72rem;
    color: var(--muted);
  }

  .stack-connector.active {
    color: var(--accent);
  }

  /* Topology: flow-graph */
  .fg-stage {
    position: relative;
    padding: 0.35rem 0.25rem;
  }

  .fg-edges-svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    overflow: visible;
    z-index: 0;
  }

  .fg-edge {
    color: var(--rule);
  }

  .fg-edge.active {
    color: var(--accent);
  }

  .fg-edge-path {
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-dasharray: 5 4;
  }

  .fg-edge.active .fg-edge-path {
    stroke-width: 2.3;
    stroke-dasharray: 6 3;
  }

  @media (prefers-reduced-motion: no-preference) {
    .fg-edge.active .fg-edge-path {
      animation: fgDashFlow 0.9s linear infinite;
    }
  }

  @keyframes fgDashFlow {
    to {
      stroke-dashoffset: -18;
    }
  }

  .fg-packet {
    fill: var(--accent);
  }

  .fg-edge-label {
    font-size: 10px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    fill: var(--muted);
    font-weight: 600;
  }

  .fg-layers {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    gap: 1.45rem;
  }

  .fg-row {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 1.1rem;
  }

  .fg-node-card {
    flex: 1 1 200px;
    max-width: 340px;
  }

  .fg-node-sub {
    font-size: 0.73rem;
    color: var(--accent);
    margin-bottom: 0.25rem;
    font-weight: 500;
  }

  .ascii-inspector {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem;
    padding: 0.48rem 0.7rem;
    border-radius: 7px;
    border: 1px dashed var(--rule);
    background: var(--paper);
    font-size: 0.77rem;
    color: var(--ink);
  }

  .inspector-badge {
    font-size: 0.68rem;
    font-weight: 700;
    color: #fff;
    padding: 0.1rem 0.4rem;
    border-radius: 4px;
  }

  .inspector-detail {
    color: var(--muted);
    font-size: 0.73rem;
  }

  .ascii-3d-placeholder {
    padding: 2.2rem 1rem;
    text-align: center;
    font-size: 0.82rem;
    color: var(--muted);
    border: 1px dashed var(--rule);
    border-radius: 8px;
  }

  .ascii-3d-err {
    padding: 1rem;
    border-radius: 8px;
    border: 1px solid var(--danger);
    color: var(--danger);
    font-size: 0.82rem;
  }

  .ascii-dialog {
    border: 1px solid var(--rule);
    border-radius: 12px;
    background: var(--paper-card);
    color: var(--ink);
    padding: 0;
    width: min(94vw, 1080px);
    max-height: 90vh;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.35);
  }

  .ascii-dialog::backdrop {
    background: rgba(15, 20, 26, 0.64);
    backdrop-filter: blur(4px);
  }

  .ascii-dialog-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.8rem;
    padding: 0.75rem 1rem;
    border-bottom: 1px solid var(--rule);
    background: var(--paper-elevated);
  }

  .ascii-dialog-body {
    padding: 1rem;
    overflow: auto;
  }
</style>
