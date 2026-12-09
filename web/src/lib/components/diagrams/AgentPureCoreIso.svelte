<script lang="ts">
  import { arrowHead, buildIsoBox, clipLabel, wrapSvgText } from '../../diagrams/iso';
  import type { RustLabState } from '../../rust/types';
  import { appStore } from '../../state/store.svelte';

  interface Props {
    labState: RustLabState;
    onRunCommand?: (cmd: string) => void;
  }

  let { labState, onRunCommand }: Props = $props();

  const ac = $derived(labState.agentCore);
  const policyBlocked = $derived(ac.policy === 'Deny');
  const policyAsk = $derived(ac.policy === 'Ask');
  const latestEvent = $derived(ac.eventLog[ac.eventLog.length - 1] ?? 'Init(StudioState)');

  const inputBox = buildIsoBox(0, 0, 0, 1.6, 1.35, 0.78, 129, 170, 20, 10, 14);
  const coreBox = buildIsoBox(0, 0, 0, 2.05, 1.65, 1.06, 426, 168, 22, 11, 15);
  const shellBox = $derived(
    buildIsoBox(0, 0, 0, 1.6, 1.35, policyBlocked ? 0.34 : 0.84, 723, 170, 20, 10, 14),
  );

  const policyLevels: Array<'Allow' | 'Ask' | 'Deny'> = ['Allow', 'Ask', 'Deny'];

  const footerLines = $derived(
    wrapSvgText(
      appStore.locale === 'vi'
        ? 'Bấm `+ StudioEvent` để bước tiếp · Bấm Shell để xoay vòng Policy (Allow/Ask/Deny) · Bấm Lõi để `rollback`.'
        : 'Click `+ StudioEvent` to step · Click Shell to cycle Policy (Allow/Ask/Deny) · Click Core to `rollback`.',
      106,
      2,
    ),
  );
</script>

<svg viewBox="0 0 860 480" class="iso-svg" role="img" aria-labelledby="agent-iso-title agent-iso-desc">
  <title id="agent-iso-title">
    {appStore.locale === 'vi' ? 'Kiến trúc Lõi Thuần Hàm & Vỏ Mệnh Lệnh (Ch 120)' : 'Functional Core / Imperative Shell Architecture'}
  </title>
  <desc id="agent-iso-desc">
    {appStore.locale === 'vi'
      ? 'Hàm thuần step(State, Event) trả về (State, Vec<Effect>) kiểm soát bởi dàn Policy Allow < Ask < Deny và ảnh chụp Merkle.'
      : 'Pure step(State, Event) returns (State, Vec<Effect>) gated by Policy lattice and Merkle snapshots.'}
  </desc>

  <!-- Header Banner -->
  <g transform="translate(24, 14)">
    <rect
      width="812"
      height="44"
      rx="9"
      fill="var(--paper-elevated)"
      stroke={policyBlocked ? 'var(--danger)' : 'var(--rule-strong)'}
      stroke-width="1.2"
    />
    <text x="18" y="27" class="svg-mono" font-size="12.5" font-weight="700" fill="var(--ink)">
      TURN #{ac.turn}  ·  MERKLE: {ac.merkleHash}  ·  LOG: {ac.eventLog.length} events
    </text>
    <rect
      x="604"
      y="8"
      width="194"
      height="28"
      rx="6"
      fill={policyBlocked ? 'var(--danger-tint)' : policyAsk ? 'var(--accent-tint)' : 'var(--sage-tint)'}
      stroke={policyBlocked ? 'var(--danger)' : policyAsk ? 'var(--accent)' : 'var(--sage)'}
      stroke-width="1.1"
    />
    <text
      x="701"
      y="26"
      text-anchor="middle"
      class="svg-mono"
      font-size="11.5"
      font-weight="700"
      fill={policyBlocked ? 'var(--danger)' : policyAsk ? 'var(--accent)' : 'var(--sage)'}
    >
      POLICY: {ac.policy.toUpperCase()}
    </text>
  </g>

  <!-- Pillar Headers -->
  <text x="133" y="90" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="var(--ink)">
    1. EVENT INPUT
  </text>
  <text x="430" y="90" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="var(--accent)">
    2. FUNCTIONAL CORE (PURE)
  </text>
  <text
    x="727"
    y="90"
    text-anchor="middle"
    class="svg-mono"
    font-size="11"
    font-weight="700"
    fill={policyBlocked ? 'var(--danger)' : policyAsk ? 'var(--accent)' : 'var(--sage)'}
  >
    3. IMPERATIVE SHELL
  </text>

  <!-- Corridor 1 Arrow: Input -> Pure Core (x=242..292) -->
  <line x1="242" y1="248" x2="286" y2="248" stroke="var(--accent)" stroke-width="2.3" />
  <polygon points={arrowHead(292, 248, 260, 248, 8)} fill="var(--accent)" />
  <rect x="245" y="216" width="44" height="20" rx="4" fill="var(--paper-card)" stroke="var(--rule-strong)" />
  <text x="267" y="230" text-anchor="middle" class="svg-mono" font-size="9.5" font-weight="700" fill="var(--ink)">
    Event
  </text>

  <!-- Corridor 2 Arrow: Pure Core -> Imperative Shell (x=568..618) -->
  <line
    x1="568"
    y1="248"
    x2="612"
    y2="248"
    stroke={policyBlocked ? 'var(--danger)' : policyAsk ? 'var(--accent)' : 'var(--sage)'}
    stroke-width="2.3"
    stroke-dasharray={policyBlocked ? '5 3' : undefined}
  />
  <polygon
    points={arrowHead(618, 248, 586, 248, 8)}
    fill={policyBlocked ? 'var(--danger)' : policyAsk ? 'var(--accent)' : 'var(--sage)'}
  />
  <rect
    x="568"
    y="216"
    width="50"
    height="20"
    rx="4"
    fill={policyBlocked ? 'var(--danger-tint)' : 'var(--paper-card)'}
    stroke={policyBlocked ? 'var(--danger)' : 'var(--rule-strong)'}
  />
  <text
    x="593"
    y="230"
    text-anchor="middle"
    class="svg-mono"
    font-size="9"
    font-weight="700"
    fill={policyBlocked ? 'var(--danger)' : policyAsk ? 'var(--accent)' : 'var(--sage)'}
  >
    {policyBlocked ? '✕ DENY' : 'Effects'}
  </text>

  <!-- Pillar 1: Event Input (Click -> step ApplyEdit) -->
  <g
    class="svg-clickable"
    role="button"
    tabindex="0"
    aria-label="step ApplyEdit"
    onclick={() => onRunCommand?.('step ApplyEdit')}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.('step ApplyEdit')}
  >
    <rect x="24" y="106" width="218" height="292" rx="12" fill="var(--paper-card)" stroke="var(--rule-strong)" stroke-width="1.3" />

    <polygon points={inputBox.left} fill="var(--cube-front)" stroke="var(--ink)" stroke-width="1.35" />
    <polygon points={inputBox.right} fill="var(--cube-side)" stroke="var(--ink)" stroke-width="1.35" />
    <polygon points={inputBox.top} fill="var(--cube-top)" stroke="var(--ink)" stroke-width="1.35" />
    <text x={inputBox.centerTop.x} y={inputBox.centerTop.y + 4} text-anchor="middle" class="svg-mono" font-size="10" font-weight="700" fill="var(--ink)">
      Event
    </text>

    <rect x="38" y="222" width="190" height="160" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text x="133" y="247" text-anchor="middle" class="svg-mono" font-size="13" font-weight="700" fill="var(--ink)">
      + StudioEvent
    </text>
    <text x="133" y="270" text-anchor="middle" class="svg-sans" font-size="10.5" fill="var(--muted)">
      {appStore.locale === 'vi' ? 'Sự kiện mới nhất:' : 'Latest event:'}
    </text>
    <rect x="48" y="280" width="170" height="30" rx="5" fill="var(--paper-card)" stroke="var(--rule)" />
    <text x="133" y="299" text-anchor="middle" class="svg-mono" font-size="10.5" font-weight="600" fill="var(--ink)">
      {clipLabel(latestEvent, 19)}
    </text>
    <rect x="48" y="330" width="170" height="34" rx="6" fill="var(--accent-tint)" stroke="var(--accent)" />
    <text x="133" y="351" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="var(--accent)">
      ▶ step ApplyEdit
    </text>
  </g>

  <!-- Pillar 2: Pure Functional Core (Click -> rollback) -->
  <g
    class="svg-clickable"
    role="button"
    tabindex="0"
    aria-label="rollback"
    onclick={() => onRunCommand?.('rollback')}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.('rollback')}
  >
    <rect x="292" y="106" width="276" height="292" rx="12" fill="var(--paper-card)" stroke="var(--accent)" stroke-width="1.7" />

    <polygon points={coreBox.left} fill="var(--accent-blush)" stroke="var(--ink)" stroke-width="1.4" />
    <polygon points={coreBox.right} fill="url(#rust-hatch-solid)" stroke="var(--ink)" stroke-width="1.4" />
    <polygon points={coreBox.top} fill="var(--accent-fill)" stroke="var(--ink)" stroke-width="1.4" />
    <text x={coreBox.centerTop.x} y={coreBox.centerTop.y + 4} text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="#ffffff">
      step()
    </text>

    <rect x="308" y="222" width="244" height="160" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text x="430" y="247" text-anchor="middle" class="svg-mono" font-size="13" font-weight="700" fill="var(--accent)">
      Pure step(State, Event)
    </text>
    <text x="430" y="269" text-anchor="middle" class="svg-mono" font-size="11" fill="var(--ink)">
      → (NextState, Vec&lt;Effect&gt;)
    </text>
    <rect x="322" y="280" width="216" height="30" rx="5" fill="var(--paper-card)" stroke="var(--rule)" />
    <text x="430" y="299" text-anchor="middle" class="svg-mono" font-size="10.5" font-weight="600" fill="var(--muted)">
      Merkle {ac.merkleHash} · {ac.eventLog.length} log
    </text>
    <rect x="322" y="330" width="216" height="34" rx="6" fill="var(--paper-card)" stroke="var(--rule-strong)" />
    <text x="430" y="351" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="var(--ink)">
      ↩ Click: Merkle rollback
    </text>
  </g>

  <!-- Pillar 3: Imperative Shell & Policy Lattice (Click -> cycle policy) -->
  <g
    class="svg-clickable"
    role="button"
    tabindex="0"
    aria-label="cycle policy"
    onclick={() => onRunCommand?.(`policy ${ac.policy === 'Allow' ? 'ask' : ac.policy === 'Ask' ? 'deny' : 'allow'}`)}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.(`policy ${ac.policy === 'Allow' ? 'ask' : ac.policy === 'Ask' ? 'deny' : 'allow'}`)}
  >
    <rect
      x="618"
      y="106"
      width="218"
      height="292"
      rx="12"
      fill="var(--paper-card)"
      stroke={policyBlocked ? 'var(--danger)' : policyAsk ? 'var(--accent)' : 'var(--sage)'}
      stroke-width="1.6"
    />

    <polygon
      points={shellBox.left}
      fill={policyBlocked ? 'var(--danger-tint)' : 'var(--cube-front)'}
      stroke={policyBlocked ? 'var(--danger)' : 'var(--ink)'}
      stroke-width="1.35"
    />
    <polygon
      points={shellBox.right}
      fill="var(--cube-side)"
      stroke={policyBlocked ? 'var(--danger)' : 'var(--ink)'}
      stroke-width="1.35"
    />
    <polygon
      points={shellBox.top}
      fill={policyBlocked ? 'var(--danger-tint)' : policyAsk ? 'var(--accent-tint)' : 'var(--sage-tint)'}
      stroke={policyBlocked ? 'var(--danger)' : policyAsk ? 'var(--accent)' : 'var(--sage)'}
      stroke-width="1.45"
    />
    <text
      x={shellBox.centerTop.x}
      y={shellBox.centerTop.y + 4}
      text-anchor="middle"
      class="svg-mono"
      font-size="10.5"
      font-weight="700"
      fill={policyBlocked ? 'var(--danger)' : policyAsk ? 'var(--accent)' : 'var(--sage)'}
    >
      {ac.policy}
    </text>

    <rect x="632" y="222" width="190" height="160" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />

    <!-- Policy Lattice Pills: Allow < Ask < Deny -->
    {#each policyLevels as lvl, i (lvl)}
      {@const px = 640 + i * 59}
      {@const active = ac.policy === lvl}
      <rect
        x={px}
        y="233"
        width="54"
        height="22"
        rx="4"
        fill={active
          ? lvl === 'Deny'
            ? 'var(--danger-tint)'
            : lvl === 'Ask'
              ? 'var(--accent-tint)'
              : 'var(--sage-tint)'
          : 'var(--paper-card)'}
        stroke={active
          ? lvl === 'Deny'
            ? 'var(--danger)'
            : lvl === 'Ask'
              ? 'var(--accent)'
              : 'var(--sage)'
          : 'var(--rule)'}
      />
      <text
        x={px + 27}
        y="248"
        text-anchor="middle"
        class="svg-mono"
        font-size="9.5"
        font-weight={active ? '700' : '500'}
        fill={active
          ? lvl === 'Deny'
            ? 'var(--danger)'
            : lvl === 'Ask'
              ? 'var(--accent)'
              : 'var(--sage)'
          : 'var(--muted)'}
      >
        {lvl}
      </text>
    {/each}

    <text x="727" y="274" text-anchor="middle" class="svg-sans" font-size="10.5" fill="var(--muted)">
      {appStore.locale === 'vi' ? 'Hiệu ứng Shell:' : 'Shell effect:'}
    </text>
    <rect
      x="642"
      y="282"
      width="170"
      height="30"
      rx="5"
      fill={policyBlocked ? 'var(--danger-tint)' : 'var(--paper-card)'}
      stroke={policyBlocked ? 'var(--danger)' : 'var(--rule)'}
    />
    <text
      x="727"
      y="301"
      text-anchor="middle"
      class="svg-mono"
      font-size="10"
      font-weight="700"
      fill={policyBlocked ? 'var(--danger)' : 'var(--ink)'}
    >
      {clipLabel(ac.effects[0] ?? 'No Effect', 19)}
    </text>

    <rect
      x="642"
      y="330"
      width="170"
      height="34"
      rx="6"
      fill="var(--paper-card)"
      stroke={policyBlocked ? 'var(--danger)' : policyAsk ? 'var(--accent)' : 'var(--sage)'}
    />
    <text
      x="727"
      y="351"
      text-anchor="middle"
      class="svg-mono"
      font-size="11"
      font-weight="700"
      fill={policyBlocked ? 'var(--danger)' : policyAsk ? 'var(--accent)' : 'var(--sage)'}
    >
      ↻ Cycle Policy
    </text>
  </g>

  <!-- Footer Strip (Auto-wrapped to guarantee fit inside 860px) -->
  <g transform="translate(24, 422)">
    <rect width="812" height="44" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    {#if footerLines.length === 1}
      <text x="406" y="26" text-anchor="middle" class="svg-sans" font-size="12" fill="var(--muted)">
        {footerLines[0]}
      </text>
    {:else}
      {#each footerLines as line, li (li)}
        <text x="406" y={18 + li * 16} text-anchor="middle" class="svg-sans" font-size="11.5" fill="var(--muted)">
          {line}
        </text>
      {/each}
    {/if}
  </g>
</svg>
