<script lang="ts">
  import { arrowHead, buildIsoBox, clipLabel } from '../../diagrams/iso';
  import type { RustLabState } from '../../rust/types';
  import { appStore } from '../../state/store.svelte';

  interface Props {
    labState: RustLabState;
    onRunCommand?: (cmd: string) => void;
  }

  let { labState, onRunCommand }: Props = $props();

  const targetHeap = $derived(labState.heapBlocks.find((h) => !h.freed) ?? labState.heapBlocks[0]);
  const targetOwner = $derived(targetHeap?.owner ?? 's1');
  const readers = $derived(targetHeap?.immutableBorrows ?? []);
  const writer = $derived(targetHeap?.mutableBorrow ?? null);
  const conflict = $derived(labState.lastErrorCode === 'E0502' || labState.lastErrorCode === 'E0499');

  const centerBox = $derived(
    buildIsoBox(0, 0, 0, 2.0, 1.65, writer ? 1.15 : 0.98, 426, 186, 22, 11, 15),
  );
  const readerCards = $derived(
    [0, 1].map((idx) => {
      const cardY = 110 + idx * 152;
      const active = idx < readers.length;
      const box = buildIsoBox(0, 0, 0, 1.35, 1.1, active ? 0.74 : 0.36, 202, cardY + 56, 19, 9.5, 14);
      return { idx, cardY, active, box, refName: readers[idx] ?? `r${idx + 1}` };
    }),
  );
  const writerBox = $derived(
    buildIsoBox(0, 0, 0, 1.65, 1.35, writer ? 0.96 : 0.48, 715, 210, 21, 10.5, 15),
  );

  const headerBadge = $derived.by(() => {
    if (conflict) return { text: `error[${labState.lastErrorCode}] CONFLICT!`, tone: 'danger' as const };
    if (writer) return { text: 'EXCLUSIVE &mut T', tone: 'accent' as const };
    if (readers.length > 0) return { text: `SHARED &T (${readers.length})`, tone: 'sage' as const };
    return { text: 'UNLOCKED (NLL)', tone: 'neutral' as const };
  });

  const lockLabel = $derived(
    writer
      ? 'WRITE-LOCKED (&mut)'
      : readers.length > 0
        ? `READ-SHARED (${readers.length} × &T)`
        : 'UNLOCKED / FREE',
  );
</script>

<svg viewBox="0 0 860 480" class="iso-svg" role="img" aria-labelledby="bc-iso-title bc-iso-desc">
  <title id="bc-iso-title">
    {appStore.locale === 'vi' ? 'Sơ đồ Borrow Checker: Nhiều &T HOẶC Một &mut T' : 'Borrow Checker: Shared &T XOR Exclusive &mut T'}
  </title>
  <desc id="bc-iso-desc">
    {appStore.locale === 'vi'
      ? 'Cho phép nhiều người đọc &T cùng lúc hoặc duy nhất 1 người ghi &mut T; xung đột tạo lỗi E0502.'
      : 'Allows multiple shared readers (&T) or one exclusive mutable writer (&mut T); conflicts raise E0502.'}
  </desc>

  <!-- Header Banner -->
  <g transform="translate(24, 14)">
    <rect
      width="812"
      height="44"
      rx="9"
      fill="var(--paper-elevated)"
      stroke={conflict ? 'var(--danger)' : 'var(--rule-strong)'}
      stroke-width="1.2"
    />
    <text x="18" y="27" class="svg-mono" font-size="12.5" font-weight="700" fill="var(--ink)">
      ALIASING XOR MUTABILITY  ·  {readers.length} × &amp;T  |  {writer ? '1 × &mut T' : '0 × &mut T'}
    </text>
    <rect
      x="592"
      y="8"
      width="206"
      height="28"
      rx="6"
      fill={headerBadge.tone === 'danger'
        ? 'var(--danger-tint)'
        : headerBadge.tone === 'accent'
          ? 'var(--accent-tint)'
          : headerBadge.tone === 'sage'
            ? 'var(--sage-tint)'
            : 'var(--paper-card)'}
      stroke={headerBadge.tone === 'danger'
        ? 'var(--danger)'
        : headerBadge.tone === 'accent'
          ? 'var(--accent)'
          : headerBadge.tone === 'sage'
            ? 'var(--sage)'
            : 'var(--rule-strong)'}
      stroke-width="1.1"
    />
    <text
      x="695"
      y="26"
      text-anchor="middle"
      class="svg-mono"
      font-size="11.5"
      font-weight="700"
      fill={headerBadge.tone === 'danger'
        ? 'var(--danger)'
        : headerBadge.tone === 'accent'
          ? 'var(--accent)'
          : headerBadge.tone === 'sage'
            ? 'var(--sage)'
            : 'var(--muted)'}
    >
      {headerBadge.text}
    </text>
  </g>

  <!-- Column Headers -->
  <text x="141" y="92" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="var(--sage)">
    SHARED READERS (&amp;T)
  </text>
  <text x="430" y="92" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="var(--accent)">
    OWNED TARGET (HEAP)
  </text>
  <text x="719" y="92" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill={conflict ? 'var(--danger)' : 'var(--accent)'}>
    EXCLUSIVE WRITER (&amp;mut T)
  </text>

  <!-- Left Arrow Corridor: Shared Readers -> Center Owner (x=258..328) -->
  {#each readerCards as rc (rc.idx)}
    {#if rc.active}
      {@const sy = rc.cardY + 66}
      {@const ey = rc.idx === 0 ? 210 : 292}
      <path
        d={`M 258 ${sy} C 288 ${sy}, 296 ${ey}, 322 ${ey}`}
        fill="none"
        stroke="var(--sage)"
        stroke-width="2.2"
        stroke-dasharray="5 3"
      />
      <polygon points={arrowHead(327, ey, 305, ey, 8)} fill="var(--sage)" />
      <rect x="271" y={(sy + ey) / 2 - 10} width="40" height="20" rx="4" fill="var(--paper-card)" stroke="var(--sage)" />
      <text x="291" y={(sy + ey) / 2 + 4} text-anchor="middle" class="svg-mono" font-size="10" font-weight="700" fill="var(--sage)">
        &amp;T
      </text>
    {/if}
  {/each}

  <!-- Right Arrow Corridor: Exclusive Writer -> Center Owner (x=532..602) -->
  {#if writer || conflict}
    <line
      x1="602"
      y1="252"
      x2="538"
      y2="252"
      stroke={conflict ? 'var(--danger)' : 'var(--accent)'}
      stroke-width="2.5"
      stroke-dasharray={conflict ? '5 4' : undefined}
    />
    <polygon
      points={arrowHead(533, 252, 560, 252, 8.5)}
      fill={conflict ? 'var(--danger)' : 'var(--accent)'}
    />
    <rect
      x="538"
      y="218"
      width="58"
      height="22"
      rx="5"
      fill={conflict ? 'var(--danger-tint)' : 'var(--accent-tint)'}
      stroke={conflict ? 'var(--danger)' : 'var(--accent)'}
    />
    <text
      x="567"
      y="233"
      text-anchor="middle"
      class="svg-mono"
      font-size="10"
      font-weight="700"
      fill={conflict ? 'var(--danger)' : 'var(--accent)'}
    >
      {conflict ? `✕ ${labState.lastErrorCode}` : '&mut'}
    </text>
  {/if}

  <!-- Left Column: Shared Readers (&T) -->
  {#each readerCards as { idx, cardY, active, box, refName } (idx)}
    <g
      class="svg-clickable"
      role="button"
      tabindex="0"
      aria-label={`borrow &${targetOwner}`}
      onclick={() => onRunCommand?.(`borrow &${targetOwner}`)}
      onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.(`borrow &${targetOwner}`)}
    >
      <rect
        x="24"
        y={cardY}
        width="234"
        height="132"
        rx="11"
        fill="var(--paper-card)"
        stroke={active ? 'var(--sage)' : 'var(--rule-strong)'}
        stroke-width={active ? '1.6' : '1.2'}
      />

      <!-- Left text block -->
      <rect
        x="38"
        y={cardY + 18}
        width="108"
        height="26"
        rx="6"
        fill={active ? 'var(--sage-tint)' : 'var(--paper-elevated)'}
        stroke={active ? 'var(--sage)' : 'var(--rule-strong)'}
      />
      <text
        x="92"
        y={cardY + 35}
        text-anchor="middle"
        class="svg-mono"
        font-size="11.5"
        font-weight="700"
        fill={active ? 'var(--sage)' : 'var(--ink)'}
      >
        {active ? `${refName}: &T` : '+ Borrow &T'}
      </text>

      <text x="38" y={cardY + 68} class="svg-mono" font-size="11" font-weight="700" fill={active ? 'var(--sage)' : 'var(--muted)'}>
        {active ? 'ACTIVE READ' : 'IDLE SLOT'}
      </text>
      <text x="38" y={cardY + 88} class="svg-sans" font-size="11" fill="var(--muted)">
        {active
          ? appStore.locale === 'vi' ? 'Đọc đồng thời hợp lệ' : 'Concurrent read OK'
          : appStore.locale === 'vi' ? 'Bấm để mượn &T' : 'Click to borrow &T'}
      </text>
      {#if idx === 1 && readers.length > 2}
        <text x="38" y={cardY + 112} class="svg-mono" font-size="10.5" font-weight="700" fill="var(--sage)">
          +{readers.length - 2} more &amp;T active
        </text>
      {/if}

      <!-- Right isometric cube inside card -->
      <polygon points={box.left} fill="var(--cube-front)" stroke={active ? 'var(--sage)' : 'var(--rule-strong)'} stroke-width="1.3" opacity={active ? 1 : 0.6} />
      <polygon points={box.right} fill="var(--cube-side)" stroke={active ? 'var(--sage)' : 'var(--rule-strong)'} stroke-width="1.3" opacity={active ? 1 : 0.6} />
      <polygon points={box.top} fill={active ? 'var(--sage-tint)' : 'var(--cube-top)'} stroke={active ? 'var(--sage)' : 'var(--rule-strong)'} stroke-width="1.3" />
      <text x={box.centerTop.x} y={box.centerTop.y + 4} text-anchor="middle" class="svg-mono" font-size="10" font-weight="700" fill={active ? 'var(--sage)' : 'var(--muted)'}>
        &amp;T
      </text>
    </g>
  {/each}

  <!-- Center Column: Owned Target (Click -> release NLL) -->
  <g
    class="svg-clickable"
    role="button"
    tabindex="0"
    aria-label="release"
    onclick={() => onRunCommand?.('release')}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.('release')}
  >
    <rect
      x="328"
      y="110"
      width="204"
      height="284"
      rx="12"
      fill="var(--paper-card)"
      stroke={conflict ? 'var(--danger)' : 'var(--accent)'}
      stroke-width="1.6"
    />

    <!-- Central Focal Cube -->
    <polygon points={centerBox.left} fill="var(--accent-blush)" stroke="var(--ink)" stroke-width="1.4" />
    <polygon points={centerBox.right} fill="url(#rust-hatch-solid)" stroke="var(--ink)" stroke-width="1.4" />
    <polygon points={centerBox.top} fill="var(--accent-fill)" stroke="var(--ink)" stroke-width="1.4" />
    <text x={centerBox.centerTop.x} y={centerBox.centerTop.y + 4} text-anchor="middle" class="svg-mono" font-size="11.5" font-weight="700" fill="#ffffff">
      {targetHeap?.id ?? '0xA1'}
    </text>

    <!-- Bottom Info Plate -->
    <rect x="342" y="250" width="176" height="130" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text x="430" y="274" text-anchor="middle" class="svg-mono" font-size="13" font-weight="700" fill="var(--ink)">
      Owner: {clipLabel(targetOwner, 10)}
    </text>
    <text x="430" y="295" text-anchor="middle" class="svg-mono" font-size="11" fill="var(--muted)">
      "{clipLabel(targetHeap?.label ?? 'String', 14)}"
    </text>
    <rect
      x="354"
      y="309"
      width="152"
      height="25"
      rx="5"
      fill={writer ? 'var(--accent-tint)' : readers.length > 0 ? 'var(--sage-tint)' : 'var(--paper-card)'}
      stroke={writer ? 'var(--accent)' : readers.length > 0 ? 'var(--sage)' : 'var(--rule-strong)'}
    />
    <text
      x="430"
      y="325"
      text-anchor="middle"
      class="svg-mono"
      font-size="10"
      font-weight="700"
      fill={writer ? 'var(--accent)' : readers.length > 0 ? 'var(--sage)' : 'var(--muted)'}
    >
      {lockLabel}
    </text>
    <text x="430" y="362" text-anchor="middle" class="svg-sans" font-size="10.5" fill="var(--muted)">
      {appStore.locale === 'vi' ? 'Bấm để giải phóng (release)' : 'Click to release (NLL)'}
    </text>
  </g>

  <!-- Right Column: Exclusive Writer (&mut T) -->
  <g
    class="svg-clickable"
    role="button"
    tabindex="0"
    aria-label={`borrow &mut ${targetOwner}`}
    onclick={() => onRunCommand?.(`borrow &mut ${targetOwner}`)}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.(`borrow &mut ${targetOwner}`)}
  >
    <rect
      x="602"
      y="146"
      width="234"
      height="212"
      rx="12"
      fill="var(--paper-card)"
      stroke={conflict ? 'var(--danger)' : writer ? 'var(--accent)' : 'var(--rule-strong)'}
      stroke-width={conflict || writer ? '1.7' : '1.2'}
    />

    <!-- Writer Isometric Cube -->
    <polygon points={writerBox.left} fill={writer ? 'var(--accent-blush)' : 'var(--cube-front)'} stroke={conflict ? 'var(--danger)' : writer ? 'var(--accent)' : 'var(--ink)'} stroke-width="1.4" />
    <polygon points={writerBox.right} fill={writer ? 'url(#rust-hatch-solid)' : 'var(--cube-side)'} stroke={conflict ? 'var(--danger)' : writer ? 'var(--accent)' : 'var(--ink)'} stroke-width="1.4" />
    <polygon points={writerBox.top} fill={conflict ? 'var(--danger-tint)' : writer ? 'var(--accent-fill)' : 'var(--cube-top)'} stroke={conflict ? 'var(--danger)' : writer ? 'var(--accent)' : 'var(--ink)'} stroke-width="1.4" />
    <text
      x={writerBox.centerTop.x}
      y={writerBox.centerTop.y + 4}
      text-anchor="middle"
      class="svg-mono"
      font-size="10.5"
      font-weight="700"
      fill={conflict ? 'var(--danger)' : writer ? '#ffffff' : 'var(--ink)'}
    >
      &amp;mut
    </text>

    <!-- Writer Bottom Plate -->
    <rect x="616" y="264" width="206" height="80" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text
      x="719"
      y="289"
      text-anchor="middle"
      class="svg-mono"
      font-size="12.5"
      font-weight="700"
      fill={conflict ? 'var(--danger)' : writer ? 'var(--accent)' : 'var(--ink)'}
    >
      {writer ? 'ACTIVE &mut T' : '+ Borrow &mut T'}
    </text>
    <text
      x="719"
      y="310"
      text-anchor="middle"
      class="svg-mono"
      font-size="10.5"
      fill={conflict ? 'var(--danger)' : 'var(--muted)'}
    >
      {conflict
        ? `Blocked: ${labState.lastErrorCode}`
        : writer
          ? 'Exclusive write access'
          : 'Needs 0 active borrows'}
    </text>
    <text x="719" y="330" text-anchor="middle" class="svg-sans" font-size="10.5" fill="var(--muted)">
      {appStore.locale === 'vi' ? 'Bấm để thử mượn độc quyền' : 'Click to acquire exclusive lock'}
    </text>
  </g>

  <!-- Footer Strip -->
  <g transform="translate(24, 426)">
    <rect width="812" height="38" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text x="406" y="23" text-anchor="middle" class="svg-sans" font-size="12" fill="var(--muted)">
      {appStore.locale === 'vi'
        ? 'Bấm thẻ `&T` hoặc `&mut T` để kiểm tra luật mượn · Bấm khối Owner ở giữa để `release` (NLL).'
        : 'Click `&T` or `&mut T` cards to test borrow rules · Click center Owner block to `release` (NLL).'}
    </text>
  </g>
</svg>
