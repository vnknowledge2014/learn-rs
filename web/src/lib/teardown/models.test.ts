import { describe, expect, it } from 'vitest';
import { CHAPTER_INDEX } from '../curriculum/meta';
import { ISO_TOURS } from '../diagrams/tours';
import { evaluateCpuModel } from './models/cpuModel';
import { evaluateDbModel } from './models/dbModel';
import { evaluateGpuModel } from './models/gpuModel';
import { evaluateHwModel } from './models/hwModel';
import { evaluateLlmModel } from './models/llmModel';
import { evaluateMemSecModel } from './models/memSecModel';
import {
  getDefaultParamsForChapter,
  getReadyTeardownForChapter,
  getReadyTeardowns,
  getTeardownForChapter,
  TEARDOWN_LIST,
} from './registry';

describe('Tier B Auto-Tours & All 6 Tier A 3D Teardown math models', () => {
  it('defines deterministic bilingual Auto-Tour sequences starting cleanly for all 7 Isometric labs', () => {
    const kinds = Object.keys(ISO_TOURS);
    expect(kinds).toHaveLength(7);
    for (const kind of kinds) {
      const beats = ISO_TOURS[kind as keyof typeof ISO_TOURS];
      expect(beats.length).toBeGreaterThanOrEqual(3);
      expect(beats[0].cmd).toBe('reset');
      for (const b of beats) {
        expect(b.caption.vi.length).toBeGreaterThan(10);
        expect(b.caption.en.length).toBeGreaterThan(10);
      }
    }
  });

  it('selectively maps ONLY the 14 Tier A chapters across 6 ready Teardowns and excludes others', () => {
    expect(TEARDOWN_LIST).toHaveLength(6);
    expect(getReadyTeardowns()).toHaveLength(6);
    expect(getReadyTeardownForChapter('ch01')?.id).toBe('cpu-cache-pipeline');
    expect(getReadyTeardownForChapter('ch80')?.id).toBe('cpu-cache-pipeline');
    expect(getReadyTeardownForChapter('ch81')?.id).toBe('gpu-sm-banks');
    expect(getReadyTeardownForChapter('ch32')?.id).toBe('db-storage-engine');
    expect(getReadyTeardownForChapter('ch66')?.id).toBe('mcu-fpga-slice');
    expect(getReadyTeardownForChapter('ch67')?.id).toBe('mcu-fpga-slice');
    expect(getReadyTeardownForChapter('ch94')?.id).toBe('llm-paged-attention');
    expect(getReadyTeardownForChapter('ch38')?.id).toBe('memory-rop-tower');

    for (const nonTierA of ['ch06', 'ch18', 'ch22', 'ch43', 'ch111', 'phu-luc-a']) {
      expect(getTeardownForChapter(nonTierA)).toBeNull();
      expect(getReadyTeardownForChapter(nonTierA)).toBeNull();
    }

    const mappedCount = CHAPTER_INDEX.filter((c) => getReadyTeardownForChapter(c.id) !== null).length;
    expect(mappedCount).toBe(14);
  });

  it('evaluates CPU Cache & Pipeline math accurately across SoA/AoS, Stride, and Branch patterns', () => {
    const ch01Meta = getTeardownForChapter('ch01')!;
    const ch80Meta = getTeardownForChapter('ch80')!;
    expect(getDefaultParamsForChapter(ch01Meta, 'ch01').simdWidth).toBe(1);
    expect(getDefaultParamsForChapter(ch80Meta, 'ch80').simdWidth).toBe(8);

    const opt = evaluateCpuModel({ layout: 'soa', stride: 1, branchPattern: 'sorted', simdWidth: 8 });
    const miss = evaluateCpuModel({ layout: 'aos', stride: 16, branchPattern: 'sorted', simdWidth: 8 });
    const randomBr = evaluateCpuModel({ layout: 'soa', stride: 1, branchPattern: 'random', simdWidth: 8 });

    expect(opt.state.l1HitPct).toBeGreaterThan(90);
    expect(opt.verdict.tone).toBe('good');
    expect(miss.state.l1HitPct).toBeLessThan(20);
    expect(miss.state.effectiveLatencyNs).toBeGreaterThan(opt.state.effectiveLatencyNs);
    expect(randomBr.state.mispredictPct).toBe(48);
    expect(randomBr.state.gflops).toBeLessThan(opt.state.gflops);
    expect(randomBr.verdict.tone).toBe('danger');
  });

  it('evaluates GPU SM 32-Bank Shared Memory conflicts & Warp Divergence deterministically', () => {
    const clean = evaluateGpuModel({ stride: 1, divergent: false, coalesced: true });
    expect(clean.state.bankConflictWays).toBe(1);
    expect(clean.state.warpEfficiencyPct).toBe(100);
    expect(clean.verdict.tone).toBe('good');

    const conflict32 = evaluateGpuModel({ stride: 32, divergent: false, coalesced: true });
    expect(conflict32.state.bankConflictWays).toBe(32);
    expect(conflict32.state.bankCounts[0]).toBe(32);
    expect(conflict32.verdict.tone).toBe('danger');

    const div = evaluateGpuModel({ stride: 1, divergent: true, coalesced: false });
    expect(div.state.warpEfficiencyPct).toBe(50);
    expect(div.state.globalTxCount).toBe(16);
  });

  it('evaluates Database 4KB Slotted-Page bytes, tombstones, WAL fsync, and LSM compaction', () => {
    const balanced = evaluateDbModel({ tuples: 14, deletedCount: 1, compacted: false, walSynced: true });
    expect(balanced.state.headerBytes).toBe(24);
    expect(balanced.state.slotArrayBytes + balanced.state.tupleHeapBytes + balanced.state.freeGapBytes + 24).toBe(4096);
    expect(balanced.verdict.tone).toBe('good');

    const fragmented = evaluateDbModel({ tuples: 20, deletedCount: 8, compacted: false, walSynced: true });
    expect(fragmented.state.deadWastePct).toBe(40);

    const compacted = evaluateDbModel({ tuples: 20, deletedCount: 8, compacted: true, walSynced: true });
    expect(compacted.state.deadWastePct).toBe(0);
    expect(compacted.state.freeGapBytes).toBeGreaterThan(fragmented.state.freeGapBytes);
    expect(compacted.state.waf).toBeLessThan(fragmented.state.waf);

    const noWal = evaluateDbModel({ tuples: 14, deletedCount: 0, compacted: true, walSynced: false });
    expect(noWal.verdict.tone).toBe('danger');
  });

  it('evaluates MCU 32KB SRAM overflow & DMA vs FPGA LUT timing slack accurately', () => {
    const mcuMeta = getTeardownForChapter('ch66')!;
    expect(getDefaultParamsForChapter(mcuMeta, 'ch66').hwMode).toBe('mcu');
    expect(getDefaultParamsForChapter(mcuMeta, 'ch67').hwMode).toBe('fpga');

    const overflow = evaluateHwModel({ hwMode: 'mcu', stackKb: 22, staticKb: 14, dmaEnabled: true });
    expect(overflow.state.sramOverflow).toBe(true);
    expect(overflow.verdict.tone).toBe('danger');

    const fpgaPass = evaluateHwModel({ hwMode: 'fpga', clkMhz: 100, lutDepth: 3 });
    expect(fpgaPass.state.timingPass).toBe(true);
    expect(fpgaPass.verdict.tone).toBe('good');

    const fpgaFail = evaluateHwModel({ hwMode: 'fpga', clkMhz: 250, lutDepth: 6 });
    expect(fpgaFail.state.timingPass).toBe(false);
    expect(fpgaFail.state.timingSlackNs).toBeLessThan(0);
    expect(fpgaFail.verdict.tone).toBe('danger');
  });

  it('evaluates LLM Contiguous fragmentation vs PagedAttention + Radix + DeepSeek MLA savings', () => {
    const contig = evaluateLlmModel({ allocator: 'contiguous', kvMode: 'mha', batchSize: 8, prefixSharePct: 0 });
    expect(contig.state.wastePct).toBe(58);
    expect(contig.verdict.tone).toBe('danger');

    const pagedMla = evaluateLlmModel({ allocator: 'paged', kvMode: 'mla', batchSize: 16, prefixSharePct: 75 });
    expect(pagedMla.state.wastePct).toBe(3);
    expect(pagedMla.state.tokPerSec).toBeGreaterThan(contig.state.tokPerSec);
    expect(pagedMla.verdict.tone).toBe('good');
  });

  it('evaluates Process Stack Frame overflow, Canary, NX/DEP, and Rust Bounds Check verdicts', () => {
    const safe = evaluateMemSecModel({ payloadBytes: 24, rustBoundsCheck: false, stackCanary: true, nxEnabled: true });
    expect(safe.state.verdictCode).toBe('SAFE');

    const canary = evaluateMemSecModel({ payloadBytes: 44, rustBoundsCheck: false, stackCanary: true, nxEnabled: true });
    expect(canary.state.verdictCode).toBe('CANARY_TRIPPED');
    expect(canary.state.canaryCorrupted).toBe(true);

    const hijacked = evaluateMemSecModel({ payloadBytes: 56, rustBoundsCheck: false, stackCanary: false, nxEnabled: false });
    expect(hijacked.state.verdictCode).toBe('RIP_HIJACKED_ROP');
    expect(hijacked.verdict.tone).toBe('danger');

    const rustSafe = evaluateMemSecModel({ payloadBytes: 56, rustBoundsCheck: true, stackCanary: false, nxEnabled: false });
    expect(rustSafe.state.verdictCode).toBe('RUST_BOUNDS_PANIC');
    expect(rustSafe.state.ripCorrupted).toBe(false);
    expect(rustSafe.verdict.tone).toBe('good');
  });
});
