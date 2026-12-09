import type { TeardownParams, TeardownStateEval } from '../types';

export interface CpuEvalState {
  layout: 'soa' | 'aos';
  stride: number;
  branchPattern: 'sorted' | 'random';
  simdWidth: number;
  l1HitPct: number;
  l3HitPct: number;
  effectiveLatencyNs: number;
  mispredictPct: number;
  ipc: number;
  gflops: number;
  cacheLinesHit: number;
  cacheLinesTotal: number;
}

export function evaluateCpuModel(params: TeardownParams): TeardownStateEval<CpuEvalState> {
  const layout = params.layout === 'aos' ? 'aos' : 'soa';
  const rawStride = Number(params.stride ?? 1);
  const stride = Number.isFinite(rawStride) && rawStride >= 1 ? Math.min(32, rawStride) : 1;
  const branchPattern = params.branchPattern === 'random' ? 'random' : 'sorted';
  const rawSimd = Number(params.simdWidth ?? 8);
  const simdWidth = rawSimd === 1 || rawSimd === 4 || rawSimd === 8 ? rawSimd : 8;

  // Spatial locality: 64B cache line holds 16 floats cleanly when stride=1 + SoA
  const stridePenalty = stride === 1 ? 0 : stride === 4 ? 38 : 74;
  const layoutPenalty = layout === 'soa' ? 0 : 18;
  const l1HitPct = Math.max(8, Math.min(99, 98 - stridePenalty - layoutPenalty));
  const l3HitPct = Math.max(25, Math.min(99, l1HitPct + 14));

  // Weighted average memory latency: L1 (1.2ns), L3 (14ns), DRAM (78ns)
  const missL1 = (100 - l1HitPct) / 100;
  const missL3 = (100 - l3HitPct) / 100;
  const effectiveLatencyNs = Number(
    ((l1HitPct / 100) * 1.2 + Math.max(0, missL1 - missL3) * 14 + missL3 * 78).toFixed(1),
  );

  // Branch predictor accuracy: sorted ~1.5% miss, random ~48% miss (15-cycle flush)
  const mispredictPct = branchPattern === 'random' ? 48 : 1.5;
  const branchPenaltyFactor = branchPattern === 'random' ? 0.42 : 0.97;
  const memStallFactor = Math.min(1, 2.8 / Math.max(1.2, effectiveLatencyNs * 0.36));

  const ipc = Number((3.6 * branchPenaltyFactor * memStallFactor).toFixed(2));
  const gflops = Number((ipc * simdWidth * 2.4).toFixed(1));

  const cacheLinesTotal = 16;
  const cacheLinesHit = Math.max(1, Math.round((l1HitPct / 100) * cacheLinesTotal));

  const memTone = l1HitPct >= 80 ? 'good' : l1HitPct >= 45 ? 'accent' : 'danger';
  const branchTone = mispredictPct <= 5 ? 'good' : 'danger';

  const verdict =
    mispredictPct > 20
      ? {
          tone: 'danger' as const,
          title: {
            vi: 'Nghẽn cổ chai: Xóa Pipeline vì đoán sai nhánh (48%)',
            en: 'Bottleneck: Pipeline Flushes from Random Branches (48%)',
          },
          detail: {
            vi: 'Mỗi lần đoán sai hủy ~15 chu kỳ nạp lệnh. Sắp xếp dữ liệu hoặc dùng chọn không nhánh (`CMOV`) trước.',
            en: 'Each mispredict flushes ~15 pipeline cycles. Sort input or switch to branchless select.',
          },
        }
      : l1HitPct < 45
        ? {
            tone: 'danger' as const,
            title: {
              vi: 'Nghẽn cổ chai: Cache Miss nặng kéo độ trễ lên DRAM',
              en: 'Bottleneck: Heavy L1 Cache Misses Stalling on DRAM',
            },
            detail: {
              vi: 'Đổi từ AoS / Stride lớn sang SoA liên tiếp để nạp đủ 64B mỗi cache line.',
              en: 'Switch from interleaved AoS / high stride to contiguous SoA to saturate every 64B cache line.',
            },
          }
        : {
            tone: 'good' as const,
            title: {
              vi: 'Tối ưu Phần cứng: L1 Cache Hit cao & SIMD chạy hết làn',
              en: 'Hardware Optimal: High L1 Cache Hit & Saturated SIMD Lanes',
            },
            detail: {
              vi: 'Dữ liệu SoA liên tiếp + rẽ nhánh ổn định giúp CPU đạt thông lượng tối đa.',
              en: 'Contiguous SoA layout + predictable branches keep pipeline and SIMD units fed.',
            },
          };

  return {
    metrics: [
      {
        id: 'l1-hit',
        label: { vi: 'L1 Cache Hit (64B line)', en: 'L1 Cache Hit (64B line)' },
        value: `${l1HitPct}%`,
        tone: memTone,
        barPct: l1HitPct,
      },
      {
        id: 'latency',
        label: { vi: 'Độ trễ nhớ hiệu dụng', en: 'Effective Mem Latency' },
        value: `${effectiveLatencyNs}`,
        unit: 'ns',
        tone: memTone,
        barPct: Math.min(100, Math.round((effectiveLatencyNs / 60) * 100)),
      },
      {
        id: 'mispredict',
        label: { vi: 'Sai dự đoán rẽ nhánh', en: 'Branch Mispredict Rate' },
        value: `${mispredictPct}%`,
        tone: branchTone,
        barPct: Math.round(mispredictPct),
      },
      {
        id: 'gflops',
        label: { vi: 'Thông lượng (IPC × SIMD)', en: 'Throughput (IPC × SIMD)' },
        value: `${gflops}`,
        unit: `GFLOP/s (${ipc} IPC)`,
        tone: gflops >= 35 ? 'good' : gflops >= 12 ? 'accent' : 'danger',
        barPct: Math.min(100, Math.round((gflops / 70) * 100)),
      },
    ],
    verdict,
    state: {
      layout,
      stride,
      branchPattern,
      simdWidth,
      l1HitPct,
      l3HitPct,
      effectiveLatencyNs,
      mispredictPct,
      ipc,
      gflops,
      cacheLinesHit,
      cacheLinesTotal,
    },
  };
}
