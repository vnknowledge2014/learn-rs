import type { TeardownParams, TeardownStateEval } from '../types';

export interface DbEvalState {
  tuples: number;
  deletedCount: number;
  compacted: boolean;
  walSynced: boolean;
  headerBytes: number;
  slotArrayBytes: number;
  tupleHeapBytes: number;
  freeGapBytes: number;
  deadWastePct: number;
  waf: number;
}

export function evaluateDbModel(params: TeardownParams): TeardownStateEval<DbEvalState> {
  const tuples = Math.max(4, Math.min(24, Number(params.tuples ?? 14)));
  const deletedCount = Math.min(tuples - 1, Math.max(0, Number(params.deletedCount ?? 2)));
  const compacted = Boolean(params.compacted);
  const walSynced = params.walSynced !== false;

  const activeDeletes = compacted ? 0 : deletedCount;
  const headerBytes = 24;
  const liveTuples = Math.max(1, tuples - (compacted ? deletedCount : 0));
  const slotArrayBytes = (compacted ? liveTuples : tuples) * 4;
  const avgTupleBytes = 128;
  const tupleHeapBytes = (compacted ? liveTuples : tuples) * avgTupleBytes;
  const freeGapBytes = Math.max(0, 4096 - headerBytes - slotArrayBytes - tupleHeapBytes);

  const deadWastePct = Math.round((activeDeletes / Math.max(1, tuples)) * 100);
  const waf = compacted ? Number((1.4 + activeDeletes * 0.05).toFixed(1)) : Number((3.2 + activeDeletes * 0.35).toFixed(1));

  const pageUsedPct = Math.min(100, Math.round(((4096 - freeGapBytes) / 4096) * 100));
  const gapTone = freeGapBytes < 420 ? 'danger' : freeGapBytes < 1024 ? 'accent' : 'good';

  const verdict =
    !walSynced
      ? {
          tone: 'danger' as const,
          title: {
            vi: 'Cảnh báo Độ bền: Tắt WAL fsync có thể mất giao dịch mới',
            en: 'Durability Risk: Disabling WAL fsync Risks Crash Loss',
          },
          detail: {
            vi: 'Page sửa trong Buffer Pool chưa kịp ghi tuần tự xuống WAL. Bật WAL fsync để đảm bảo chữ D trong ACID.',
            en: 'Dirty Buffer Pool frames are unlogged on crash. Enable WAL fsync to uphold ACID durability.',
          },
        }
      : deadWastePct >= 25
        ? {
            tone: 'accent' as const,
            title: {
              vi: `Phân mảnh nội trang cao (${deadWastePct}% Tombstone chết)`,
              en: `High Fragmentation (${deadWastePct}% Dead Tombstones)`,
            },
            detail: {
              vi: 'Nhiều bản ghi đã xóa vẫn chiếm slot và không gian trên trang 4KB + tầng L0 LSM. Chạy Compaction để thu hồi.',
              en: 'Deleted records still pin slot offsets and L0 space. Run Compaction to reclaim free bytes.',
            },
          }
        : {
            tone: 'good' as const,
            title: {
              vi: 'Slotted-Page cân bằng · WAL bền vững · Nén tầng LSM sạch',
              en: 'Balanced Slotted-Page · WAL Durable · Clean LSM Tiers',
            },
            detail: {
              vi: 'Con trỏ Slot mọc xuôi gặp Tuple mọc ngược còn khoảng trống an toàn, sẵn sàng chèn không cần tách trang.',
              en: 'Slot directory and tuple heap retain healthy free gap without triggering page splits.',
            },
          };

  return {
    metrics: [
      {
        id: 'page-free',
        label: { vi: 'Khoảng trống trang 4KB (Free Gap)', en: '4KB Page Free Gap' },
        value: `${freeGapBytes}`,
        unit: `B (${100 - pageUsedPct}% free)`,
        tone: gapTone,
        barPct: pageUsedPct,
      },
      {
        id: 'slot-tuple',
        label: { vi: 'Con trỏ Slot · Vùng Tuple', en: 'Slot Array · Tuple Heap' },
        value: `${slotArrayBytes}B`,
        unit: `· ${tupleHeapBytes}B`,
        tone: 'normal',
        barPct: Math.min(100, Math.round((tupleHeapBytes / 4096) * 100)),
      },
      {
        id: 'dead-waste',
        label: { vi: 'Phân mảnh Tombstone', en: 'Tombstone Waste' },
        value: `${deadWastePct}%`,
        unit: `(${activeDeletes} dead)`,
        tone: deadWastePct >= 25 ? 'danger' : deadWastePct > 0 ? 'accent' : 'good',
        barPct: deadWastePct,
      },
      {
        id: 'waf',
        label: { vi: 'Hệ số Khuếch đại Ghi (LSM WAF)', en: 'Write Amplification (WAF)' },
        value: `${waf}x`,
        unit: compacted ? 'compacted' : 'uncompacted',
        tone: waf <= 2.2 ? 'good' : waf <= 4 ? 'accent' : 'danger',
        barPct: Math.min(100, Math.round((waf / 7) * 100)),
      },
    ],
    verdict,
    state: {
      tuples,
      deletedCount,
      compacted,
      walSynced,
      headerBytes,
      slotArrayBytes,
      tupleHeapBytes,
      freeGapBytes,
      deadWastePct,
      waf,
    },
  };
}
