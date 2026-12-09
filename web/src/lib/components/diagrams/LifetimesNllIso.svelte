<script lang="ts">
  import { buildExtrudedBar } from '../../diagrams/iso';
  import type { RustLabState } from '../../rust/types';
  import { appStore } from '../../state/store.svelte';

  interface Props {
    labState: RustLabState;
    onRunCommand?: (cmd: string) => void;
  }

  let { labState, onRunCommand }: Props = $props();

  const lt = $derived(labState.lifetimes);
  const TICKS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

  function lineToX(line: number): number {
    const clamped = Math.max(1, Math.min(10, line));
    return 248 + ((clamped - 1) / 9) * 560;
  }

  const outerBar = $derived(buildExtrudedBar(lineToX(1), lineToX(lt.outerEnd), 144, 38, 10, -10));
  const innerBar = $derived(
    buildExtrudedBar(lineToX(lt.innerStart), lineToX(lt.innerEnd), 254, 38, 10, -10),
  );
  const dropX = $derived(lineToX(lt.innerEnd));
  const outerEndX = $derived(lineToX(lt.outerEnd));
  const danglingSpanW = $derived(Math.max(0, outerEndX - dropX));
  const dropPillX = $derived(Math.min(716, Math.max(344, dropX)));
</script>

<svg viewBox="0 0 860 480" class="iso-svg" role="img" aria-labelledby="lt-iso-title lt-iso-desc">
  <title id="lt-iso-title">
    {appStore.locale === 'vi' ? 'Sơ đồ Vòng đời Lifetimes & NLL' : 'Rust Lifetimes & Dangling Check (E0597)'}
  </title>
  <desc id="lt-iso-desc">
    {appStore.locale === 'vi'
      ? "Tham chiếu 'a không được phép sống lâu hơn chủ sở hữu 'b nó trỏ tới."
      : "A reference lifetime 'a cannot outlive the owner scope 'b it borrows from."}
  </desc>

  <!-- Header Banner -->
  <g transform="translate(24, 14)">
    <rect
      width="812"
      height="44"
      rx="9"
      fill="var(--paper-elevated)"
      stroke={lt.danglingError ? 'var(--danger)' : 'var(--rule-strong)'}
      stroke-width="1.2"
    />
    <text x="18" y="27" class="svg-mono" font-size="12.5" font-weight="700" fill="var(--ink)">
      LIFETIMES: 'a outer (L1..L{lt.outerEnd})  vs  'b inner (L{lt.innerStart}..L{lt.innerEnd})
    </text>
    <rect
      x="590"
      y="8"
      width="208"
      height="28"
      rx="6"
      fill={lt.danglingError ? 'var(--danger-tint)' : 'var(--sage-tint)'}
      stroke={lt.danglingError ? 'var(--danger)' : 'var(--sage)'}
      stroke-width="1.1"
    />
    <text
      x="694"
      y="26"
      text-anchor="middle"
      class="svg-mono"
      font-size="11.5"
      font-weight="700"
      fill={lt.danglingError ? 'var(--danger)' : 'var(--sage)'}
    >
      {lt.danglingError ? 'error[E0597] DANGLING!' : "VALID ('b >= 'a)"}
    </text>
  </g>

  <!-- Timeline Ruler Backdrop (x=224..836) -->
  <rect
    x="224"
    y="72"
    width="612"
    height="338"
    rx="12"
    fill="var(--paper-card)"
    fill-opacity="0.78"
    stroke="var(--rule-strong)"
    stroke-width="1.2"
  />

  <!-- Line Number Ticks (L1 .. L10) -->
  {#each TICKS as lineNum (lineNum)}
    {@const tx = lineToX(lineNum)}
    <line x1={tx} y1="104" x2={tx} y2="338" stroke="var(--rule)" stroke-width="1" stroke-dasharray="3 4" />
    <text x={tx} y="94" text-anchor="middle" class="svg-mono" font-size="11" font-weight="600" fill="var(--muted)">
      L{lineNum}
    </text>
  {/each}

  <!-- Vertical Drop Cutoff Marker at innerEnd -->
  <line
    x1={dropX}
    y1="112"
    x2={dropX}
    y2="352"
    stroke={lt.danglingError ? 'var(--danger)' : 'var(--sage)'}
    stroke-width="2"
    stroke-dasharray="5 4"
  />
  <circle cx={dropX} cy="352" r="4" fill={lt.danglingError ? 'var(--danger)' : 'var(--sage)'} />

  <!-- Track 1: Outer Reference 'a (Clickable -> scope expand) -->
  <g
    class="svg-clickable"
    role="button"
    tabindex="0"
    aria-label="scope expand"
    onclick={() => onRunCommand?.('scope expand')}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.('scope expand')}
  >
    <!-- Left Label Card -->
    <rect x="24" y="124" width="186" height="78" rx="10" fill="var(--paper-card)" stroke="var(--accent)" stroke-width="1.5" />
    <text x="38" y="149" class="svg-mono" font-size="13" font-weight="700" fill="var(--accent)">
      'a · ref r
    </text>
    <text x="38" y="170" class="svg-mono" font-size="11" fill="var(--ink)">
      Scope: L1 .. L{lt.outerEnd}
    </text>
    <text x="38" y="189" class="svg-sans" font-size="10.5" fill="var(--muted)">
      {appStore.locale === 'vi' ? 'Bấm: mở rộng (expand)' : 'Click: scope expand'}
    </text>
    <line x1="210" y1="163" x2={outerBar.frontX} y2="163" stroke="var(--accent)" stroke-width="1.5" />

    <!-- 3D Extruded Bar -->
    <polygon points={outerBar.top} fill="var(--accent-blush)" stroke="var(--ink)" stroke-width="1.3" />
    <polygon points={outerBar.right} fill="url(#rust-hatch-solid)" stroke="var(--ink)" stroke-width="1.3" />
    <rect
      x={outerBar.frontX}
      y={outerBar.frontY}
      width={outerBar.width}
      height={outerBar.height}
      rx="3"
      fill="var(--accent-fill)"
      stroke="var(--ink)"
      stroke-width="1.3"
    />
    <text
      x={outerBar.centerX}
      y={outerBar.centerY + 4.5}
      text-anchor="middle"
      class="svg-mono"
      font-size="12"
      font-weight="700"
      fill="#ffffff"
    >
      'a: ref r active (L1 .. L{lt.outerEnd})
    </text>
  </g>

  <!-- Track 2: Inner Owner 'b (Clickable -> scope shrink) -->
  <g
    class="svg-clickable"
    role="button"
    tabindex="0"
    aria-label="scope shrink"
    onclick={() => onRunCommand?.('scope shrink')}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.('scope shrink')}
  >
    <!-- Left Label Card -->
    <rect
      x="24"
      y="234"
      width="186"
      height="78"
      rx="10"
      fill="var(--paper-card)"
      stroke={lt.danglingError ? 'var(--danger)' : 'var(--sage)'}
      stroke-width="1.5"
    />
    <text
      x="38"
      y="259"
      class="svg-mono"
      font-size="13"
      font-weight="700"
      fill={lt.danglingError ? 'var(--danger)' : 'var(--sage)'}
    >
      'b · owner x
    </text>
    <text x="38" y="280" class="svg-mono" font-size="11" fill="var(--ink)">
      Scope: L{lt.innerStart} .. L{lt.innerEnd}
    </text>
    <text x="38" y="299" class="svg-sans" font-size="10.5" fill="var(--muted)">
      {appStore.locale === 'vi' ? 'Bấm: thu hẹp (shrink)' : 'Click: scope shrink'}
    </text>
    <line
      x1="210"
      y1="273"
      x2={innerBar.frontX}
      y2="273"
      stroke={lt.danglingError ? 'var(--danger)' : 'var(--sage)'}
      stroke-width="1.5"
      stroke-dasharray="4 3"
    />

    <!-- 3D Extruded Bar -->
    <polygon
      points={innerBar.top}
      fill={lt.danglingError ? 'var(--danger-tint)' : 'var(--cube-front)'}
      stroke={lt.danglingError ? 'var(--danger)' : 'var(--sage)'}
      stroke-width="1.3"
    />
    <polygon
      points={innerBar.right}
      fill="var(--cube-side)"
      stroke={lt.danglingError ? 'var(--danger)' : 'var(--sage)'}
      stroke-width="1.3"
    />
    <rect
      x={innerBar.frontX}
      y={innerBar.frontY}
      width={innerBar.width}
      height={innerBar.height}
      rx="3"
      fill={lt.danglingError ? 'var(--danger-tint)' : 'var(--sage-tint)'}
      stroke={lt.danglingError ? 'var(--danger)' : 'var(--sage)'}
      stroke-width="1.5"
    />
    <text
      x={innerBar.centerX}
      y={innerBar.centerY + 4.5}
      text-anchor="middle"
      class="svg-mono"
      font-size="12"
      font-weight="700"
      fill={lt.danglingError ? 'var(--danger)' : 'var(--ink)'}
    >
      'b: owner x (L{lt.innerStart}..L{lt.innerEnd})
    </text>
  </g>

  <!-- Dangling Hazard Span when innerEnd < outerEnd and danglingError -->
  {#if lt.danglingError && danglingSpanW > 40}
    <rect
      x={dropX + 2}
      y="254"
      width={danglingSpanW - 2}
      height="38"
      rx="4"
      fill="url(#rust-hatch-danger)"
      stroke="var(--danger)"
      stroke-width="1.5"
      stroke-dasharray="5 3"
    />
    <text
      x={dropX + danglingSpanW / 2}
      y="277"
      text-anchor="middle"
      class="svg-mono"
      font-size="11.5"
      font-weight="700"
      fill="var(--danger)"
    >
      DANGLING! E0597 (L{lt.innerEnd}..L{lt.outerEnd})
    </text>
  {/if}

  <!-- Bottom Drop Status Callout Pill -->
  <rect
    x={dropPillX - 114}
    y="358"
    width="228"
    height="32"
    rx="7"
    fill={lt.danglingError ? 'var(--danger-tint)' : 'var(--sage-tint)'}
    stroke={lt.danglingError ? 'var(--danger)' : 'var(--sage)'}
    stroke-width="1.2"
  />
  <text
    x={dropPillX}
    y="378"
    text-anchor="middle"
    class="svg-mono"
    font-size="11"
    font-weight="700"
    fill={lt.danglingError ? 'var(--danger)' : 'var(--sage)'}
  >
    {lt.danglingError
      ? `✕ drop(x) @ L${lt.innerEnd} < L${lt.outerEnd}`
      : `✓ drop(x) @ L${lt.innerEnd} · NLL Safe`}
  </text>

  <!-- Footer Strip -->
  <g transform="translate(24, 426)">
    <rect width="812" height="38" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text x="406" y="23" text-anchor="middle" class="svg-sans" font-size="12" fill="var(--muted)">
      {appStore.locale === 'vi'
        ? "Bấm thẻ `'b` để thu hẹp scope (`scope shrink` → E0597) · Bấm thẻ `'a` để mở rộng hợp lệ."
        : "Click `'b` to shrink owner scope (`scope shrink` → E0597) · Click `'a` to expand validly."}
    </text>
  </g>
</svg>
