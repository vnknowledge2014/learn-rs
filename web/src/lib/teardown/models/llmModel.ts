import type { TeardownParams, TeardownStateEval } from '../types';

export interface LlmEvalState {
  allocator: 'contiguous' | 'paged';
  kvMode: 'mha' | 'gqa' | 'mla';
  batchSize: number;
  prefixSharePct: number;
  activeKvGb: number;
  wastedVramGb: number;
  wastePct: number;
  totalUsedGb: number;
  tokPerSec: number;
}

export function evaluateLlmModel(params: TeardownParams): TeardownStateEval<LlmEvalState> {
  const allocator = params.allocator === 'contiguous' ? 'contiguous' : 'paged';
  const kvMode = params.kvMode === 'mha' ? 'mha' : params.kvMode === 'gqa' ? 'gqa' : 'mla';
  const batchSize = Math.max(2, Math.min(16, Number(params.batchSize ?? 8)));
  const prefixSharePct = Math.max(0, Math.min(75, Number(params.prefixSharePct ?? 50)));

  const kvFactor = kvMode === 'mha' ? 1.0 : kvMode === 'gqa' ? 0.35 : 0.14;
  const rawKvPerReqGb = 1.65 * kvFactor;
  const rawActiveGb = batchSize * rawKvPerReqGb;

  const shareReduction = allocator === 'paged' ? (prefixSharePct / 100) * 0.55 : 0;
  const activeKvGb = Number((rawActiveGb * (1 - shareReduction)).toFixed(2));
  const wastePct = allocator === 'contiguous' ? 58 : 3;
  const wastedVramGb = Number(
    (allocator === 'contiguous' ? activeKvGb * 1.38 : activeKvGb * 0.03).toFixed(2),
  );
  const totalUsedGb = Number((activeKvGb + wastedVramGb).toFixed(2));

  const throughputMult = (kvMode === 'mla' ? 2.4 : kvMode === 'gqa' ? 1.6 : 1.0) * (allocator === 'paged' ? 1.75 : 0.72);
  const tokPerSec = Math.round(batchSize * 19 * throughputMult);

  const tone = allocator === 'paged' ? (kvMode === 'mla' ? 'good' : 'accent') : 'danger';

  const verdict =
    allocator === 'contiguous'
      ? {
          tone: 'danger' as const,
          title: {
            vi: `Phân mảnh VRAM nghiêm trọng (${wastePct}% lãng phí ở khối liên tiếp)`,
            en: `Severe VRAM Fragmentation (${wastePct}% Contiguous Waste)`,
          },
          detail: {
            vi: 'Cấp phát trước đủ max_seq_len chôn chết >58% VRAM đỏ không thể chia sẻ prefix. Chuyển sang PagedAttention + RadixAttention.',
            en: 'Pre-reserving max sequence chunks wastes >58% VRAM in dead fragmentation blocks. Switch to PagedAttention.',
          },
        }
      : kvMode === 'mha'
        ? {
            tone: 'accent' as const,
            title: {
              vi: 'PagedAttention loại phân mảnh — MHA vẫn tốn băng thông K/V',
              en: 'PagedAttention Eliminates Waste — Upgrade MHA to GQA/MLA',
            },
            detail: {
              vi: 'Chuyển sang GQA hoặc DeepSeek MLA để nén vector Key/Value trước khi nạp vào các trang vật lý.',
              en: 'Combine PagedAttention with GQA or DeepSeek MLA latent compression for higher batch concurrency.',
            },
          }
        : {
            tone: 'good' as const,
            title: {
              vi: `Tối ưu Serving: ${kvMode.toUpperCase()} + Paged + Radix Prefix (${prefixSharePct}% shared)`,
              en: `Serving Optimal: ${kvMode.toUpperCase()} + Paged + Radix (${prefixSharePct}% shared)`,
            },
            detail: {
              vi: 'Khối prefix màu hổ phách được nhiều phiên dùng chung O(1) kết hợp phân mảnh < 4%, tăng mạnh tokens/s.',
              en: 'Amber prefix blocks deduplicate across requests with <4% internal waste, maximizing token throughput.',
            },
          };

  return {
    metrics: [
      {
        id: 'kv-active',
        label: { vi: 'VRAM KV-Cache hữu ích', en: 'Useful KV-Cache VRAM' },
        value: `${activeKvGb}`,
        unit: `GB (${kvMode.toUpperCase()})`,
        tone: activeKvGb <= 6 ? 'good' : 'accent',
        barPct: Math.min(100, Math.round((activeKvGb / 24) * 100)),
      },
      {
        id: 'kv-waste',
        label: { vi: 'Lãng phí phân mảnh VRAM', en: 'Fragmentation Waste' },
        value: `${wastePct}%`,
        unit: `(${wastedVramGb} GB dead)`,
        tone: allocator === 'paged' ? 'good' : 'danger',
        barPct: wastePct,
      },
      {
        id: 'kv-total',
        label: { vi: 'Tổng VRAM tiêu thụ', en: 'Total VRAM Footprint' },
        value: `${totalUsedGb}`,
        unit: '/ 24 GB',
        tone: totalUsedGb > 20 ? 'danger' : tone,
        barPct: Math.min(100, Math.round((totalUsedGb / 24) * 100)),
      },
      {
        id: 'tok-s',
        label: { vi: 'Thông lượng suy luận', en: 'Decode Throughput' },
        value: `${tokPerSec}`,
        unit: 'tok/s',
        tone: tokPerSec >= 350 ? 'good' : tokPerSec >= 180 ? 'accent' : 'danger',
        barPct: Math.min(100, Math.round((tokPerSec / 650) * 100)),
      },
    ],
    verdict,
    state: {
      allocator,
      kvMode,
      batchSize,
      prefixSharePct,
      activeKvGb,
      wastedVramGb,
      wastePct,
      totalUsedGb,
      tokPerSec,
    },
  };
}
