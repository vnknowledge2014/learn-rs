<script lang="ts">
  import { arrowHead, buildIsoBox, clipLabel } from '../../diagrams/iso';
  import type { RustLabState } from '../../rust/types';
  import { appStore } from '../../state/store.svelte';

  interface Props {
    labState: RustLabState;
    onRunCommand?: (cmd: string) => void;
  }

  let { labState, onRunCommand }: Props = $props();

  const p = $derived(labState.pipeline);
  const errIdx = $derived(p.items.findIndex((i) => !i.ok));
  const hasErr = $derived(errIdx !== -1);
  const errItem = $derived(hasErr ? p.items[errIdx] : null);

  const STAGE_CENTERS = [114, 324, 534, 744];

  const stages = $derived([
    {
      step: '01',
      label: 'iter()',
      emblem: `${p.items.length} in`,
      sub: `${p.items.length} items`,
      active: true,
      err: false,
      cmd: 'pipe run',
    },
    {
      step: '02',
      label: 'filter()',
      emblem: p.filterEven ? '%2' : 'all',
      sub: p.filterEven ? 'even only' : 'all pass',
      active: p.filterEven,
      err: false,
      cmd: 'pipe filter',
    },
    {
      step: '03',
      label: 'map()',
      emblem: hasErr ? 'ERR' : `×${p.multiplyBy}`,
      sub: hasErr ? 'Err injected!' : `× ${p.multiplyBy}`,
      active: true,
      err: hasErr,
      cmd: 'pipe toggle-err',
    },
    {
      step: '04',
      label: 'collect()',
      emblem: hasErr ? 'HALT' : 'Vec',
      sub: hasErr ? 'Short-circuit Err' : `${p.lastResults.length} Ok`,
      active: !hasErr,
      err: hasErr,
      cmd: 'pipe run',
    },
  ]);

  const stageBoxes = $derived(
    stages.map((st, idx) => {
      const cx = STAGE_CENTERS[idx];
      const box = buildIsoBox(0, 0, 0, 1.7, 1.4, st.active ? 0.86 : 0.48, cx - 3, 200, 21, 10.5, 14);
      return { idx, cx, st, box };
    }),
  );

  const outputLine = $derived(clipLabel(`[${p.lastResults.join(', ')}]`, 48));
</script>

<svg viewBox="0 0 860 480" class="iso-svg" role="img" aria-labelledby="fp-iso-title fp-iso-desc">
  <title id="fp-iso-title">
    {appStore.locale === 'vi' ? 'Đường ống Iterator Lười biếng & Lập trình Hai đường ray' : 'Lazy Iterator & Two-Track Result Pipeline'}
  </title>
  <desc id="fp-iso-desc">
    {appStore.locale === 'vi'
      ? 'Các giá trị đi qua iter, filter, map và collect; gặp Err sẽ ngắt mạch ngay lập tức.'
      : 'Lazy adapters transform items until collect(); any Err short-circuits immediately.'}
  </desc>

  <!-- Header Banner -->
  <g transform="translate(24, 14)">
    <rect
      width="812"
      height="44"
      rx="9"
      fill="var(--paper-elevated)"
      stroke={hasErr ? 'var(--danger)' : 'var(--rule-strong)'}
      stroke-width="1.2"
    />
    <text x="18" y="27" class="svg-mono" font-size="12" font-weight="700" fill={hasErr ? 'var(--danger)' : 'var(--ink)'}>
      OUTPUT: {outputLine}
    </text>
    <rect
      x="604"
      y="8"
      width="194"
      height="28"
      rx="6"
      fill={hasErr ? 'var(--danger-tint)' : 'var(--sage-tint)'}
      stroke={hasErr ? 'var(--danger)' : 'var(--sage)'}
      stroke-width="1.1"
    />
    <text
      x="701"
      y="26"
      text-anchor="middle"
      class="svg-mono"
      font-size="11"
      font-weight="700"
      fill={hasErr ? 'var(--danger)' : 'var(--sage)'}
    >
      {hasErr ? 'ERR SHORT-CIRCUIT' : 'RAILWAY: OK TRACK'}
    </text>
  </g>

  <!-- Inter-Stage Arrows (wide corridors between cubes at y=214) -->
  {#each [0, 1, 2] as edgeIdx (edgeIdx)}
    {@const x1 = STAGE_CENTERS[edgeIdx] + 44}
    {@const x2 = STAGE_CENTERS[edgeIdx + 1] - 44}
    {@const isErrEdge = hasErr && edgeIdx === 2}
    <line
      x1={x1}
      y1="214"
      x2={x2 - 5}
      y2="214"
      stroke={isErrEdge ? 'var(--danger)' : 'var(--accent)'}
      stroke-width="2.2"
      stroke-dasharray={isErrEdge ? '5 4' : undefined}
    />
    <polygon
      points={arrowHead(x2, 214, x1, 214, 8)}
      fill={isErrEdge ? 'var(--danger)' : 'var(--accent)'}
    />
  {/each}

  <!-- 4 Non-Overlapping Pipeline Stages -->
  {#each stageBoxes as { idx, cx, st, box } (st.label)}
    {@const isFocal = idx === 2 && !st.err}
    <g
      class="svg-clickable"
      role="button"
      tabindex="0"
      aria-label={st.cmd}
      onclick={() => onRunCommand?.(st.cmd)}
      onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.(st.cmd)}
    >
      <!-- Top Callout Card (168px wide inside 210px pitch -> 42px clear gap!) -->
      <rect
        x={cx - 84}
        y="78"
        width="168"
        height="64"
        rx="9"
        fill="var(--paper-card)"
        stroke={st.err ? 'var(--danger)' : isFocal ? 'var(--accent)' : 'var(--rule-strong)'}
        stroke-width={st.err || isFocal ? '1.6' : '1.2'}
      />
      <text x={cx + 72} y="97" text-anchor="end" class="svg-mono" font-size="10" font-weight="700" fill="var(--soft)">
        {st.step}
      </text>
      <text
        x={cx - 70}
        y="103"
        class="svg-mono"
        font-size="13"
        font-weight="700"
        fill={st.err ? 'var(--danger)' : 'var(--ink)'}
      >
        {st.label}
      </text>
      <text
        x={cx - 70}
        y="126"
        class="svg-mono"
        font-size="11"
        fill={st.err ? 'var(--danger)' : 'var(--muted)'}
      >
        {st.sub}
      </text>

      <!-- Vertical Leader Line from Card to Cube -->
      <line
        x1={cx}
        y1="142"
        x2={cx}
        y2="180"
        stroke={st.err ? 'var(--danger)' : isFocal ? 'var(--accent)' : 'var(--rule-strong)'}
        stroke-width="1.3"
      />
      <circle cx={cx} cy="142" r="2.8" fill={st.err ? 'var(--danger)' : isFocal ? 'var(--accent)' : 'var(--muted)'} />

      <!-- Isometric 3D Stage Cube -->
      <polygon
        points={box.left}
        fill={st.err ? 'var(--danger-tint)' : isFocal ? 'var(--accent-blush)' : 'var(--cube-front)'}
        stroke={st.err ? 'var(--danger)' : 'var(--ink)'}
        stroke-width="1.35"
      />
      <polygon
        points={box.right}
        fill={st.err ? 'var(--danger-tint)' : isFocal ? 'url(#rust-hatch-solid)' : 'var(--cube-side)'}
        stroke={st.err ? 'var(--danger)' : 'var(--ink)'}
        stroke-width="1.35"
      />
      <polygon
        points={box.top}
        fill={st.err ? 'var(--danger-tint)' : isFocal ? 'var(--accent-fill)' : 'var(--cube-top)'}
        stroke={st.err ? 'var(--danger)' : 'var(--ink)'}
        stroke-width="1.35"
      />
      <text
        x={box.centerTop.x}
        y={box.centerTop.y + 4}
        text-anchor="middle"
        class="svg-mono"
        font-size="10.5"
        font-weight="700"
        fill={st.err ? 'var(--danger)' : isFocal ? '#ffffff' : 'var(--ink)'}
      >
        {st.emblem}
      </text>
    </g>
  {/each}

  <!-- Bottom Two-Track Railway Strip (Ok Track + Err Short-Circuit Track) -->
  <rect x="24" y="274" width="812" height="136" rx="11" fill="var(--paper-card)" stroke="var(--rule-strong)" stroke-width="1.2" />
  <text x="40" y="295" class="svg-mono" font-size="10.5" font-weight="700" fill="var(--muted)">
    TWO-TRACK RAILWAY (Result&lt;T, E&gt;)
  </text>

  <!-- Track 1: Ok(T) Rail -->
  <line x1="120" y1="325" x2="820" y2="325" stroke="var(--sage)" stroke-width="1.8" stroke-opacity="0.55" />
  <rect x="40" y="310" width="80" height="30" rx="6" fill="var(--paper-card)" />
  <rect x="40" y="310" width="80" height="30" rx="6" fill="var(--sage-tint)" stroke="var(--sage)" />
  <text x="80" y="329" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="var(--sage)">
    Ok(T)
  </text>

  {#each p.items.slice(0, 4) as item, i (i)}
    {@const ix = 140 + i * 168}
    {@const skippedAfterErr = hasErr && i > errIdx}
    {@const filteredOut = item.ok && !skippedAfterErr && p.filterEven && item.val % 2 !== 0}
    <!-- Opaque mask behind pill so rail line never cuts through translucent tint -->
    <rect x={ix} y="310" width="150" height="30" rx="6" fill="var(--paper-card)" />
    <rect
      x={ix}
      y="310"
      width="150"
      height="30"
      rx="6"
      fill={!item.ok
        ? 'var(--danger-tint)'
        : skippedAfterErr || filteredOut
          ? 'var(--paper-elevated)'
          : 'var(--paper-card)'}
      stroke={!item.ok
        ? 'var(--danger)'
        : skippedAfterErr || filteredOut
          ? 'var(--rule-strong)'
          : 'var(--sage)'}
      stroke-width="1.3"
      stroke-dasharray={!item.ok || skippedAfterErr || filteredOut ? '4 3' : undefined}
    />
    <text
      x={ix + 75}
      y="329"
      text-anchor="middle"
      class="svg-mono"
      font-size="11"
      font-weight="700"
      fill={!item.ok ? 'var(--danger)' : skippedAfterErr || filteredOut ? 'var(--muted)' : 'var(--ink)'}
    >
      {#if !item.ok}
        Err ↓ diverted
      {:else if skippedAfterErr}
        halted ({item.val})
      {:else if filteredOut}
        skip odd ({item.val})
      {:else}
        {item.val} → Ok({item.val * p.multiplyBy})
      {/if}
    </text>
  {/each}

  <!-- Track 2: Err(E) Rail -->
  <line
    x1="120"
    y1="377"
    x2="820"
    y2="377"
    stroke={hasErr ? 'var(--danger)' : 'var(--rule-strong)'}
    stroke-width="1.8"
    stroke-dasharray="5 4"
  />
  <rect x="40" y="362" width="80" height="30" rx="6" fill="var(--paper-card)" />
  <rect
    x="40"
    y="362"
    width="80"
    height="30"
    rx="6"
    fill={hasErr ? 'var(--danger-tint)' : 'var(--paper-elevated)'}
    stroke={hasErr ? 'var(--danger)' : 'var(--rule-strong)'}
  />
  <text
    x="80"
    y="381"
    text-anchor="middle"
    class="svg-mono"
    font-size="11"
    font-weight="700"
    fill={hasErr ? 'var(--danger)' : 'var(--muted)'}
  >
    Err(E)
  </text>

  {#if hasErr && errItem}
    {@const switchX = 140 + errIdx * 168 + 75}
    {@const pillX = Math.min(316, 140 + errIdx * 168)}
    <line x1={switchX} y1="340" x2={switchX} y2="358" stroke="var(--danger)" stroke-width="2" />
    <polygon points={arrowHead(switchX, 362, switchX, 340, 7)} fill="var(--danger)" />
    <!-- Opaque mask behind translucent danger pill -->
    <rect x={pillX} y="362" width="496" height="30" rx="6" fill="var(--paper-card)" />
    <rect x={pillX} y="362" width="496" height="30" rx="6" fill="var(--danger-tint)" stroke="var(--danger)" stroke-width="1.3" />
    <text x={pillX + 248} y="381" text-anchor="middle" class="svg-mono" font-size="11.5" font-weight="700" fill="var(--danger)">
      ⚡ Short-circuit: Err("{errItem.err ?? 'Fail'}") — stops downstream collect()
    </text>
  {:else}
    <rect x="220" y="364" width="520" height="26" rx="5" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text x="480" y="381" text-anchor="middle" class="svg-sans" font-size="11.5" fill="var(--muted)">
      {appStore.locale === 'vi'
        ? 'Không có lỗi — mọi phần tử hợp lệ đi trọn đường ray Ok(T).'
        : 'No errors — all matching values stay cleanly on the Ok(T) rail.'}
    </text>
  {/if}

  <!-- Footer Strip -->
  <g transform="translate(24, 426)">
    <rect width="812" height="38" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text x="406" y="23" text-anchor="middle" class="svg-sans" font-size="12" fill="var(--muted)">
      {appStore.locale === 'vi'
        ? 'Bấm `filter()` để bật/tắt lọc chẵn · Bấm `map()` để tiêm/xóa lỗi Err hai đường ray.'
        : 'Click `filter()` to toggle even filter · Click `map()` to inject/clear an Err short-circuit.'}
    </text>
  </g>
</svg>
