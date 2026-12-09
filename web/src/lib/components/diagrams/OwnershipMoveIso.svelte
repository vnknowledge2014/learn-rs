<script lang="ts">
  import { arrowHead, buildIsoBox, clipLabel } from '../../diagrams/iso';
  import type { RustLabState } from '../../rust/types';
  import { appStore } from '../../state/store.svelte';

  interface Props {
    labState: RustLabState;
    onRunCommand?: (cmd: string) => void;
  }

  let { labState, onRunCommand }: Props = $props();

  const CELL_W = 254;
  const CELL_H = 148;
  const GAP_X = 25;
  const GAP_Y = 18;
  const START_X = 24;
  const START_Y = 96;

  const ownerBlocks = $derived(
    labState.stackFrames.slice(-6).map((frame, idx) => {
      const col = idx % 3;
      const row = Math.floor(idx / 3);
      const cellX = START_X + col * (CELL_W + GAP_X);
      const cellY = START_Y + row * (CELL_H + GAP_Y);
      const heap = frame.heapId ? labState.heapBlocks.find((hb) => hb.id === frame.heapId) : null;
      const isFocal = !frame.moved && Boolean(frame.heapId) && !heap?.freed;
      const h = frame.moved ? 0.25 : isFocal ? 0.88 : 0.58;
      const box = buildIsoBox(0, 0, 0, 1.55, 1.25, h, cellX + 123, cellY + 42, 20, 10, 14);
      return { idx, frame, box, isFocal, heap, cellX, cellY, row, col };
    }),
  );

  // Detect active ownership transfer from a moved binding to its current active owner sharing heapId
  const moveTransfer = $derived.by(() => {
    for (const dst of ownerBlocks) {
      if (dst.frame.moved || !dst.frame.heapId) continue;
      const src = ownerBlocks.find(
        (b) => b.frame.moved && b.frame.heapId === dst.frame.heapId && b.idx !== dst.idx,
      );
      if (src) {
        return {
          src,
          dst,
          heapId: dst.frame.heapId,
          x1: src.cellX + CELL_W / 2,
          y1: src.cellY,
          x2: dst.cellX + CELL_W / 2,
          y2: dst.cellY,
        };
      }
    }
    return null;
  });

  const isError = $derived(Boolean(labState.lastErrorCode));
  const statusBadge = $derived(
    labState.lastErrorCode === 'E0382'
      ? 'error[E0382] MOVED!'
      : labState.lastErrorCode
        ? `error[${labState.lastErrorCode}]`
        : clipLabel(labState.lastAction.toUpperCase(), 22),
  );
</script>

<svg viewBox="0 0 860 480" class="iso-svg" role="img" aria-labelledby="own-iso-title own-iso-desc">
  <title id="own-iso-title">
    {appStore.locale === 'vi' ? 'Sơ đồ Quyền sở hữu, Move vs Copy & Drop' : 'Rust Ownership, Move Semantics & Drop'}
  </title>
  <desc id="own-iso-desc">
    {appStore.locale === 'vi'
      ? 'Mỗi vùng nhớ Heap chỉ có 1 chủ sở hữu tại một thời điểm; biến đã Move bị vô hiệu hóa để ngăn Double Free.'
      : 'Every Heap buffer has one legal owner; moved bindings invalidate immediately to prevent double-free.'}
  </desc>

  <!-- Header Banner -->
  <g transform="translate(24, 14)">
    <rect
      width="812"
      height="44"
      rx="9"
      fill="var(--paper-elevated)"
      stroke={isError ? 'var(--danger)' : 'var(--rule-strong)'}
      stroke-width="1.2"
    />
    <text x="18" y="27" class="svg-mono" font-size="12.5" fill="var(--ink)" font-weight="700">
      OWNERSHIP RULE: 1 Heap Buffer = 1 Active Owner
    </text>
    <rect
      x="586"
      y="8"
      width="212"
      height="28"
      rx="6"
      fill={isError ? 'var(--danger-tint)' : 'var(--accent-tint)'}
      stroke={isError ? 'var(--danger)' : 'var(--accent)'}
      stroke-width="1.1"
    />
    <text
      x="692"
      y="26"
      text-anchor="middle"
      class="svg-mono"
      font-size="11.5"
      font-weight="700"
      fill={isError ? 'var(--danger)' : 'var(--accent)'}
    >
      {statusBadge}
    </text>
  </g>

  <!-- Ownership Transfer Arc in Dedicated Corridor -->
  {#if moveTransfer}
    {@const sameTopRow = moveTransfer.src.row === 0 && moveTransfer.dst.row === 0}
    {@const laneY = sameTopRow ? 76 : 253}
    {@const midX = (moveTransfer.x1 + moveTransfer.x2) / 2}
    {@const startY = moveTransfer.src.row === 0 ? (sameTopRow ? moveTransfer.src.cellY : moveTransfer.src.cellY + CELL_H) : moveTransfer.src.cellY}
    {@const endY = moveTransfer.dst.row === 0 ? (sameTopRow ? moveTransfer.dst.cellY : moveTransfer.dst.cellY + CELL_H) : moveTransfer.dst.cellY}
    <path
      d={`M ${moveTransfer.x1} ${startY} L ${moveTransfer.x1} ${laneY} L ${moveTransfer.x2} ${laneY} L ${moveTransfer.x2} ${endY - (endY > laneY ? 4 : -4)}`}
      fill="none"
      stroke="var(--accent)"
      stroke-width="2.1"
      stroke-dasharray="5 3"
      stroke-linejoin="round"
    />
    <polygon
      points={arrowHead(moveTransfer.x2, endY, moveTransfer.x2, laneY, 7.5)}
      fill="var(--accent)"
    />
    <rect x={midX - 60} y={laneY - 9} width="120" height="18" rx="4" fill="var(--paper-card)" stroke="var(--accent)" stroke-width="1.1" />
    <text x={midX} y={laneY + 3.5} text-anchor="middle" class="svg-mono" font-size="10" font-weight="700" fill="var(--accent)">
      MOVE {moveTransfer.heapId}
    </text>
  {:else}
    <text x="430" y="80" text-anchor="middle" class="svg-mono" font-size="11" fill="var(--muted)">
      {appStore.locale === 'vi'
        ? 'Các biến Stack hiện tại (Tối đa 6 khung · Bấm vào thẻ để chạy `use <var>`)'
        : 'Active & Moved Stack Bindings (Up to 6 slots · Click any card to inspect with `use`)'}
    </text>
  {/if}

  <!-- 3x2 Non-Overlapping Pedestal Grid -->
  {#each ownerBlocks as { idx, frame, box, isFocal, heap, cellX, cellY } (`${idx}-${frame.name}`)}
    {@const isFreed = Boolean(heap?.freed)}
    {@const statusText = frame.moved ? 'MOVED' : isFreed ? 'FREED' : heap ? 'OWNER' : 'COPY'}
    {@const statusColor = frame.moved || isFreed ? 'var(--danger)' : isFocal ? 'var(--accent)' : 'var(--sage)'}
    {@const statusBg = frame.moved || isFreed ? 'var(--danger-tint)' : isFocal ? 'var(--accent-tint)' : 'var(--sage-tint)'}
    <g
      class="svg-clickable"
      role="button"
      tabindex="0"
      aria-label={`use ${frame.name}`}
      onclick={() => onRunCommand?.(`use ${frame.name}`)}
      onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.(`use ${frame.name}`)}
    >
      <!-- Pedestal Card -->
      <rect
        x={cellX}
        y={cellY}
        width={CELL_W}
        height={CELL_H}
        rx="11"
        fill="var(--paper-card)"
        stroke={frame.moved || isFreed ? 'var(--danger)' : isFocal ? 'var(--accent)' : 'var(--rule-strong)'}
        stroke-width={isFocal || frame.moved ? '1.6' : '1.2'}
        stroke-dasharray={frame.moved ? '5 4' : undefined}
      />

      <!-- Card Top Metadata -->
      <text x={cellX + 14} y={cellY + 24} class="svg-mono" font-size="10.5" font-weight="600" fill="var(--muted)">
        {heap ? heap.id : 'STACK'}
      </text>
      <rect x={cellX + 174} y={cellY + 10} width="68" height="20" rx="5" fill={statusBg} />
      <text
        x={cellX + 208}
        y={cellY + 24}
        text-anchor="middle"
        class="svg-mono"
        font-size="9.5"
        font-weight="700"
        fill={statusColor}
      >
        {statusText}
      </text>

      <!-- Isometric 3D Block -->
      <polygon
        points={box.left}
        fill={frame.moved ? 'var(--paper-elevated)' : isFocal ? 'var(--accent-blush)' : 'var(--cube-front)'}
        stroke={frame.moved ? 'var(--danger)' : 'var(--ink)'}
        stroke-width="1.3"
        opacity={frame.moved ? 0.5 : 1}
      />
      <polygon
        points={box.right}
        fill={frame.moved ? 'var(--paper-elevated)' : isFocal ? 'url(#rust-hatch-solid)' : 'var(--cube-side)'}
        stroke={frame.moved ? 'var(--danger)' : 'var(--ink)'}
        stroke-width="1.3"
        opacity={frame.moved ? 0.5 : 1}
      />
      <polygon
        points={box.top}
        fill={frame.moved ? 'var(--paper)' : isFocal ? 'var(--accent-fill)' : 'var(--cube-top)'}
        stroke={frame.moved ? 'var(--danger)' : 'var(--ink)'}
        stroke-width="1.3"
        stroke-dasharray={frame.moved ? '4 3' : undefined}
      />
      <text
        x={box.centerTop.x}
        y={box.centerTop.y + 4}
        text-anchor="middle"
        class="svg-mono"
        font-size="10"
        font-weight="700"
        fill={isFocal ? '#ffffff' : frame.moved ? 'var(--danger)' : 'var(--ink)'}
      >
        {clipLabel(frame.name, 6)}
      </text>

      <!-- Bottom Info Plate -->
      <rect
        x={cellX + 12}
        y={cellY + 84}
        width={CELL_W - 24}
        height="52"
        rx="7"
        fill="var(--paper-elevated)"
        stroke="var(--rule)"
      />
      <text
        x={cellX + 24}
        y={cellY + 104}
        class="svg-mono"
        font-size="12.5"
        font-weight="700"
        fill={frame.moved || isFreed ? 'var(--danger)' : 'var(--ink)'}
      >
        {clipLabel(`${frame.name}: ${frame.typeName}`, 22)}
      </text>
      <text
        x={cellX + 24}
        y={cellY + 124}
        class="svg-mono"
        font-size="10.5"
        fill={frame.moved || isFreed ? 'var(--danger)' : isFocal ? 'var(--accent)' : 'var(--muted)'}
      >
        {#if frame.moved}
          {appStore.locale === 'vi' ? 'Đã Move → dùng lại lỗi E0382' : 'Moved → use triggers E0382'}
        {:else if isFreed && heap}
          {`Dropped · ${heap.id} freed`}
        {:else if heap}
          {`${heap.id} · "${clipLabel(heap.label, 14)}"`}
        {:else}
          {`Copy val = ${clipLabel(frame.value, 14)}`}
        {/if}
      </text>
    </g>
  {/each}

  <!-- Footer Strip -->
  <g transform="translate(24, 426)">
    <rect width="812" height="38" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text x="406" y="23" text-anchor="middle" class="svg-sans" font-size="12" fill="var(--muted)">
      {appStore.locale === 'vi'
        ? 'Bấm thẻ bất kỳ để thử đọc (`use <var>`). Biến đã Move sẽ kích hoạt lỗi biên dịch E0382.'
        : 'Click any card to read (`use <var>`). Accessing a moved binding triggers compiler error E0382.'}
    </text>
  </g>
</svg>
