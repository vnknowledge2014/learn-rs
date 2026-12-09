import type { TeardownMeta, TeardownParams } from './types';

export const TEARDOWN_LIST: TeardownMeta[] = [
  {
    id: 'cpu-cache-pipeline',
    chapters: ['ch01', 'ch80'],
    badge: 'CH 01 · CH 80',
    title: {
      vi: 'CPU Die, Cache Lines L1–L3 & Pipeline (3D Cutaway)',
      en: 'CPU Die, L1–L3 Cache Lines & Pipeline (3D Cutaway)',
    },
    subtitle: {
      vi: 'Mở nắp tản nhiệt xem lệnh Fetch–Decode–Execute, bộ dự đoán rẽ nhánh và luồng cache 64 byte giữa AoS vs SoA.',
      en: 'Lift the heatspreader to inspect Fetch–Decode–Execute stages, branch prediction flushes, and 64B cache lines (AoS vs SoA).',
    },
    defaultParams: {
      mode: 'deep',
      layout: 'soa',
      stride: 1,
      branchPattern: 'sorted',
      simdWidth: 8,
    },
    chapterPresets: {
      ch01: { mode: 'basic', layout: 'soa', stride: 1, branchPattern: 'sorted', simdWidth: 1 },
      ch80: { mode: 'deep', layout: 'soa', stride: 1, branchPattern: 'sorted', simdWidth: 8 },
    },
    controls: [
      {
        kind: 'choice',
        key: 'layout',
        label: { vi: 'Bố cục RAM', en: 'Memory Layout' },
        options: [
          { value: 'soa', label: { vi: 'SoA (Liên tiếp)', en: 'SoA (Contiguous)' } },
          { value: 'aos', label: { vi: 'AoS (Xen kẽ)', en: 'AoS (Interleaved)' } },
        ],
      },
      {
        kind: 'choice',
        key: 'stride',
        label: { vi: 'Bước nhảy Stride', en: 'Access Stride' },
        options: [
          { value: 1, label: { vi: '1x', en: '1x' } },
          { value: 4, label: { vi: '4x', en: '4x' } },
          { value: 16, label: { vi: '16x', en: '16x' } },
        ],
      },
      {
        kind: 'choice',
        key: 'branchPattern',
        label: { vi: 'Dự đoán rẽ nhánh', en: 'Branch Pattern' },
        options: [
          { value: 'sorted', label: { vi: 'Sorted (Đoán đúng)', en: 'Sorted (Predictable)' } },
          { value: 'random', label: { vi: 'Random (Xóa Pipeline)', en: 'Random (Flushes)' } },
        ],
      },
      {
        kind: 'choice',
        key: 'simdWidth',
        label: { vi: 'Độ rộng SIMD', en: 'SIMD Lanes' },
        options: [
          { value: 1, label: { vi: 'Scalar (1x)', en: 'Scalar (1x)' } },
          { value: 4, label: { vi: '4-lane', en: '4-lane' } },
          { value: 8, label: { vi: '8-lane AVX', en: '8-lane AVX' } },
        ],
      },
    ],
    tourBeats: [
      {
        id: 'cpu-lid',
        label: { vi: 'Mở nắp CPU', en: 'Open IHS Lid' },
        caption: {
          vi: 'Cắt lớp kính hộp CPU: lộ 5 tầng Pipeline, băng L1/L2/L3 Cache và bus nối RAM.',
          en: 'Glass cutaway reveals 5-stage pipeline cores, L1/L2/L3 cache banks, and RAM bus.',
        },
        cutaway: 'glass',
        camera: 'iso',
        patch: { layout: 'soa', stride: 1, branchPattern: 'sorted', simdWidth: 8 },
        holdMs: 3200,
      },
      {
        id: 'cpu-miss',
        label: { vi: 'AoS + Stride 16x', en: 'AoS + Stride 16x' },
        caption: {
          vi: 'Bước nhảy lớn khiến mọi truy cập trượt khỏi L1 Cache (Cache Miss) và tăng độ trễ hàng chục lần.',
          en: 'Large strided jumps miss L1 cache lines continuously, stalling execution on DRAM reads.',
        },
        cutaway: 'exploded',
        camera: 'iso',
        patch: { layout: 'aos', stride: 16, branchPattern: 'sorted', simdWidth: 4 },
        holdMs: 3600,
      },
      {
        id: 'cpu-branch',
        label: { vi: 'Sai nhánh Random', en: 'Branch Flush' },
        caption: {
          vi: 'Dữ liệu chưa sắp xếp làm Branch Predictor đoán sai 50%: pipeline đỏ rực phải xả sạch lệnh đang nạp.',
          en: 'Unsorted branches mispredict ~50%: the pipeline turns red and flushes in-flight stages.',
        },
        cutaway: 'exploded',
        camera: 'inside',
        patch: { layout: 'soa', stride: 1, branchPattern: 'random', simdWidth: 1 },
        holdMs: 3600,
      },
    ],
  },
  {
    id: 'gpu-sm-banks',
    chapters: ['ch81'],
    badge: 'CH 81 · LEETGPU',
    title: {
      vi: 'GPU Streaming Multiprocessor & 32 Shared Memory Banks',
      en: 'GPU Streaming Multiprocessor & 32 Shared Memory Banks',
    },
    subtitle: {
      vi: 'Quan sát 32 luồng Warp thực thi lockstep đổ xuống 32 bank Shared Memory, xếp hàng xung đột bank và rẽ nhánh phân kỳ.',
      en: 'Watch 32 lockstep Warp threads access 32 Shared Memory banks, stacking serialization columns on bank conflicts and warp divergence.',
    },
    defaultParams: {
      stride: 1,
      divergent: false,
      coalesced: true,
    },
    controls: [
      {
        kind: 'choice',
        key: 'stride',
        label: { vi: 'Stride truy cập Shared Mem', en: 'Shared Memory Stride' },
        options: [
          { value: 1, label: { vi: '1 (Không xung đột)', en: '1 (1-way clean)' } },
          { value: 2, label: { vi: '2 (2-way)', en: '2 (2-way)' } },
          { value: 8, label: { vi: '8 (8-way)', en: '8 (8-way)' } },
          { value: 32, label: { vi: '32 (32-way nghẽn)', en: '32 (32-way stall)' } },
        ],
      },
      {
        kind: 'toggle',
        key: 'divergent',
        label: { vi: 'Warp Divergence (if/else)', en: 'Warp Divergence (if/else)' },
      },
      {
        kind: 'toggle',
        key: 'coalesced',
        label: { vi: 'Global Coalesced Access', en: 'Coalesced Global Access' },
      },
    ],
    tourBeats: [
      {
        id: 'gpu-clean',
        label: { vi: '1-Way Lockstep', en: '1-Way Lockstep' },
        caption: {
          vi: 'Stride = 1: 32 thread gõ đúng 32 bank riêng biệt trong đúng 1 chu kỳ.',
          en: 'Stride = 1: all 32 warp threads hit 32 distinct banks in 1 cycle.',
        },
        cutaway: 'glass',
        camera: 'iso',
        patch: { stride: 1, divergent: false, coalesced: true },
        holdMs: 3000,
      },
      {
        id: 'gpu-conflict',
        label: { vi: '32-Way Conflict', en: '32-Way Conflict' },
        caption: {
          vi: 'Stride = 32: cả 32 thread đâm dồn vào Bank #0, dựng thành cột xếp hàng tuần tự 32 nhịp.',
          en: 'Stride = 32: all 32 threads collide on Bank #0, serializing into a 32-cycle replay stack.',
        },
        cutaway: 'exploded',
        camera: 'front',
        patch: { stride: 32, divergent: false, coalesced: true },
        holdMs: 3600,
      },
      {
        id: 'gpu-div',
        label: { vi: 'Warp Divergence', en: 'Warp Divergence' },
        caption: {
          vi: 'Nhánh `if/else` tắt mặt nạ 50% số thread mỗi lượt vì Warp phải chạy tuần tự 2 nhánh.',
          en: 'Branch divergence masks half the warp inactive on each pass, cutting SM utilization in half.',
        },
        cutaway: 'exploded',
        camera: 'iso',
        patch: { stride: 2, divergent: true, coalesced: false },
        holdMs: 3400,
      },
    ],
  },
  {
    id: 'db-storage-engine',
    chapters: ['ch32', 'ch33', 'ch34'],
    badge: 'CH 32–34 · STORAGE',
    title: {
      vi: '4KB Slotted-Page, Buffer Pool, WAL & LSM-Tree Cutaway',
      en: '4KB Slotted-Page, Buffer Pool, WAL & LSM-Tree Cutaway',
    },
    subtitle: {
      vi: 'Tháo vỏ Storage Engine xem Slot Array mọc xuôi đối đầu Tuple mọc ngược trong trang 4KB, vết xóa Tombstone và nén tầng LSM.',
      en: 'Inspect 4KB Slotted-Page internals (Slot Array vs Tuple heap), tombstone fragmentation, WAL durability, and LSM-Tree compaction.',
    },
    defaultParams: {
      tuples: 14,
      deletedCount: 2,
      lsmLevels: 3,
      walSynced: true,
      compacted: false,
    },
    controls: [
      {
        kind: 'slider',
        key: 'tuples',
        label: { vi: 'Số bản ghi Tuple trong trang 4KB', en: 'Tuples in 4KB Page' },
        min: 4,
        max: 24,
        step: 2,
      },
      {
        kind: 'slider',
        key: 'deletedCount',
        label: { vi: 'Bản ghi chết (Tombstone)', en: 'Dead Tuples / Tombstones' },
        min: 0,
        max: 10,
        step: 1,
      },
      {
        kind: 'toggle',
        key: 'compacted',
        label: { vi: 'Chạy LSM Compaction', en: 'Run LSM Compaction' },
      },
      {
        kind: 'toggle',
        key: 'walSynced',
        label: { vi: 'Bật WAL fsync bền vững', en: 'WAL fsync Enabled' },
      },
    ],
    tourBeats: [
      {
        id: 'db-slotted',
        label: { vi: 'Slotted Page 4KB', en: '4KB Slotted Page' },
        caption: {
          vi: 'Slot Directory mọc từ trái qua phải; Tuple payload mọc ngược từ cuối trang 4096B lại giữa.',
          en: 'Slot Directory grows rightward while variable-size tuples grow leftward from byte 4096.',
        },
        cutaway: 'glass',
        camera: 'iso',
        patch: { tuples: 14, deletedCount: 1, compacted: false, walSynced: true },
        holdMs: 3200,
      },
      {
        id: 'db-frag',
        label: { vi: 'Phân mảnh Tombstone', en: 'Tombstone Bloat' },
        caption: {
          vi: 'Nhiều thao tác xóa tạo rác xám giữa trang và phình tầng L0 LSM trước khi nén.',
          en: 'Frequent deletes leave dead tombstone gaps inside the page and bloat uncompacted L0 runs.',
        },
        cutaway: 'exploded',
        camera: 'iso',
        patch: { tuples: 20, deletedCount: 8, compacted: false, walSynced: true },
        holdMs: 3400,
      },
      {
        id: 'db-compact',
        label: { vi: 'LSM Compaction', en: 'LSM Compaction' },
        caption: {
          vi: 'Compaction dọn sạch Tombstone, thu gọn tầng LSM và hạ hệ số Write Amplification.',
          en: 'Compaction strips dead tombstones, compacts disk tiers, and reduces read/space overhead.',
        },
        cutaway: 'exploded',
        camera: 'front',
        patch: { tuples: 16, deletedCount: 0, compacted: true, walSynced: true },
        holdMs: 3400,
      },
    ],
  },
  {
    id: 'mcu-fpga-slice',
    chapters: ['ch66', 'ch67', 'ch79'],
    badge: 'CH 66–67 · CH 79',
    title: {
      vi: 'MCU 32KB SRAM & FPGA LUT4/Flip-Flop Hardware Teardown',
      en: 'MCU 32KB SRAM & FPGA LUT4/Flip-Flop Hardware Teardown',
    },
    subtitle: {
      vi: 'Mở vỏ IC xem ngân sách 32 KB SRAM + đường DMA (`ch66`) hoặc lưới mạch cứng LUT4 + Timing Slack (`ch67`/`ch79`).',
      en: 'Open the IC package to trace the 32 KB SRAM + DMA bypass (`ch66`) or parallel FPGA LUT4 fabric & setup slack (`ch67`/`ch79`).',
    },
    defaultParams: {
      hwMode: 'fpga',
      dmaEnabled: true,
      stackKb: 8,
      staticKb: 10,
      clkMhz: 120,
      lutDepth: 3,
    },
    chapterPresets: {
      ch66: { hwMode: 'mcu', dmaEnabled: true, stackKb: 10, staticKb: 12, clkMhz: 100, lutDepth: 2 },
      ch67: { hwMode: 'fpga', dmaEnabled: true, stackKb: 8, staticKb: 10, clkMhz: 120, lutDepth: 3 },
      ch79: { hwMode: 'fpga', dmaEnabled: true, stackKb: 8, staticKb: 10, clkMhz: 200, lutDepth: 3 },
    },
    controls: [
      {
        kind: 'choice',
        key: 'hwMode',
        label: { vi: 'Kiến trúc Silicon', en: 'Silicon Architecture' },
        options: [
          { value: 'mcu', label: { vi: 'MCU no_std (32KB)', en: 'MCU no_std (32KB)' } },
          { value: 'fpga', label: { vi: 'FPGA LUT4 Fabric', en: 'FPGA LUT4 Fabric' } },
        ],
      },
      {
        kind: 'slider',
        key: 'stackKb',
        label: { vi: 'MCU Stack Frame (KB)', en: 'MCU Stack Usage (KB)' },
        min: 2,
        max: 24,
        step: 2,
        unit: 'KB',
      },
      {
        kind: 'slider',
        key: 'clkMhz',
        label: { vi: 'Tần số Clock FPGA', en: 'FPGA Clock Speed' },
        min: 50,
        max: 250,
        step: 25,
        unit: 'MHz',
      },
      {
        kind: 'slider',
        key: 'lutDepth',
        label: { vi: 'Độ sâu tầng Logic LUT', en: 'Combinational LUT Depth' },
        min: 1,
        max: 6,
        step: 1,
      },
      {
        kind: 'toggle',
        key: 'dmaEnabled',
        label: { vi: 'DMA Zero-CPU Bypass', en: 'DMA Zero-CPU Bypass' },
      },
    ],
    tourBeats: [
      {
        id: 'hw-mcu',
        label: { vi: 'MCU 32KB & DMA', en: 'MCU 32KB & DMA' },
        caption: {
          vi: 'Trong chế độ `no_std`, DMA chuyển byte thẳng SRAM↔MMIO giúp CPU ngủ tiết kiệm chu kỳ.',
          en: 'In `no_std`, DMA transfers directly between SRAM and MMIO peripherals without waking the CPU.',
        },
        cutaway: 'glass',
        camera: 'iso',
        patch: { hwMode: 'mcu', stackKb: 10, staticKb: 12, dmaEnabled: true },
        holdMs: 3200,
      },
      {
        id: 'hw-fpga-ok',
        label: { vi: 'FPGA Song song LUT4', en: 'Parallel FPGA LUT4' },
        caption: {
          vi: 'Trên FPGA, chương trình biến thành lưới LUT4 chạy đồng thời hoàn toàn theo xung clock.',
          en: 'On FPGA, logic synthesizes into parallel LUT4 + Flip-Flop slices ticking together every clock edge.',
        },
        cutaway: 'exploded',
        camera: 'iso',
        patch: { hwMode: 'fpga', clkMhz: 125, lutDepth: 3 },
        holdMs: 3400,
      },
      {
        id: 'hw-fpga-fail',
        label: { vi: 'Timing Violation', en: 'Timing Violation' },
        caption: {
          vi: 'Độ sâu LUT quá dài ở 250 MHz gây âm Slack: tín hiệu không kịp tới Flip-Flop trước cạnh xung.',
          en: 'Excessive LUT depth at 250 MHz yields negative slack: signals miss the next Flip-Flop setup window.',
        },
        cutaway: 'exploded',
        camera: 'inside',
        patch: { hwMode: 'fpga', clkMhz: 250, lutDepth: 6 },
        holdMs: 3400,
      },
    ],
  },
  {
    id: 'llm-paged-attention',
    chapters: ['ch93', 'ch94'],
    badge: 'CH 93–94 · LLM VRAM',
    title: {
      vi: 'Transformer MoE & PagedAttention VRAM Block Table',
      en: 'Transformer MoE & PagedAttention VRAM Block Table',
    },
    subtitle: {
      vi: 'So sánh phân mảnh VRAM của cấp phát liên tiếp vs PagedAttention + chia sẻ Radix prefix & định tuyến MoE 2/8 chuyên gia.',
      en: 'Compare Contiguous KV fragmentation vs PagedAttention physical blocks, Radix prefix sharing, and sparse 2-of-8 MoE routing.',
    },
    defaultParams: {
      allocator: 'paged',
      batchSize: 8,
      seqLen: 4096,
      prefixSharePct: 50,
      kvMode: 'mla',
    },
    controls: [
      {
        kind: 'choice',
        key: 'allocator',
        label: { vi: 'Bộ cấp phát KV-Cache', en: 'KV Allocator' },
        options: [
          { value: 'contiguous', label: { vi: 'Contiguous (Phân mảnh)', en: 'Contiguous (Wasteful)' } },
          { value: 'paged', label: { vi: 'Paged + RadixAttention', en: 'Paged + RadixAttention' } },
        ],
      },
      {
        kind: 'choice',
        key: 'kvMode',
        label: { vi: 'Kiến trúc Attention', en: 'Attention Type' },
        options: [
          { value: 'mha', label: { vi: 'MHA (Cổ điển)', en: 'MHA (Legacy)' } },
          { value: 'gqa', label: { vi: 'GQA', en: 'GQA' } },
          { value: 'mla', label: { vi: 'DeepSeek MLA', en: 'DeepSeek MLA' } },
        ],
      },
      {
        kind: 'slider',
        key: 'batchSize',
        label: { vi: 'Số phiên Batch Size', en: 'Concurrent Batch Size' },
        min: 2,
        max: 16,
        step: 2,
      },
      {
        kind: 'slider',
        key: 'prefixSharePct',
        label: { vi: 'Chia sẻ System Prefix', en: 'Shared Prefix Cache' },
        min: 0,
        max: 75,
        step: 25,
        unit: '%',
      },
    ],
    tourBeats: [
      {
        id: 'llm-contig',
        label: { vi: 'Contiguous Waste', en: 'Contiguous Waste' },
        caption: {
          vi: 'Cấp phát liên tiếp xí phần sẵn max_seq_len khiến ~58% ô VRAM đỏ bỏ trống bị phân mảnh.',
          en: 'Contiguous pre-allocation reserves max sequence length, leaving ~58% red fragmented VRAM.',
        },
        cutaway: 'glass',
        camera: 'iso',
        patch: { allocator: 'contiguous', kvMode: 'mha', batchSize: 8, prefixSharePct: 0 },
        holdMs: 3400,
      },
      {
        id: 'llm-paged',
        label: { vi: 'Paged + Radix Share', en: 'Paged + Radix Share' },
        caption: {
          vi: 'PagedAttention cấp theo khối 16 token và RadixAttention dùng chung prefix hổ phách không nhân bản.',
          en: 'PagedAttention allocates fixed 16-token pages while RadixAttention deduplicates shared amber prefix blocks.',
        },
        cutaway: 'exploded',
        camera: 'iso',
        patch: { allocator: 'paged', kvMode: 'gqa', batchSize: 12, prefixSharePct: 50 },
        holdMs: 3400,
      },
      {
        id: 'llm-mla',
        label: { vi: 'DeepSeek MLA + MoE', en: 'DeepSeek MLA + MoE' },
        caption: {
          vi: 'MLA nén vector KV kết hợp MoE 2/8 chuyên gia giảm mạnh băng thông VRAM mỗi token sinh ra.',
          en: 'MLA latent compression + 2/8 active MoE experts drastically compress KV VRAM per generated token.',
        },
        cutaway: 'exploded',
        camera: 'front',
        patch: { allocator: 'paged', kvMode: 'mla', batchSize: 16, prefixSharePct: 75 },
        holdMs: 3400,
      },
    ],
  },
  {
    id: 'memory-rop-tower',
    chapters: ['ch37', 'ch38', 'ch98'],
    badge: 'CH 37–38 · CH 98',
    title: {
      vi: 'Không gian Địa chỉ Ảo, Stack Frame Overflow & Giáp Rust Bounds Check',
      en: 'Virtual Address Space, Stack Overflow & Rust Bounds Guard',
    },
    subtitle: {
      vi: 'Kéo độ dài payload để quan sát ghi tràn qua Stack Canary tới Return Address (RIP), rồi bật giáp biên dịch Rust để chặn tận gốc.',
      en: 'Slide input payload length across buffer, Canary, and RIP return address — then engage Rust bounds checking to halt overflow.',
    },
    defaultParams: {
      payloadBytes: 44,
      rustBoundsCheck: false,
      stackCanary: true,
      nxEnabled: true,
      aslrEnabled: true,
    },
    controls: [
      {
        kind: 'slider',
        key: 'payloadBytes',
        label: { vi: 'Độ dài dữ liệu ghi vào buf[32]', en: 'Input Payload Bytes into buf[32]' },
        min: 8,
        max: 64,
        step: 4,
        unit: 'B',
      },
      {
        kind: 'toggle',
        key: 'rustBoundsCheck',
        label: { vi: 'Rust Safe Bounds Check', en: 'Rust Safe Bounds Check' },
      },
      {
        kind: 'toggle',
        key: 'stackCanary',
        label: { vi: 'Stack Canary Guard', en: 'Stack Canary Guard' },
      },
      {
        kind: 'toggle',
        key: 'nxEnabled',
        label: { vi: 'NX / DEP (Cấm thực thi Stack)', en: 'NX / DEP Bit' },
      },
    ],
    tourBeats: [
      {
        id: 'mem-safe',
        label: { vi: 'Safe Copy <= 32B', en: 'Safe Copy <= 32B' },
        caption: {
          vi: 'Payload 24 byte nằm gọn trong vùng `buf[0..32]`. Canary và địa chỉ trả về RIP nguyên vẹn.',
          en: '24-byte input stays inside `buf[0..32]`. Canary value and RIP return pointer stay untouched.',
        },
        cutaway: 'glass',
        camera: 'iso',
        patch: { payloadBytes: 24, rustBoundsCheck: false, stackCanary: true, nxEnabled: true },
        holdMs: 3000,
      },
      {
        id: 'mem-hijack',
        label: { vi: 'RIP Hijack (Không giáp)', en: 'RIP Hijack (Unchecked)' },
        caption: {
          vi: 'Không có kiểm tra biên hay Canary: ghi 56 byte đè thẳng qua Saved RBP và chiếm quyền RIP.',
          en: 'With bounds check and Canary disabled, 56 bytes overwrite Saved RBP and hijack RIP execution flow.',
        },
        cutaway: 'exploded',
        camera: 'front',
        patch: { payloadBytes: 56, rustBoundsCheck: false, stackCanary: false, nxEnabled: false },
        holdMs: 3600,
      },
      {
        id: 'mem-rust',
        label: { vi: 'Giáp Rust Bounds Check', en: 'Rust Bounds Shield' },
        caption: {
          vi: 'Rust dựng tường kiểm tra chỉ mục ngay mép `buf[32]`: dừng mọi byte tràn bằng Panic an toàn trước khi chạm Stack.',
          en: 'Rust raises a compile-guaranteed bounds check at byte 32: overflowing writes panic cleanly before corrupting Stack memory.',
        },
        cutaway: 'exploded',
        camera: 'iso',
        patch: { payloadBytes: 56, rustBoundsCheck: true, stackCanary: true, nxEnabled: true },
        holdMs: 3500,
      },
    ],
  },
];

const BY_CHAPTER = new Map<string, TeardownMeta>();
const BY_ID = new Map<string, TeardownMeta>();

export const READY_TEARDOWN_IDS = new Set<TeardownMeta['id']>([
  'cpu-cache-pipeline',
  'gpu-sm-banks',
  'db-storage-engine',
  'mcu-fpga-slice',
  'llm-paged-attention',
  'memory-rop-tower',
]);

for (const meta of TEARDOWN_LIST) {
  BY_ID.set(meta.id, meta);
  for (const ch of meta.chapters) {
    BY_CHAPTER.set(ch, meta);
  }
}

export function getTeardownForChapter(chapterId: string): TeardownMeta | null {
  return BY_CHAPTER.get(chapterId) ?? null;
}

export function getReadyTeardownForChapter(chapterId: string): TeardownMeta | null {
  const m = BY_CHAPTER.get(chapterId) ?? null;
  return m && READY_TEARDOWN_IDS.has(m.id) ? m : null;
}

export function getReadyTeardowns(): TeardownMeta[] {
  return TEARDOWN_LIST.filter((t) => READY_TEARDOWN_IDS.has(t.id));
}

export function getTeardownById(id: string): TeardownMeta | null {
  return BY_ID.get(id) ?? null;
}

export function getDefaultParamsForChapter(meta: TeardownMeta, chapterId?: string): TeardownParams {
  if (chapterId && meta.chapterPresets?.[chapterId]) {
    return { ...meta.defaultParams, ...meta.chapterPresets[chapterId] };
  }
  return { ...meta.defaultParams };
}
