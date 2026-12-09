<script lang="ts">
  import { arrowHead, buildIsoBox, clipLabel } from '../../diagrams/iso';
  import type { RustLabState } from '../../rust/types';
  import { appStore } from '../../state/store.svelte';

  interface Props {
    labState: RustLabState;
    onRunCommand?: (cmd: string) => void;
  }

  let { labState, onRunCommand }: Props = $props();

  const activeStackCount = $derived(labState.stackFrames.filter((f) => !f.moved).length);
  const activeHeapCount = $derived(labState.heapBlocks.filter((b) => !b.freed).length);

  const stackItems = $derived(
    labState.stackFrames.slice(-4).map((frame, idx) => {
      const slotY = 110 + idx * 74;
      const midY = slotY + 27;
      const box = buildIsoBox(0, 0, 0, 1.8, 1.05, frame.moved ? 0.24 : 0.54, 310, slotY + 18, 22, 11, 15);
      return {
        idx,
        frame,
        slotY,
        midY,
        box,
        leftAnchorX: 286,
        rightAnchorX: 354,
      };
    }),
  );

  const heapItems = $derived(
    labState.heapBlocks.slice(-4).map((blk, idx) => {
      const slotY = 110 + idx * 74;
      const midY = slotY + 27;
      const box = buildIsoBox(0, 0, 0, 1.55, 1.15, blk.freed ? 0.24 : 0.72, 566, slotY + 17, 22, 11, 15);
      return {
        idx,
        blk,
        slotY,
        midY,
        box,
        leftAnchorX: 536,
        rightAnchorX: 602,
      };
    }),
  );

  const links = $derived.by(() => {
    const out: Array<{
      key: string;
      x1: number;
      y1: number;
      x2: number;
      y2: number;
      moved: boolean;
      heapId: string;
    }> = [];
    for (const sb of stackItems) {
      if (!sb.frame.heapId) continue;
      const hb = heapItems.find((h) => h.blk.id === sb.frame.heapId);
      if (!hb) continue;
      out.push({
        key: `${sb.idx}-${hb.blk.id}`,
        x1: sb.rightAnchorX,
        y1: sb.midY,
        x2: hb.leftAnchorX,
        y2: hb.midY,
        moved: sb.frame.moved || hb.blk.freed,
        heapId: hb.blk.id,
      });
    }
    return out;
  });

  const badgeText = $derived(
    labState.lastErrorCode
      ? `error[${labState.lastErrorCode}]`
      : clipLabel(labState.lastAction.toUpperCase(), 20),
  );
</script>

<svg viewBox="0 0 860 480" class="iso-svg" role="img" aria-labelledby="mem-iso-title mem-iso-desc">
  <title id="mem-iso-title">
    {appStore.locale === 'vi' ? 'Sơ đồ Stack (LIFO) và Heap trong Rust' : 'Rust Stack (LIFO) vs Heap Allocation Diagram'}
  </title>
  <desc id="mem-iso-desc">
    {appStore.locale === 'vi'
      ? 'Stack lưu khung cố định kích thước; Heap lưu vùng nhớ động nối qua con trỏ 24 byte.'
      : 'Stack stores fixed-size frames while Heap holds dynamic buffers pointed to from Stack descriptors.'}
  </desc>

  <!-- Top Header Banner -->
  <g transform="translate(24, 14)">
    <rect
      width="812"
      height="44"
      rx="9"
      fill="var(--paper-elevated)"
      stroke={labState.lastErrorCode ? 'var(--danger)' : 'var(--rule-strong)'}
      stroke-width="1.2"
    />
    <text x="18" y="27" class="svg-mono" font-size="12.5" fill="var(--ink)" font-weight="700">
      STACK (LIFO · {activeStackCount}/{labState.stackFrames.length} active)  ·  HEAP ({activeHeapCount} active)
    </text>
    <rect
      x="596"
      y="8"
      width="202"
      height="28"
      rx="6"
      fill={labState.lastErrorCode ? 'var(--danger-tint)' : 'var(--accent-tint)'}
      stroke={labState.lastErrorCode ? 'var(--danger)' : 'var(--accent)'}
      stroke-width="1.1"
    />
    <text
      x="697"
      y="26"
      text-anchor="middle"
      class="svg-mono"
      font-size="11.5"
      font-weight="700"
      fill={labState.lastErrorCode ? 'var(--danger)' : 'var(--accent)'}
    >
      {badgeText}
    </text>
  </g>

  <!-- Zone Containers (Stack Plinth, Pointer Corridor, Heap Plinth) -->
  <rect
    x="238"
    y="72"
    width="152"
    height="338"
    rx="12"
    fill="var(--paper-card)"
    fill-opacity="0.72"
    stroke="var(--rule-strong)"
    stroke-width="1.2"
  />
  <text x="314" y="94" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="var(--ink)">
    STACK (LIFO)
  </text>

  <rect
    x="405"
    y="80"
    width="84"
    height="20"
    rx="5"
    fill="var(--paper-elevated)"
    stroke="var(--rule)"
    stroke-width="1"
  />
  <text x="447" y="93.5" text-anchor="middle" class="svg-mono" font-size="9.5" font-weight="600" fill="var(--muted)">
    ptr · len
  </text>

  <rect
    x="504"
    y="72"
    width="138"
    height="338"
    rx="12"
    fill="var(--paper-card)"
    fill-opacity="0.72"
    stroke="var(--accent)"
    stroke-opacity="0.45"
    stroke-width="1.2"
  />
  <text x="573" y="94" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="var(--accent)">
    HEAP (DYNAMIC)
  </text>

  <!-- Pointer Arrows in Dedicated Center Corridor (x=354..536) -->
  {#each links as lnk (lnk.key)}
    {@const c1x = lnk.x1 + 64}
    {@const c2x = lnk.x2 - 64}
    <path
      d={`M ${lnk.x1} ${lnk.y1} C ${c1x} ${lnk.y1}, ${c2x} ${lnk.y2}, ${lnk.x2 - 5} ${lnk.y2}`}
      fill="none"
      stroke={lnk.moved ? 'var(--soft)' : 'var(--accent)'}
      stroke-width={lnk.moved ? '1.5' : '2.4'}
      stroke-dasharray={lnk.moved ? '5 4' : undefined}
      stroke-linecap="round"
    />
    <circle cx={lnk.x1} cy={lnk.y1} r="3.5" fill={lnk.moved ? 'var(--soft)' : 'var(--accent)'} />
    <polygon
      points={arrowHead(lnk.x2, lnk.y2, c2x, lnk.y2, 8)}
      fill={lnk.moved ? 'var(--soft)' : 'var(--accent)'}
    />
  {/each}

  <!-- Stack Frames: Isometric Slab + Non-Overlapping Left Callout Pill -->
  {#each stackItems as { idx, frame, slotY, midY, box, leftAnchorX } (`${idx}-${frame.name}`)}
    {@const isPtr = Boolean(frame.heapId) && !frame.moved}
    {@const tagLabel = frame.moved ? 'MOVED' : frame.heapId ? 'PTR' : 'COPY'}
    <g
      class="svg-clickable"
      role="button"
      tabindex="0"
      aria-label={`use ${frame.name}`}
      onclick={() => onRunCommand?.(`use ${frame.name}`)}
      onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.(`use ${frame.name}`)}
    >
      <!-- Leader line -->
      <line
        x1="216"
        y1={midY}
        x2={leftAnchorX}
        y2={midY}
        stroke={frame.moved ? 'var(--danger)' : isPtr ? 'var(--accent)' : 'var(--rule-strong)'}
        stroke-width="1.3"
        stroke-dasharray={frame.moved ? '4 3' : undefined}
      />
      <circle cx="216" cy={midY} r="3" fill={frame.moved ? 'var(--danger)' : isPtr ? 'var(--accent)' : 'var(--muted)'} />

      <!-- Isometric 3D Stack Slab -->
      <polygon
        points={box.left}
        fill={frame.moved ? 'var(--paper-elevated)' : 'var(--cube-front)'}
        stroke={frame.moved ? 'var(--danger)' : 'var(--ink)'}
        stroke-width="1.3"
        opacity={frame.moved ? 0.55 : 1}
      />
      <polygon
        points={box.right}
        fill={isPtr ? 'var(--accent-blush)' : 'var(--cube-side)'}
        stroke={frame.moved ? 'var(--danger)' : 'var(--ink)'}
        stroke-width="1.3"
        opacity={frame.moved ? 0.55 : 1}
      />
      <polygon
        points={box.top}
        fill={frame.moved ? 'var(--paper)' : isPtr ? 'var(--accent-fill)' : 'var(--cube-top)'}
        stroke={frame.moved ? 'var(--danger)' : 'var(--ink)'}
        stroke-width="1.3"
        stroke-dasharray={frame.moved ? '4 3' : undefined}
      />
      <text
        x={box.centerTop.x}
        y={box.centerTop.y + 4}
        text-anchor="middle"
        class="svg-mono"
        font-size="10.5"
        font-weight="700"
        fill={isPtr ? '#ffffff' : frame.moved ? 'var(--danger)' : 'var(--ink)'}
      >
        S{idx}
      </text>

      <!-- Left Callout Card -->
      <rect
        x="24"
        y={slotY}
        width="192"
        height="54"
        rx="8"
        fill="var(--paper-card)"
        stroke={frame.moved ? 'var(--danger)' : isPtr ? 'var(--accent)' : 'var(--rule-strong)'}
        stroke-width={isPtr || frame.moved ? '1.5' : '1.2'}
        stroke-dasharray={frame.moved ? '4 3' : undefined}
      />
      <text
        x="36"
        y={slotY + 22}
        class="svg-mono"
        font-size="12"
        font-weight="700"
        fill={frame.moved ? 'var(--danger)' : 'var(--ink)'}
      >
        {clipLabel(`${frame.name}: ${frame.typeName}`, 16)}
      </text>
      <rect
        x="162"
        y={slotY + 9}
        width="44"
        height="17"
        rx="4"
        fill={frame.moved ? 'var(--danger-tint)' : isPtr ? 'var(--accent-tint)' : 'var(--sage-tint)'}
      />
      <text
        x="184"
        y={slotY + 21}
        text-anchor="middle"
        class="svg-mono"
        font-size="9"
        font-weight="700"
        fill={frame.moved ? 'var(--danger)' : isPtr ? 'var(--accent)' : 'var(--sage)'}
      >
        {tagLabel}
      </text>
      <text x="36" y={slotY + 42} class="svg-mono" font-size="10.5" fill="var(--muted)">
        {frame.moved
          ? 'invalidated (moved)'
          : frame.heapId
            ? `ptr -> ${frame.heapId}`
            : `val = ${clipLabel(frame.value, 14)}`}
      </text>
    </g>
  {/each}

  <!-- Heap Blocks: Isometric Cube + Non-Overlapping Right Callout Pill -->
  {#each heapItems as { idx, blk, slotY, midY, box, rightAnchorX } (`${idx}-${blk.id}`)}
    <g
      class="svg-clickable"
      role="button"
      tabindex="0"
      aria-label={`drop ${blk.owner}`}
      onclick={() => !blk.freed && onRunCommand?.(`drop ${blk.owner}`)}
      onkeydown={(e) => !blk.freed && (e.key === 'Enter' || e.key === ' ') && onRunCommand?.(`drop ${blk.owner}`)}
    >
      <!-- Leader line -->
      <line
        x1={rightAnchorX}
        y1={midY}
        x2="656"
        y2={midY}
        stroke={blk.freed ? 'var(--rule-strong)' : 'var(--accent)'}
        stroke-width="1.3"
        stroke-dasharray={blk.freed ? '4 3' : undefined}
      />
      <circle cx="656" cy={midY} r="3" fill={blk.freed ? 'var(--muted)' : 'var(--accent)'} />

      <!-- Isometric 3D Heap Cube -->
      <polygon
        points={box.left}
        fill={blk.freed ? 'var(--paper)' : 'var(--accent-blush)'}
        stroke={blk.freed ? 'var(--rule-strong)' : 'var(--ink)'}
        stroke-width="1.3"
        opacity={blk.freed ? 0.5 : 1}
      />
      <polygon
        points={box.right}
        fill={blk.freed ? 'var(--paper-elevated)' : 'url(#rust-hatch-solid)'}
        stroke={blk.freed ? 'var(--rule-strong)' : 'var(--ink)'}
        stroke-width="1.3"
        opacity={blk.freed ? 0.5 : 1}
      />
      <polygon
        points={box.top}
        fill={blk.freed ? 'var(--paper-elevated)' : 'var(--accent-fill)'}
        stroke={blk.freed ? 'var(--danger)' : 'var(--ink)'}
        stroke-width="1.3"
        stroke-dasharray={blk.freed ? '4 3' : undefined}
      />
      <text
        x={box.centerTop.x}
        y={box.centerTop.y + 4}
        text-anchor="middle"
        class="svg-mono"
        font-size="10.5"
        font-weight="700"
        fill={blk.freed ? 'var(--danger)' : '#ffffff'}
      >
        {blk.id}
      </text>

      <!-- Right Callout Card -->
      <rect
        x="656"
        y={slotY}
        width="180"
        height="54"
        rx="8"
        fill="var(--paper-card)"
        stroke={blk.freed ? 'var(--danger)' : 'var(--accent)'}
        stroke-width="1.4"
        stroke-dasharray={blk.freed ? '4 3' : undefined}
      />
      <text
        x="668"
        y={slotY + 22}
        class="svg-mono"
        font-size="12"
        font-weight="700"
        fill={blk.freed ? 'var(--danger)' : 'var(--ink)'}
      >
        {blk.id}
      </text>
      <rect
        x="756"
        y={slotY + 9}
        width="70"
        height="17"
        rx="4"
        fill={blk.freed ? 'var(--danger-tint)' : 'var(--accent-tint)'}
      />
      <text
        x="791"
        y={slotY + 21}
        text-anchor="middle"
        class="svg-mono"
        font-size="9"
        font-weight="700"
        fill={blk.freed ? 'var(--danger)' : 'var(--accent)'}
      >
        {blk.freed ? 'FREED' : clipLabel(`@${blk.owner}`, 9)}
      </text>
      <text x="668" y={slotY + 42} class="svg-mono" font-size="10.5" fill="var(--muted)">
        {blk.freed ? 'deallocated by Drop' : `"${clipLabel(blk.label, 11)}" · ${blk.bytes}B`}
      </text>
    </g>
  {/each}

  <!-- Footer Strip -->
  <g transform="translate(24, 426)">
    <rect width="812" height="38" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text x="406" y="23" text-anchor="middle" class="svg-sans" font-size="12" fill="var(--muted)">
      {appStore.locale === 'vi'
        ? 'Bấm khung Stack để đọc (`use`) · Bấm khối Heap để giải phóng (`drop`).'
        : 'Click any Stack frame to read (`use`) · Click any Heap block to free (`drop`).'}
    </text>
  </g>
</svg>
