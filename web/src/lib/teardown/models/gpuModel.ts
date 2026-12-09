import type { TeardownParams, TeardownStateEval } from '../types';

export interface GpuEvalState {
  stride: number;
  divergent: boolean;
  coalesced: boolean;
  bankByThread: number[];
  bankCounts: number[];
  bankConflictWays: number;
  warpEfficiencyPct: number;
  globalTxCount: number;
  effectiveBwGbs: number;
}

export function evaluateGpuModel(params: TeardownParams): TeardownStateEval<GpuEvalState> {
  const rawStride = Number(params.stride ?? 1);
  const stride = Number.isFinite(rawStride) && rawStride >= 1 ? Math.min(32, rawStride) : 1;
  const divergent = Boolean(params.divergent);
  const coalesced = params.coalesced !== false;

  // Exact hardware formula for 32-thread CUDA/WGSL Warp over 32 Shared Memory banks
  const bankByThread: number[] = [];
  const bankCounts = new Array<number>(32).fill(0);
  for (let t = 0; t < 32; t++) {
    const bank = (t * stride) % 32;
    bankByThread.push(bank);
    bankCounts[bank] += 1;
  }

  let bankConflictWays = 1;
  for (let b = 0; b < 32; b++) {
    if (bankCounts[b] > bankConflictWays) {
      bankConflictWays = bankCounts[b];
    }
  }

  const warpEfficiencyPct = divergent ? 50 : 100;
  const globalTxCount = coalesced ? 1 : 16;

  // Ideal H100/RTX-class shared bandwidth normalized by serialization + divergence + global penalty
  const baseBw = 960;
  const sharedFactor = 1 / bankConflictWays;
  const divFactor = divergent ? 0.52 : 1.0;
  const globFactor = coalesced ? 1.0 : 0.34;
  const effectiveBwGbs = Math.max(8, Math.round(baseBw * sharedFactor * divFactor * globFactor));

  const conflictTone = bankConflictWays === 1 ? 'good' : bankConflictWays <= 4 ? 'accent' : 'danger';
  const verdict =
    bankConflictWays >= 8
      ? {
          tone: 'danger' as const,
          title: {
            vi: `Xung đột Shared Bank ${bankConflictWays}-way (${bankConflictWays} nhịp nối tiếp)`,
            en: `${bankConflictWays}-Way Bank Conflict (${bankConflictWays} Serialized Cycles)`,
          },
          detail: {
            vi: 'Nhiều luồng đọc cùng một bank nên phần cứng phải xếp hàng tuần tự. Thêm +1 padding vào hàng ma trận để đưa Stride lẻ về 1-way.',
            en: 'Threads collide on the same bank, forcing serialized replay. Pad shared array rows by +1 element to restore 1-way parallel access.',
          },
        }
      : divergent
        ? {
            tone: 'danger' as const,
            title: {
              vi: 'Warp Divergence: Mất 50% hiệu suất SIMT',
              en: 'Warp Divergence: 50% SIMT Lane Utilization Lost',
            },
            detail: {
              vi: 'Nhánh `if/else` phân đôi Warp khiến SM phải chạy 2 lượt nối tiếp trong khi tắt mask nửa số luồng.',
              en: 'Branching inside a warp forces two serialized passes with half the lanes masked off.',
            },
          }
        : !coalesced
          ? {
              tone: 'accent' as const,
              title: {
                vi: 'Truy cập HBM chưa gộp (Uncoalesced: 16 giao dịch)',
                en: 'Uncoalesced Global Memory (16 Wasted Transactions)',
              },
              detail: {
                vi: 'Dùng `threadIdx.x` liên tiếp theo địa chỉ ô nhớ để GPU gộp gọn thành 1 giao dịch 128B.',
                en: 'Index contiguous global addresses by `threadIdx.x` to coalesce into a single 128B burst.',
              },
            }
          : {
              tone: 'good' as const,
              title: {
                vi: 'Lockstep 1-Way hoàn hảo: 32 Bank phục vụ trong 1 chu kỳ',
                en: 'Optimal 1-Way Lockstep: 32 Banks Served in 1 Cycle',
              },
              detail: {
                vi: 'Không xung đột bank, không phân kỳ nhánh và gộp giao dịch HBM tối đa.',
                en: 'Zero shared bank conflicts, full warp occupancy, and coalesced global bursts.',
              },
            };

  return {
    metrics: [
      {
        id: 'bank-conflict',
        label: { vi: 'Xung đột Shared Bank', en: 'Shared Bank Replay' },
        value: `${bankConflictWays}-way`,
        unit: bankConflictWays === 1 ? '(1 cycle)' : `(${bankConflictWays}x stall)`,
        tone: conflictTone,
        barPct: Math.min(100, Math.round((bankConflictWays / 32) * 100)),
      },
      {
        id: 'warp-eff',
        label: { vi: 'Hiệu suất luồng Warp', en: 'Active SIMT Warp' },
        value: `${warpEfficiencyPct}%`,
        unit: divergent ? '(16/32 lanes)' : '(32/32 lanes)',
        tone: divergent ? 'danger' : 'good',
        barPct: warpEfficiencyPct,
      },
      {
        id: 'global-tx',
        label: { vi: 'Giao dịch Global HBM', en: 'Global HBM Transactions' },
        value: `${globalTxCount}`,
        unit: coalesced ? 'burst (128B)' : 'tx / warp',
        tone: coalesced ? 'good' : 'danger',
        barPct: coalesced ? 8 : 85,
      },
      {
        id: 'bw',
        label: { vi: 'Băng thông SM hiệu dụng', en: 'Effective SM Bandwidth' },
        value: `${effectiveBwGbs}`,
        unit: 'GB/s',
        tone: effectiveBwGbs >= 650 ? 'good' : effectiveBwGbs >= 220 ? 'accent' : 'danger',
        barPct: Math.min(100, Math.round((effectiveBwGbs / 960) * 100)),
      },
    ],
    verdict,
    state: {
      stride,
      divergent,
      coalesced,
      bankByThread,
      bankCounts,
      bankConflictWays,
      warpEfficiencyPct,
      globalTxCount,
      effectiveBwGbs,
    },
  };
}
