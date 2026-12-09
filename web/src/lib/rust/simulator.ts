import { getChapterMeta } from '../curriculum/meta';
import type { DiagramKind } from '../curriculum/types';
import type {
  HeapBlockSlot,
  RustLabCommandResult,
  RustLabState,
  StackFrameSlot,
} from './types';

function cloneState(s: RustLabState): RustLabState {
  return JSON.parse(JSON.stringify(s)) as RustLabState;
}

function shortMerkle(seed: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < seed.length; i++) {
    h ^= seed.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return (h >>> 0).toString(16).padStart(8, '0');
}

const RUSTC_EXPLAINS: Record<string, string> = {
  E0382:
    'E0382 (borrow of moved value): You transferred ownership to another binding or function. Clone explicitly or borrow with `&T`.',
  E0502:
    'E0502 (borrow conflict): Rust forbids simultaneous `&T` and `&mut T` to the same target. End the immutable borrow first (NLL).',
  E0499:
    'E0499 (double mutable borrow): Only one `&mut T` may access a value at once. Drop the first `&mut` before creating a second.',
  E0505:
    'E0505 (cannot move out while borrowed): An active borrow still points to this owner. Release borrows before moving or dropping.',
  E0597:
    'E0597 (borrowed value does not live long enough): The target owner drops before the outer reference ends. Extend owner lifetime or return owned data.',
  E0384:
    'E0384 (cannot assign twice to immutable variable): Add `mut` (`let mut x`) when reassignment is intentional.',
  E0308:
    'E0308 (mismatched types): Return or expression type disagrees with signature. Check missing/extra semicolons or explicit casts.',
  E0277:
    'E0277 (trait bound not satisfied): Type lacks required trait (`Debug`, `Clone`, `Send`, `Display`). Implement or derive it.',
  E0106:
    'E0106 (missing lifetime specifier): Add explicit `\'a` parameter so the compiler knows how output reference relates to input references.',
  E0133:
    'E0133 (unsafe operation requires unsafe block): Wrap raw pointer deref or FFI calls in `unsafe { ... }` and document the safety invariant.',
};

export function createLabScenario(
  diagramKind: DiagramKind = 'ownership-move',
  chapterId = 'ch06',
): RustLabState {
  const baseStack: StackFrameSlot[] =
    diagramKind === 'memory-stack-heap'
      ? [
          { name: 'score', typeName: 'i32', value: '100', moved: false, scopeDepth: 1 },
          { name: 'flag', typeName: 'bool', value: 'true', moved: false, scopeDepth: 1 },
          {
            name: 'title',
            typeName: 'String',
            value: 'ptr->0xA1',
            moved: false,
            heapId: '0xA1',
            scopeDepth: 1,
          },
        ]
      : [
          {
            name: 's1',
            typeName: 'String',
            value: 'ptr->0xA1',
            moved: false,
            heapId: '0xA1',
            scopeDepth: 1,
          },
          { name: 'count', typeName: 'i32', value: '42', moved: false, scopeDepth: 1 },
        ];

  const baseHeap: HeapBlockSlot[] = [
    {
      id: '0xA1',
      label: diagramKind === 'memory-stack-heap' ? 'Rust Masterclass' : 'Xin chao Rust',
      bytes: 13,
      capacity: 16,
      owner: diagramKind === 'memory-stack-heap' ? 'title' : 's1',
      freed: false,
      immutableBorrows: diagramKind === 'borrow-checker' ? ['r1'] : [],
      mutableBorrow: null,
    },
  ];

  return {
    diagramKind,
    chapterId,
    stackFrames: baseStack,
    heapBlocks: baseHeap,
    lifetimes: {
      outerEnd: 10,
      innerStart: 3,
      innerEnd: 7,
      refTarget: 'outer',
      danglingError: false,
    },
    pipeline: {
      items: [
        { val: 2, ok: true },
        { val: 3, ok: true },
        { val: 4, ok: true },
        { val: 6, ok: true },
      ],
      filterEven: true,
      multiplyBy: 10,
      useAndThen: true,
      lastResults: ['Ok(20)', 'Ok(40)', 'Ok(60)'],
    },
    runtime: {
      tasks: [
        { id: 't1', name: 'ingest_req', state: 'done' },
        { id: 't2', name: 'decode_frame', state: 'ready' },
        { id: 't3', name: 'wal_flush', state: 'pending' },
      ],
      channelCap: 3,
      channelQueue: ['msg#1'],
      backpressure: false,
    },
    agentCore: {
      turn: 1,
      policy: 'Allow',
      kvPrefixFrozen: true,
      eventLog: ['Init(StudioState)'],
      merkleHash: shortMerkle('Init(StudioState)'),
      effects: ['EmitTrace("ready")'],
    },
    lastErrorCode: null,
    lastAction: 'init',
    history: [],
  };
}

export function runRustLabCommand(
  state: RustLabState,
  rawCommand: string,
): RustLabCommandResult {
  const cmd = rawCommand.trim();
  if (!cmd) {
    return { nextState: state, output: '', error: null, errorCode: null };
  }

  const next = cloneState(state);
  next.lastErrorCode = null;
  const parts = cmd.split(/\s+/);
  const verb = parts[0].toLowerCase();

  let output = '';
  let error: string | null = null;
  let errorCode: string | null = null;

  const fail = (code: string, msg: string) => {
    next.lastErrorCode = code;
    errorCode = code;
    error = `error[${code}]: ${msg}`;
  };

  if (verb === 'reset') {
    const fresh = createLabScenario(state.diagramKind, state.chapterId);
    fresh.lastAction = 'reset';
    fresh.history = [
      ...state.history.slice(-16),
      { command: cmd, output: 'Lab scenario reset.', error: null, errorCode: null },
    ];
    return { nextState: fresh, output: 'Lab scenario reset.', error: null, errorCode: null };
  }

  if (verb === 'help') {
    output = [
      'Commands (80% STE100 Rust Lab):',
      '  alloc <var> <text>       Allocate a String on the Heap',
      '  let <var>:i32 = <num>    Push a Copy integer on the Stack',
      '  move <src> <dst>         Transfer ownership (invalidates <src>)',
      '  clone <src> <dst>        Deep-clone Heap block to a new owner',
      '  use <var>                Read <var> (triggers E0382 if moved)',
      '  borrow &<var> | &mut <var>  Create shared or exclusive borrow',
      '  release                  End active borrows (NLL)',
      '  drop <var>               Drop owner and free Heap memory',
      '  scope shrink | expand    Test lifetime \'a vs \'b (E0597)',
      '  pipe run | toggle-err | filter  Run lazy Iterator + Result pipeline',
      '  spawn <name> | send <msg> | poll  Test Tokio task & mpsc backpressure',
      '  step <ev> | policy allow|ask|deny | rollback  Drive Ch120 Pure Core',
      '  rustc --explain E0382    Explain compiler error code',
      '  cargo run -p ch06        Verify crate command',
    ].join('\n');
    next.lastAction = 'help';
  } else if (verb === 'alloc' && parts.length >= 2) {
    const varName = parts[1].replace(/[^a-zA-Z0-9_]/g, '');
    const text = parts.slice(2).join(' ') || 'data';
    const existing = next.stackFrames.find((f) => f.name === varName && !f.moved);
    if (existing) {
      fail('E0384', `Variable '${varName}' already exists in current scope. Choose a fresh name.`);
    } else {
      const hex = `0xA${next.heapBlocks.length + 1}`;
      next.heapBlocks.push({
        id: hex,
        label: text.slice(0, 24),
        bytes: text.length,
        capacity: Math.max(16, text.length),
        owner: varName,
        freed: false,
        immutableBorrows: [],
        mutableBorrow: null,
      });
      next.stackFrames.push({
        name: varName,
        typeName: 'String',
        value: `ptr->${hex}`,
        moved: false,
        heapId: hex,
        scopeDepth: 1,
      });
      next.lastAction = `alloc ${varName}`;
      output = `Allocated String "${text}" at ${hex}. Owner is \`${varName}\`.`;
    }
  } else if (verb === 'let') {
    const rest = cmd.slice(3).trim();
    const m = rest.match(/^([a-zA-Z_][a-zA-Z0-9_]*)(?::\s*([a-zA-Z0-9_<>]+))?\s*=\s*(.+)$/);
    if (!m) {
      fail('E0308', 'Syntax: `let x:i32 = 10` or `let s = String::from("abc")`');
    } else {
      const varName = m[1];
      const rhs = m[3].trim();
      const strMatch = rhs.match(/^String::from\(["'](.+)["']\)$/);
      if (strMatch) {
        return runRustLabCommand(state, `alloc ${varName} ${strMatch[1]}`);
      }
      const numVal = rhs.replace(/;$/, '');
      const prev = next.stackFrames.find((f) => f.name === varName);
      if (prev) prev.moved = true;
      next.stackFrames.push({
        name: varName,
        typeName: m[2] || 'i32',
        value: numVal,
        moved: false,
        scopeDepth: 1,
      });
      next.lastAction = `let ${varName}`;
      output = `Bound Copy value \`${varName}: ${m[2] || 'i32'} = ${numVal}\` on Stack.`;
    }
  } else if (verb === 'move' && parts.length >= 3) {
    const src = parts[1];
    const dst = parts[2];
    const srcFrame = [...next.stackFrames].reverse().find((f) => f.name === src);
    if (!srcFrame) {
      fail('E0425', `Cannot find value \`${src}\` in this scope.`);
    } else if (srcFrame.moved) {
      fail('E0382', `use of moved value: \`${src}\`. Ownership moved earlier.`);
    } else if (!srcFrame.heapId) {
      // Copy type
      next.stackFrames.push({
        name: dst,
        typeName: srcFrame.typeName,
        value: srcFrame.value,
        moved: false,
        scopeDepth: 1,
      });
      next.lastAction = `copy ${src}->${dst}`;
      output = `Type \`${srcFrame.typeName}\` implements Copy. \`${src}\` stays valid alongside \`${dst}\`.`;
    } else {
      const heap = next.heapBlocks.find((h) => h.id === srcFrame.heapId);
      if (heap && (heap.immutableBorrows.length > 0 || heap.mutableBorrow)) {
        fail('E0505', `cannot move out of \`${src}\` because it is borrowed.`);
      } else {
        srcFrame.moved = true;
        if (heap) heap.owner = dst;
        next.stackFrames.push({
          name: dst,
          typeName: srcFrame.typeName,
          value: srcFrame.value,
          moved: false,
          heapId: srcFrame.heapId,
          scopeDepth: 1,
        });
        next.lastAction = `move ${src}->${dst}`;
        output = `Moved Heap ${srcFrame.heapId} from \`${src}\` to \`${dst}\`. \`${src}\` is now invalid.`;
      }
    }
  } else if ((verb === 'use' || verb === 'println') && parts.length >= 2) {
    const target = parts[1].replace(/[{}!",]/g, '');
    const frame = [...next.stackFrames].reverse().find((f) => f.name === target);
    if (!frame) {
      fail('E0425', `Cannot find \`${target}\` in this scope.`);
    } else if (frame.moved) {
      fail('E0382', `borrow of moved value: \`${target}\`. Value moved earlier.`);
    } else {
      const heap = frame.heapId ? next.heapBlocks.find((h) => h.id === frame.heapId) : null;
      if (heap?.freed) {
        fail('E0382', `value \`${target}\` was dropped.`);
      } else {
        next.lastAction = `use ${target}`;
        output = heap
          ? `${target} = "${heap.label}" (Heap ${heap.id})`
          : `${target} = ${frame.value} (Stack ${frame.typeName})`;
      }
    }
  } else if (verb === 'clone' && parts.length >= 3) {
    const src = parts[1];
    const dst = parts[2];
    const srcFrame = [...next.stackFrames].reverse().find((f) => f.name === src);
    if (!srcFrame) {
      fail('E0425', `Cannot find \`${src}\` in scope.`);
    } else if (srcFrame.moved) {
      fail('E0382', `cannot clone moved value \`${src}\`.`);
    } else if (!srcFrame.heapId) {
      next.stackFrames.push({
        name: dst,
        typeName: srcFrame.typeName,
        value: srcFrame.value,
        moved: false,
        scopeDepth: 1,
      });
      next.lastAction = `clone ${src}`;
      output = `Copied \`${src}\` to \`${dst}\` on Stack.`;
    } else {
      const origHeap = next.heapBlocks.find((h) => h.id === srcFrame.heapId);
      const newHex = `0xA${next.heapBlocks.length + 1}`;
      next.heapBlocks.push({
        id: newHex,
        label: origHeap?.label ?? 'cloned',
        bytes: origHeap?.bytes ?? 8,
        capacity: origHeap?.capacity ?? 16,
        owner: dst,
        freed: false,
        immutableBorrows: [],
        mutableBorrow: null,
      });
      next.stackFrames.push({
        name: dst,
        typeName: 'String',
        value: `ptr->${newHex}`,
        moved: false,
        heapId: newHex,
        scopeDepth: 1,
      });
      next.lastAction = `clone ${src}->${dst}`;
      output = `Deep-cloned Heap ${srcFrame.heapId} into ${newHex} for \`${dst}\`. Both owners stay active.`;
    }
  } else if (verb === 'borrow') {
    const arg = parts.slice(1).join(' ').trim();
    const isMut = arg.startsWith('&mut');
    const target = arg.replace(/^&mut\s*|^&\s*/, '').trim() || 's1';
    const frame = [...next.stackFrames].reverse().find((f) => f.name === target);
    if (!frame || frame.moved) {
      fail('E0382', `cannot borrow \`${target}\`: value is moved or missing.`);
    } else {
      const heap = frame.heapId
        ? next.heapBlocks.find((h) => h.id === frame.heapId)
        : next.heapBlocks.find((h) => !h.freed);
      if (!heap || heap.freed) {
        fail('E0597', `\`${target}\` has no live Heap block to borrow.`);
      } else if (isMut) {
        if (heap.mutableBorrow) {
          fail('E0499', `cannot borrow \`${target}\` as mutable more than once at a time (${heap.mutableBorrow} active).`);
        } else if (heap.immutableBorrows.length > 0) {
          fail(
            'E0502',
            `cannot borrow \`${target}\` as mutable because it is also borrowed as immutable (${heap.immutableBorrows.join(', ')}).`,
          );
        } else {
          heap.mutableBorrow = `mut_${heap.owner}`;
          next.lastAction = `borrow &mut ${target}`;
          output = `Granted exclusive mutable borrow \`&mut ${target}\`. Shared readers blocked.`;
        }
      } else {
        if (heap.mutableBorrow) {
          fail(
            'E0502',
            `cannot borrow \`${target}\` as immutable because it is also borrowed as mutable (${heap.mutableBorrow}).`,
          );
        } else {
          const refId = `r${heap.immutableBorrows.length + 1}`;
          heap.immutableBorrows.push(refId);
          next.lastAction = `borrow &${target}`;
          output = `Granted shared reader \`${refId}: &${target}\` (${heap.immutableBorrows.length} active readers).`;
        }
      }
    }
  } else if (verb === 'release') {
    for (const h of next.heapBlocks) {
      h.immutableBorrows = [];
      h.mutableBorrow = null;
    }
    next.lastAction = 'release';
    output = 'Released all borrows via Non-Lexical Lifetimes (NLL). Owner unlocked.';
  } else if (verb === 'drop' && parts.length >= 2) {
    const target = parts[1];
    const frame = [...next.stackFrames].reverse().find((f) => f.name === target && !f.moved);
    if (!frame) {
      fail('E0382', `cannot drop \`${target}\`: already moved or dropped.`);
    } else {
      const heap = frame.heapId ? next.heapBlocks.find((h) => h.id === frame.heapId) : null;
      if (heap && (heap.immutableBorrows.length > 0 || heap.mutableBorrow)) {
        fail('E0505', `cannot move \`${target}\` into drop() while borrowed. Run \`release\` first.`);
      } else {
        frame.moved = true;
        if (heap) heap.freed = true;
        next.lastAction = `drop ${target}`;
        output = heap
          ? `Dropped \`${target}\`. Heap ${heap.id} freed automatically.`
          : `Dropped Stack binding \`${target}\`.`;
      }
    }
  } else if (verb === 'scope') {
    const sub = (parts[1] || 'shrink').toLowerCase();
    if (sub === 'shrink' || sub === 'dangling') {
      next.lifetimes.refTarget = 'inner';
      next.lifetimes.innerEnd = 6;
      next.lifetimes.danglingError = true;
      next.lastAction = 'scope shrink';
      fail(
        'E0597',
        `inner owner drops at line ${next.lifetimes.innerEnd}, before outer reference ends at line ${next.lifetimes.outerEnd}.`,
      );
    } else {
      next.lifetimes.refTarget = 'outer';
      next.lifetimes.innerEnd = 10;
      next.lifetimes.danglingError = false;
      next.lastAction = 'scope expand';
      output = `Both lifetimes cover lines 1..${next.lifetimes.outerEnd}. Reference is valid.`;
    }
  } else if (verb === 'pipe') {
    const sub = (parts[1] || 'run').toLowerCase();
    if (sub === 'toggle-err') {
      const hasErr = next.pipeline.items.some((i) => !i.ok);
      if (hasErr) {
        next.pipeline.items = next.pipeline.items.map((i) => ({ val: i.val, ok: true }));
        output = 'Cleared injected Err. Railway track stays on Ok.';
      } else {
        next.pipeline.items[1] = { val: 0, ok: false, err: 'ParseErr' };
        output = 'Injected Err("ParseErr") at item #2. Short-circuit active.';
      }
    } else if (sub === 'filter') {
      next.pipeline.filterEven = !next.pipeline.filterEven;
      output = `filter_even = ${next.pipeline.filterEven}`;
    } else if (sub === 'map' && parts[2]) {
      const k = Number(parts[2]);
      if (Number.isFinite(k) && k > 0 && k <= 100) {
        next.pipeline.multiplyBy = k;
      }
    }
    const results: string[] = [];
    for (const item of next.pipeline.items) {
      if (!item.ok) {
        results.push(`Err("${item.err ?? 'Fail'}") [SHORT-CIRCUIT]`);
        break;
      }
      if (!next.pipeline.filterEven || item.val % 2 === 0) {
        results.push(`Ok(${item.val * next.pipeline.multiplyBy})`);
      }
    }
    next.pipeline.lastResults = results;
    next.lastAction = `pipe ${sub}`;
    if (!output) {
      output = `Pipeline collected: [${results.join(', ')}]`;
    } else {
      output += `\nPipeline collected: [${results.join(', ')}]`;
    }
  } else if (verb === 'spawn' && parts[1]) {
    const tName = parts[1];
    next.runtime.tasks.push({
      id: `t${next.runtime.tasks.length + 1}`,
      name: tName,
      state: 'ready',
    });
    next.lastAction = `spawn ${tName}`;
    output = `Spawned Tokio task \`${tName}\` onto executor poll queue.`;
  } else if (verb === 'send' && parts[1]) {
    const msg = parts.slice(1).join(' ');
    if (next.runtime.channelQueue.length >= next.runtime.channelCap) {
      next.runtime.backpressure = true;
      next.lastAction = 'backpressure';
      fail(
        'CHANNEL_FULL',
        `Bounded mpsc::channel(${next.runtime.channelCap}) is full. Backpressure pauses sender until \`poll\`.`,
      );
    } else {
      next.runtime.channelQueue.push(msg);
      next.runtime.backpressure = false;
      next.lastAction = `send ${msg}`;
      output = `Queued "${msg}" (${next.runtime.channelQueue.length}/${next.runtime.channelCap}).`;
    }
  } else if (verb === 'poll') {
    const popped = next.runtime.channelQueue.shift();
    next.runtime.backpressure = false;
    const readyTask = next.runtime.tasks.find((t) => t.state === 'ready' || t.state === 'pending');
    if (readyTask) readyTask.state = 'done';
    next.lastAction = 'poll';
    output = popped
      ? `Polled task & drained "${popped}" from bounded channel.`
      : 'Executor polled pending futures. Channel queue empty.';
  } else if (verb === 'policy' && parts[1]) {
    const p = parts[1].toLowerCase();
    next.agentCore.policy = p === 'deny' ? 'Deny' : p === 'ask' ? 'Ask' : 'Allow';
    next.agentCore.effects = [`PolicyEvaluated(${next.agentCore.policy})`];
    next.lastAction = `policy ${next.agentCore.policy}`;
    output = `Policy lattice set to \`${next.agentCore.policy}\` (Allow < Ask < Deny).`;
  } else if (verb === 'step') {
    const evName = parts.slice(1).join(' ') || 'ApplyHashlineEdit';
    if (next.agentCore.policy === 'Deny') {
      next.agentCore.effects = ['BlockedByPolicy("Deny")'];
      fail('POLICY_DENY', `Policy lattice blocked \`${evName}\`. Pure Core emitted zero disk effects.`);
    } else {
      next.agentCore.turn += 1;
      next.agentCore.eventLog.push(`${evName}#${next.agentCore.turn}`);
      next.agentCore.merkleHash = shortMerkle(next.agentCore.eventLog.join('|'));
      next.agentCore.effects =
        next.agentCore.policy === 'Ask'
          ? [`RequestHitlApproval("${evName}")`]
          : [`CommitSnapshot(${next.agentCore.merkleHash})`, `RenderTuiDiff(turn=${next.agentCore.turn})`];
      next.lastAction = `step ${evName}`;
      output = `step(S, "${evName}") -> Merkle ${next.agentCore.merkleHash}, Effects: [${next.agentCore.effects.join(', ')}]`;
    }
  } else if (verb === 'rollback') {
    if (next.agentCore.eventLog.length > 1) {
      next.agentCore.eventLog.pop();
    }
    next.agentCore.merkleHash = shortMerkle(next.agentCore.eventLog.join('|'));
    next.agentCore.effects = [`MerkleRevert(${next.agentCore.merkleHash})`];
    next.lastAction = 'rollback';
    output = `Rolled back to Merkle snapshot ${next.agentCore.merkleHash}.`;
  } else if (verb === 'rustc') {
    const code = (parts[2] ?? parts[1] ?? 'E0382').toUpperCase();
    output = RUSTC_EXPLAINS[code] ?? `Run \`rustc --explain ${code}\` locally to inspect this diagnostic.`;
    next.lastAction = `rustc ${code}`;
  } else if (verb === 'cargo') {
    const pIdx = parts.indexOf('-p');
    const crateId = pIdx !== -1 ? parts[pIdx + 1] : state.chapterId;
    const meta = getChapterMeta(crateId === 'phu_luc_a' ? 'phu-luc-a' : crateId);
    if (meta) {
      next.lastAction = cmd;
      output = `Verified crate \`${meta.crateName ?? meta.id}\` (${meta.titleEn}).\nRun inside \`learn-rs/code\`: ${cmd}`;
    } else {
      output = `Cargo workspace member \`${crateId}\` ready. Execute inside \`learn-rs/code/\`: ${cmd}`;
      next.lastAction = cmd;
    }
  } else {
    fail('UNKNOWN_CMD', `Unknown lab command "${verb}". Type \`help\` for available commands.`);
  }

  next.history = [
    ...state.history.slice(-16),
    { command: cmd, output, error, errorCode },
  ];

  return { nextState: next, output, error, errorCode };
}
