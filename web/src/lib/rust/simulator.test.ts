import { describe, expect, it } from 'vitest';
import { createLabScenario, runRustLabCommand } from './simulator';

describe('Offline Rust Lab simulator', () => {
  it('simulates Stack/Heap move semantics, triggers E0382 on use-after-move, and clones independently', () => {
    const init = createLabScenario('ownership-move', 'ch06');
    const moved = runRustLabCommand(init, 'move s1 s2');
    expect(moved.error).toBeNull();
    const s1Moved = moved.nextState.stackFrames.find((f) => f.name === 's1');
    const s2Active = moved.nextState.stackFrames.find((f) => f.name === 's2');
    expect(s1Moved?.moved).toBe(true);
    expect(s2Active?.moved).toBe(false);
    expect(moved.nextState.heapBlocks[0].owner).toBe('s2');

    const usedMoved = runRustLabCommand(moved.nextState, 'use s1');
    expect(usedMoved.errorCode).toBe('E0382');
    expect(usedMoved.nextState.lastErrorCode).toBe('E0382');

    const cloned = runRustLabCommand(moved.nextState, 'clone s2 s3');
    expect(cloned.error).toBeNull();
    expect(cloned.nextState.heapBlocks).toHaveLength(2);
    expect(cloned.nextState.stackFrames.find((f) => f.name === 's2')?.moved).toBe(false);
    expect(cloned.nextState.stackFrames.find((f) => f.name === 's3')?.moved).toBe(false);
  });

  it('enforces Borrow Checker aliasing XOR mutability (E0502, E0499) and NLL release', () => {
    const init = createLabScenario('borrow-checker', 'ch07');
    // Scenario starts with shared borrow r1 on s1
    const r2 = runRustLabCommand(init, 'borrow &s1');
    expect(r2.error).toBeNull();
    expect(r2.nextState.heapBlocks[0].immutableBorrows).toEqual(['r1', 'r2']);

    const conflict = runRustLabCommand(r2.nextState, 'borrow &mut s1');
    expect(conflict.errorCode).toBe('E0502');

    const released = runRustLabCommand(r2.nextState, 'release');
    expect(released.error).toBeNull();
    expect(released.nextState.heapBlocks[0].immutableBorrows).toEqual([]);

    const mut1 = runRustLabCommand(released.nextState, 'borrow &mut s1');
    expect(mut1.error).toBeNull();
    expect(mut1.nextState.heapBlocks[0].mutableBorrow).toBe('mut_s1');

    const mut2 = runRustLabCommand(mut1.nextState, 'borrow &mut s1');
    expect(mut2.errorCode).toBe('E0499');
  });

  it('detects dangling reference lifetime E0597 on scope shrink and clears on expand', () => {
    const init = createLabScenario('lifetimes-nll', 'ch08');
    const shrunk = runRustLabCommand(init, 'scope shrink');
    expect(shrunk.errorCode).toBe('E0597');
    expect(shrunk.nextState.lifetimes.danglingError).toBe(true);

    const expanded = runRustLabCommand(shrunk.nextState, 'scope expand');
    expect(expanded.error).toBeNull();
    expect(expanded.nextState.lifetimes.danglingError).toBe(false);
  });

  it('models lazy Iterator + Result short-circuiting on pipe toggle-err', () => {
    const init = createLabScenario('iterator-fp', 'ch15');
    const piped = runRustLabCommand(init, 'pipe toggle-err');
    expect(piped.error).toBeNull();
    expect(piped.output).toContain('Short-circuit');
    expect(piped.nextState.pipeline.lastResults.join(' ')).toContain('Err("ParseErr")');
  });

  it('models bounded Tokio mpsc channel backpressure and polling drain', () => {
    const init = createLabScenario('async-actor-system', 'ch49');
    const s2 = runRustLabCommand(init, 'send msg#2');
    const s3 = runRustLabCommand(s2.nextState, 'send msg#3');
    expect(s3.error).toBeNull();
    expect(s3.nextState.runtime.channelQueue).toHaveLength(3);

    const full = runRustLabCommand(s3.nextState, 'send msg#4');
    expect(full.errorCode).toBe('CHANNEL_FULL');
    expect(full.nextState.runtime.backpressure).toBe(true);

    const drained = runRustLabCommand(full.nextState, 'poll');
    expect(drained.error).toBeNull();
    expect(drained.nextState.runtime.backpressure).toBe(false);
    expect(drained.nextState.runtime.channelQueue).toHaveLength(2);
  });

  it('gates Agent Pure Core steps via Policy lattice and supports Merkle rollback', () => {
    const init = createLabScenario('agent-pure-core', 'ch120');
    const deny = runRustLabCommand(init, 'policy deny');
    expect(deny.nextState.agentCore.policy).toBe('Deny');

    const blocked = runRustLabCommand(deny.nextState, 'step run_shell');
    expect(blocked.errorCode).toBe('POLICY_DENY');
    expect(blocked.nextState.agentCore.turn).toBe(1);

    const allow = runRustLabCommand(blocked.nextState, 'policy allow');
    const stepped = runRustLabCommand(allow.nextState, 'step ApplyPatch');
    expect(stepped.error).toBeNull();
    expect(stepped.nextState.agentCore.turn).toBe(2);
    expect(stepped.nextState.agentCore.eventLog).toHaveLength(2);

    const reverted = runRustLabCommand(stepped.nextState, 'rollback');
    expect(reverted.error).toBeNull();
    expect(reverted.nextState.agentCore.eventLog).toHaveLength(1);
    expect(reverted.nextState.agentCore.merkleHash).toBe(init.agentCore.merkleHash);
  });

  it('explains rustc codes and verifies workspace crate commands', () => {
    const init = createLabScenario('ownership-move', 'ch06');
    const explain = runRustLabCommand(init, 'rustc --explain E0382');
    expect(explain.error).toBeNull();
    expect(explain.output).toContain('E0382');

    const cargo = runRustLabCommand(init, 'cargo run -p ch06');
    expect(cargo.error).toBeNull();
    expect(cargo.output).toContain('ch06');
  });
});
