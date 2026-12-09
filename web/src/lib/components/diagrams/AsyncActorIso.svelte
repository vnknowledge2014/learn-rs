<script lang="ts">
  import { arrowHead, buildIsoBox, clipLabel } from '../../diagrams/iso';
  import type { RustLabState } from '../../rust/types';
  import { appStore } from '../../state/store.svelte';

  interface Props {
    labState: RustLabState;
    onRunCommand?: (cmd: string) => void;
  }

  let { labState, onRunCommand }: Props = $props();

  const rt = $derived(labState.runtime);

  const taskRows = $derived(
    rt.tasks.slice(-3).map((t, idx) => {
      const rowY = 106 + idx * 102;
      const box = buildIsoBox(0, 0, 0, 1.15, 0.95, t.state === 'done' ? 0.34 : 0.72, 236, rowY + 44, 17, 8.5, 13);
      return { idx, t, rowY, midY: rowY + 44, box };
    }),
  );

  const chanBox = $derived(
    buildIsoBox(0, 0, 0, 1.9, 1.5, rt.backpressure ? 1.05 : 0.78, 456, 166, 21, 10.5, 14),
  );

  const pollBox = buildIsoBox(0, 0, 0, 1.65, 1.35, 0.82, 731, 208, 20, 10, 14);

  const bufferSlots = $derived(
    Array.from({ length: Math.max(1, Math.min(rt.channelCap, 3)) }, (_, i) => ({
      index: i,
      msg: rt.channelQueue[i] ?? null,
      slotY: 234 + i * 38,
    })),
  );
</script>

<svg viewBox="0 0 860 480" class="iso-svg" role="img" aria-labelledby="async-iso-title async-iso-desc">
  <title id="async-iso-title">
    {appStore.locale === 'vi' ? 'Mô hình Tokio Task & Hộp thư Actor có Backpressure' : 'Tokio Executor & Bounded mpsc Actor Channel'}
  </title>
  <desc id="async-iso-desc">
    {appStore.locale === 'vi'
      ? 'Kênh mpsc giới hạn sức chứa ngăn tràn bộ nhớ thông qua áp suất ngược (backpressure).'
      : 'Bounded mpsc channels enforce backpressure when producers outrun consumers.'}
  </desc>

  <!-- Header Banner -->
  <g transform="translate(24, 14)">
    <rect
      width="812"
      height="44"
      rx="9"
      fill="var(--paper-elevated)"
      stroke={rt.backpressure ? 'var(--danger)' : 'var(--rule-strong)'}
      stroke-width="1.2"
    />
    <text x="18" y="27" class="svg-mono" font-size="12.5" font-weight="700" fill="var(--ink)">
      BOUNDED mpsc({rt.channelCap})  ·  {rt.channelQueue.length}/{rt.channelCap} queued  ·  {rt.tasks.length} tasks
    </text>
    <rect
      x="592"
      y="8"
      width="206"
      height="28"
      rx="6"
      fill={rt.backpressure ? 'var(--danger-tint)' : 'var(--sage-tint)'}
      stroke={rt.backpressure ? 'var(--danger)' : 'var(--sage)'}
      stroke-width="1.1"
    />
    <text
      x="695"
      y="26"
      text-anchor="middle"
      class="svg-mono"
      font-size="11"
      font-weight="700"
      fill={rt.backpressure ? 'var(--danger)' : 'var(--sage)'}
    >
      {rt.backpressure ? 'BACKPRESSURE ACTIVE' : 'CHANNEL READY'}
    </text>
  </g>

  <!-- Column Headers -->
  <text x="154" y="90" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="var(--ink)">
    TOKIO TASKS (PRODUCERS)
  </text>
  <text x="460" y="90" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill={rt.backpressure ? 'var(--danger)' : 'var(--accent)'}>
    BOUNDED mpsc CHANNEL
  </text>
  <text x="735" y="90" text-anchor="middle" class="svg-mono" font-size="11" font-weight="700" fill="var(--sage)">
    ACTOR CONSUMER
  </text>

  <!-- Corridor 1: Tasks -> Bounded Channel (x=284..342) -->
  {#each taskRows as { idx, t, midY } (`${idx}-${t.id}-edge`)}
    <path
      d={`M 284 ${midY} C 312 ${midY}, 312 248, 336 248`}
      fill="none"
      stroke={rt.backpressure ? 'var(--danger)' : 'var(--accent)'}
      stroke-width="1.7"
      stroke-dasharray={t.state === 'pending' || rt.backpressure ? '4 3' : undefined}
    />
  {/each}
  <polygon points={arrowHead(342, 248, 322, 248, 8)} fill={rt.backpressure ? 'var(--danger)' : 'var(--accent)'} />
  <rect x="289" y="114" width="48" height="20" rx="4" fill="var(--paper-card)" stroke="var(--rule-strong)" />
  <text x="313" y="128" text-anchor="middle" class="svg-mono" font-size="9.5" font-weight="700" fill={rt.backpressure ? 'var(--danger)' : 'var(--accent)'}>
    send()
  </text>

  <!-- Corridor 2: Bounded Channel -> Actor::poll() (x=578..634) -->
  <line x1="578" y1="252" x2="628" y2="252" stroke="var(--sage)" stroke-width="2.4" />
  <polygon points={arrowHead(634, 252, 600, 252, 8.5)} fill="var(--sage)" />
  <rect x="582" y="218" width="48" height="20" rx="4" fill="var(--paper-card)" stroke="var(--sage)" />
  <text x="606" y="232" text-anchor="middle" class="svg-mono" font-size="9.5" font-weight="700" fill="var(--sage)">
    recv()
  </text>

  <!-- Column 1: 3 Non-Overlapping Tokio Task Rows -->
  {#each taskRows as { idx, t, rowY, box } (`${idx}-${t.id}`)}
    {@const isDone = t.state === 'done'}
    {@const isReady = t.state === 'ready'}
    <g>
      <rect
        x="24"
        y={rowY}
        width="260"
        height="88"
        rx="10"
        fill="var(--paper-card)"
        stroke={isDone ? 'var(--sage)' : isReady ? 'var(--accent)' : 'var(--rule-strong)'}
        stroke-width="1.3"
      />
      <text x="38" y={rowY + 30} class="svg-mono" font-size="12.5" font-weight="700" fill="var(--ink)">
        {clipLabel(t.name, 16)}
      </text>
      <rect
        x="38"
        y={rowY + 46}
        width="76"
        height="22"
        rx="5"
        fill={isDone ? 'var(--sage-tint)' : isReady ? 'var(--accent-tint)' : 'var(--paper-elevated)'}
        stroke={isDone ? 'var(--sage)' : isReady ? 'var(--accent)' : 'var(--rule-strong)'}
      />
      <text
        x="76"
        y={rowY + 61}
        text-anchor="middle"
        class="svg-mono"
        font-size="9.5"
        font-weight="700"
        fill={isDone ? 'var(--sage)' : isReady ? 'var(--accent)' : 'var(--muted)'}
      >
        {t.state.toUpperCase()}
      </text>
      <text x="124" y={rowY + 61} class="svg-mono" font-size="10.5" fill="var(--muted)">
        #{t.id}
      </text>

      <!-- Mini Isometric Task Cube on Right of Card -->
      <polygon points={box.left} fill="var(--cube-front)" stroke="var(--ink)" stroke-width="1.2" />
      <polygon points={box.right} fill="var(--cube-side)" stroke="var(--ink)" stroke-width="1.2" />
      <polygon
        points={box.top}
        fill={isDone ? 'var(--sage-tint)' : isReady ? 'var(--accent-tint)' : 'var(--cube-top)'}
        stroke={isDone ? 'var(--sage)' : isReady ? 'var(--accent)' : 'var(--ink)'}
        stroke-width="1.2"
      />
      <text
        x={box.centerTop.x}
        y={box.centerTop.y + 3.5}
        text-anchor="middle"
        class="svg-mono"
        font-size="9.5"
        font-weight="700"
        fill={isDone ? 'var(--sage)' : isReady ? 'var(--accent)' : 'var(--ink)'}
      >
        {t.id}
      </text>
    </g>
  {/each}

  <!-- Column 2: Bounded mpsc Channel + Visual Capacity Buffer Slots (Click -> send) -->
  <g
    class="svg-clickable"
    role="button"
    tabindex="0"
    aria-label="send msg"
    onclick={() => onRunCommand?.(`send msg#${rt.channelQueue.length + 1}`)}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.(`send msg#${rt.channelQueue.length + 1}`)}
  >
    <rect
      x="342"
      y="106"
      width="236"
      height="292"
      rx="12"
      fill="var(--paper-card)"
      stroke={rt.backpressure ? 'var(--danger)' : 'var(--accent)'}
      stroke-width="1.7"
    />

    <!-- Channel Isometric Cube -->
    <polygon points={chanBox.left} fill="var(--accent-blush)" stroke={rt.backpressure ? 'var(--danger)' : 'var(--ink)'} stroke-width="1.4" />
    <polygon points={chanBox.right} fill="url(#rust-hatch-solid)" stroke={rt.backpressure ? 'var(--danger)' : 'var(--ink)'} stroke-width="1.4" />
    <polygon points={chanBox.top} fill={rt.backpressure ? 'var(--danger-tint)' : 'var(--accent-fill)'} stroke={rt.backpressure ? 'var(--danger)' : 'var(--ink)'} stroke-width="1.4" />
    <text
      x={chanBox.centerTop.x}
      y={chanBox.centerTop.y + 4}
      text-anchor="middle"
      class="svg-mono"
      font-size="11"
      font-weight="700"
      fill={rt.backpressure ? 'var(--danger)' : '#ffffff'}
    >
      {rt.channelQueue.length}/{rt.channelCap}
    </text>

    <text x="460" y="222" text-anchor="middle" class="svg-mono" font-size="10" font-weight="700" fill="var(--muted)">
      QUEUE BUFFER (CAP = {rt.channelCap})
    </text>

    <!-- Visual Bounded Buffer Slots -->
    {#each bufferSlots as slot (slot.index)}
      <rect
        x="358"
        y={slot.slotY}
        width="204"
        height="30"
        rx="6"
        fill={slot.msg ? (rt.backpressure ? 'var(--danger-tint)' : 'var(--accent-tint)') : 'var(--paper-elevated)'}
        stroke={slot.msg ? (rt.backpressure ? 'var(--danger)' : 'var(--accent)') : 'var(--rule-strong)'}
        stroke-width="1.2"
        stroke-dasharray={slot.msg ? undefined : '4 3'}
      />
      <text
        x="370"
        y={slot.slotY + 19}
        class="svg-mono"
        font-size="11"
        font-weight={slot.msg ? '700' : '500'}
        fill={slot.msg ? (rt.backpressure ? 'var(--danger)' : 'var(--ink)') : 'var(--muted)'}
      >
        #{slot.index + 1}  {slot.msg ? clipLabel(slot.msg, 18) : '(empty slot)'}
      </text>
    {/each}

    <!-- Action Prompt Pill -->
    <rect
      x="358"
      y="354"
      width="204"
      height="30"
      rx="6"
      fill={rt.backpressure ? 'var(--danger-tint)' : 'var(--paper-elevated)'}
      stroke={rt.backpressure ? 'var(--danger)' : 'var(--rule-strong)'}
    />
    <text
      x="460"
      y="373"
      text-anchor="middle"
      class="svg-mono"
      font-size="10.5"
      font-weight="700"
      fill={rt.backpressure ? 'var(--danger)' : 'var(--accent)'}
    >
      {rt.backpressure ? '⚠ FULL — await poll()' : '+ Click to send()'}
    </text>
  </g>

  <!-- Column 3: Actor Consumer (Click -> poll) -->
  <g
    class="svg-clickable"
    role="button"
    tabindex="0"
    aria-label="poll"
    onclick={() => onRunCommand?.('poll')}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onRunCommand?.('poll')}
  >
    <rect x="634" y="146" width="202" height="212" rx="12" fill="var(--paper-card)" stroke="var(--sage)" stroke-width="1.6" />

    <!-- Consumer Isometric Cube -->
    <polygon points={pollBox.left} fill="var(--cube-front)" stroke="var(--ink)" stroke-width="1.35" />
    <polygon points={pollBox.right} fill="var(--cube-side)" stroke="var(--ink)" stroke-width="1.35" />
    <polygon points={pollBox.top} fill="var(--sage-tint)" stroke="var(--sage)" stroke-width="1.45" />
    <text x={pollBox.centerTop.x} y={pollBox.centerTop.y + 4} text-anchor="middle" class="svg-mono" font-size="10.5" font-weight="700" fill="var(--sage)">
      poll
    </text>

    <!-- Consumer Info Plate -->
    <rect x="648" y="258" width="174" height="84" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text x="735" y="283" text-anchor="middle" class="svg-mono" font-size="13" font-weight="700" fill="var(--sage)">
      Actor::poll()
    </text>
    <text x="735" y="305" text-anchor="middle" class="svg-mono" font-size="11" fill="var(--ink)">
      {rt.channelQueue.length > 0 ? `${rt.channelQueue.length} msg waiting` : 'Queue idle'}
    </text>
    <text x="735" y="326" text-anchor="middle" class="svg-sans" font-size="10.5" fill="var(--muted)">
      {appStore.locale === 'vi' ? 'Bấm để rút 1 msg' : 'Click to drain 1 msg'}
    </text>
  </g>

  <!-- Footer Strip -->
  <g transform="translate(24, 426)">
    <rect width="812" height="38" rx="8" fill="var(--paper-elevated)" stroke="var(--rule)" />
    <text x="406" y="23" text-anchor="middle" class="svg-sans" font-size="12" fill="var(--muted)">
      {appStore.locale === 'vi'
        ? 'Bấm kênh `mpsc` để gửi thêm thông điệp (`send`) · Bấm `Actor::poll()` để rút hàng đợi.'
        : 'Click the `mpsc` channel to enqueue (`send`) · Click `Actor::poll()` to drain the queue.'}
    </text>
  </g>
</svg>
