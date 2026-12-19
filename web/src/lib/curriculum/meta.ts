import rawMeta from './generated/meta.json';
import type {
  ChapterMeta,
  QuizMeta,
  StageId,
  StageMeta,
  TopicMeta,
  TrackId,
  TrackMeta,
} from './types';

interface RawMetaJson {
  generatedAt: string;
  stats: {
    chapters: number;
    topics: number;
    crates: number;
    glossaryTerms: number;
    rustcErrors: number;
    testsCount: number;
  };
  topics: TopicMeta[];
  chapters: ChapterMeta[];
}

const META = rawMeta as RawMetaJson;

export const REPO_STATS = META.stats;
export const TOPICS: TopicMeta[] = META.topics;
export const CHAPTER_INDEX: ChapterMeta[] = META.chapters;

const CHAPTER_BY_ID = new Map<string, ChapterMeta>(
  CHAPTER_INDEX.map((c) => [c.id, c]),
);
const TOPIC_BY_ID = new Map<number, TopicMeta>(TOPICS.map((t) => [t.id, t]));

export function getChapterMeta(id: string): ChapterMeta | undefined {
  return CHAPTER_BY_ID.get(id);
}

export function getTopicMeta(id: number): TopicMeta | undefined {
  return TOPIC_BY_ID.get(id);
}

export const STAGES: StageMeta[] = [
  {
    id: 1,
    code: 'STAGE I',
    title: { en: 'I · Core Rust & Functional Foundations', vi: 'I · Nền tảng Rust & Lập trình hàm' },
    subtitle: {
      en: 'Ownership, Borrow Checker, Lifetimes, FP Laws, Macros, DSA.',
      vi: 'Sở hữu, Borrow Checker, Lifetimes, Luật FP, Macro, DSA.',
    },
    chapterRange: 'Ch 01–30 + App. A',
    topicIds: [1, 2, 3, 4, 5],
  },
  {
    id: 2,
    code: 'STAGE II',
    title: { en: 'II · Production Systems & Architecture', vi: 'II · Hệ thống & Kiến trúc thực chiến' },
    subtitle: {
      en: 'Database Internals, Systems Security, Vibe Coding, Tokio/Raft, Web, OS, Embedded.',
      vi: 'CSDL nội bộ, Bảo mật, Vibe Coding, Tokio/Raft, Web, HĐH, Nhúng.',
    },
    chapterRange: 'Ch 31–69',
    topicIds: [6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21],
  },
  {
    id: 3,
    code: 'STAGE III',
    title: { en: 'III · Deep Domain Specialization', vi: 'III · Chuyên sâu 12 Lĩnh vực Mũi nhọn' },
    subtitle: {
      en: 'Blockchain, HFT, FPGA/CPU/GPU, Quant, AI Agents & Harness, Micro-LLM, Offensive Sec, Functional AI Studio, CS Core & GAP v1.5.0.',
      vi: 'Blockchain, HFT, FPGA/CPU/GPU, Quant, Tác tử & Harness AI, Micro-LLM, Bảo mật, Xưởng AI, KHMT Cốt lõi & GAP v1.5.0.',
    },
    chapterRange: 'Ch 70–134',
    topicIds: [22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33],
  },
];

function rangeIds(start: number, end: number): string[] {
  const out: string[] = [];
  for (let i = start; i <= end; i++) {
    out.push(i < 100 ? `ch${String(i).padStart(2, '0')}` : `ch${i}`);
  }
  return out;
}

export const TRACKS: TrackMeta[] = [
  {
    id: 'A',
    code: 'Track A',
    title: { en: 'Systems & Backend Engineer', vi: 'Nhánh A · Kỹ sư Hệ thống & Backend' },
    subtitle: {
      en: 'Storage engines, Tokio async, Actor channels, Axum/gRPC, Raft consensus, OS internals.',
      vi: 'Engine lưu trữ, Tokio bất đồng bộ, Actor channel, Axum/gRPC, đồng thuận Raft, HĐH.',
    },
    prerequisites: { en: 'Chapters 01–30 (mandatory sequential)', vi: 'Chương 01–30 (tuần tự)' },
    chapterIds: [...rangeIds(1, 12), ...rangeIds(21, 36), ...rangeIds(48, 55), 'ch58', 'ch59', 'ch61', 'ch62', 'ch63', 'ch64', 'ch65', ...rangeIds(125, 134)],
    capstoneId: 'ch54',
    starterCmd: 'cargo run -p ch54',
    caveat: {
      en: 'Crates keep pure deterministic cores so tests pass offline without DB or OS setup.',
      vi: 'Crate giữ lõi thuần túy để kiểm thử chạy offline không cần cài dịch vụ ngoài.',
    },
  },
  {
    id: 'B',
    code: 'Track B',
    title: { en: 'Quant Finance & HFT Systems', vi: 'Nhánh B · Giao dịch Định lượng & HFT' },
    subtitle: {
      en: 'Order books, Disruptor ring, session replay, pre-trade RiskGate, Black-Scholes, Kalman, FPGA/SIMD.',
      vi: 'Sổ lệnh, vòng Disruptor, phát lại phiên, cổng RiskGate, Black-Scholes, Kalman, FPGA/SIMD.',
    },
    prerequisites: { en: 'Chapters 01–30 + 26', vi: 'Chương 01–30 và 26' },
    chapterIds: ['ch25', 'ch26', 'ch58', 'ch60', 'ch69', 'ch74', 'ch75', 'ch76', 'ch77', 'ch78', 'ch85', 'ch82', 'ch83', 'ch84', 'ch79', 'ch80', 'ch81', 'ch125', 'ch126', 'ch127'],
    capstoneId: 'ch85',
    starterCmd: 'cargo run -p ch85',
    caveat: {
      en: 'Read ch85 after ch74–78. All PnL figures are synthetic; trust tested invariants only.',
      vi: 'Đọc ch85 sau ch74–78. Mọi dữ liệu giao dịch đều tổng hợp; chỉ tin các bất biến được kiểm thử.',
    },
  },
  {
    id: 'C',
    code: 'Track C',
    title: { en: 'Blockchain & Web3 Protocol', vi: 'Nhánh C · Blockchain & Web3 Từ Số Không' },
    subtitle: {
      en: 'SHA-256 FIPS, Merkle trees, UTXO/PoW, Kademlia P2P, Byzantine quorum, CosmWasm, Solana, Ethereum ABI/RLP.',
      vi: 'SHA-256 FIPS, cây Merkle, UTXO/PoW, mạng P2P Kademlia, Byzantine, CosmWasm, Solana, Ethereum ABI/RLP.',
    },
    prerequisites: { en: 'Chapters 01–30 + 65', vi: 'Chương 01–30 và 65' },
    chapterIds: ['ch65', 'ch70', 'ch71', 'ch72', 'ch73', 'ch78', 'ch85', 'ch125', 'ch128', 'ch129'],
    capstoneId: 'ch73',
    starterCmd: 'cargo run -p ch70',
    caveat: {
      en: 'Cryptography and ABI encoding run from scratch in pure std Rust without heavy SDK lock-in.',
      vi: 'Thuật toán băm và mã hóa ABI tự cài từ đầu bằng Rust thuần std.',
    },
  },
  {
    id: 'D',
    code: 'Track D',
    title: { en: 'Hardware-Level Performance & Embedded', vi: 'Nhánh D · Hiệu năng Phần cứng & Nhúng' },
    subtitle: {
      en: 'Memory layout, CPU cache/ILP/SIMD (LeetCPU), GPU SIMT/warp/bank conflicts (LeetGPU), no_std MMIO, FPGA.',
      vi: 'Bố cục bộ nhớ, CPU cache/SIMD (LeetCPU), GPU SIMT (LeetGPU), no_std MMIO, FPGA.',
    },
    prerequisites: { en: 'Chapters 01–30 + 74', vi: 'Chương 01–30 và 74' },
    chapterIds: ['ch68', 'ch74', 'ch80', 'ch81', 'ch66', 'ch67', 'ch79', 'ch125', 'ch128', 'ch132'],
    capstoneId: 'ch79',
    starterCmd: 'cargo run -p ch80',
    caveat: {
      en: 'Simulates cycle, cache line, and gate behavior deterministically on standard host targets.',
      vi: 'Mô phỏng dòng cache, xung nhịp và cổng logic tất định trên mọi hệ điều hành.',
    },
  },
  {
    id: 'E',
    code: 'Track E',
    title: { en: 'Production AI Agent Harness Engineer', vi: 'Nhánh E · Kỹ nghệ Bộ khung Tác tử AI' },
    subtitle: {
      en: 'SSE loops, KV-cache, SKILL.md, WAL/Saga, LoopDrill plus Pure-std 15-module Agent Harness & JSON-RPC MCP.',
      vi: 'Vòng lặp SSE, KV-cache, SKILL.md, WAL/Saga, MCP/A2A và Bộ khung Agent Harness 15 mô-đun thuần std.',
    },
    prerequisites: { en: 'Chapters 01–30 + 34–35 + 48–50 + 55–57', vi: 'Chương 01–30, 34–35, 48–50, 55–57' },
    chapterIds: ['ch34', 'ch35', ...rangeIds(43, 50), 'ch54', 'ch55', 'ch56', 'ch57', 'ch59', 'ch70', 'ch76', 'ch77', ...rangeIds(86, 91), ...rangeIds(121, 124), ...rangeIds(130, 134)],
    capstoneId: 'ch124',
    starterCmd: 'cargo run -p ch124',
    caveat: {
      en: 'Focuses on deterministic agent control planes and safety gates rather than external API wrappers.',
      vi: 'Tập trung vào tầng điều khiển, bền vững WAL và cổng an toàn của tác tử.',
    },
  },
  {
    id: 'F',
    code: 'Track F',
    title: { en: 'LLM Architecture, Serving & RLVR', vi: 'Nhánh F · Kiến trúc LLM, Suy luận & RLVR' },
    subtitle: {
      en: 'Byte-BPE, reverse autograd, RMSNorm/RoPE/GQA/MLA/MoE, Muon, Paged/RadixAttention, LoRA/DPO, GRPO.',
      vi: 'Byte-BPE, autograd ngược, Transformer MLA/MoE, Muon, Paged/RadixAttention, LoRA/DPO, GRPO.',
    },
    prerequisites: { en: 'Chapters 01–30 + 26 + 80–81 + 83–84', vi: 'Chương 01–30, 26, 80–81, 83–84' },
    chapterIds: ['ch55', 'ch64', 'ch80', 'ch81', 'ch83', 'ch84', 'ch86', 'ch92', 'ch93', 'ch94', 'ch95', 'ch96', 'ch97'],
    capstoneId: 'ch97',
    starterCmd: 'cargo run -p ch97',
    caveat: {
      en: 'Micro-scale models (d_model 16..32) verify exact tensor math in under 150ms without CUDA/FFI.',
      vi: 'Dùng kích thước vi mô để chứng minh toán học chính xác dưới 150ms không cần CUDA.',
    },
  },
  {
    id: 'G',
    code: 'Track G',
    title: { en: 'Offensive Security & Autonomous Pentest', vi: 'Nhánh G · Bảo mật Tấn công & Tác tử Pentest' },
    subtitle: {
      en: 'De Bruijn, SOCKS5, Web/LLM security, Kerberos, PrivEsc, OSWP WiFi, AD graphs, OSINT, CVSS 3.1, Red-vs-Blue.',
      vi: 'Binary lab, SOCKS5, Web/LLM, Kerberos, PrivEsc, OSWP WiFi, AD, OSINT, CVSS 3.1, Red-vs-Blue.',
    },
    prerequisites: { en: 'Chapters 01–30 + 37–42 + 57 + 65 + 70', vi: 'Chương 01–30, 37–42, 57, 65, 70' },
    chapterIds: ['ch37', 'ch38', 'ch39', 'ch40', 'ch41', 'ch42', 'ch57', 'ch65', 'ch70', ...rangeIds(98, 112), 'ch129', 'ch131', 'ch134'],
    capstoneId: 'ch112',
    starterCmd: 'cargo run -p ch112',
    caveat: {
      en: '100% educational clean-room implementations on MockShell/MockNetwork. No real sockets or radios.',
      vi: '100% giáo dục clean-room trên MockShell/MockNetwork tổng hợp. Không đụng hệ thống hay radio thật.',
    },
  },
  {
    id: 'H',
    code: 'Track H',
    title: { en: 'Functional AI Tools & Studio Architect', vi: 'Nhánh H · Kiến trúc sư Công cụ AI Thuần hàm' },
    subtitle: {
      en: 'Rebuilds OpenCode, Oh-My-OpenCode, Rune, Pi, Oh-My-Pi, OpenSEO, OpenDesign into one Pure Core.',
      vi: 'Dựng lại OpenCode, OMO, Rune, Pi, OMP, OpenSEO, OpenDesign thành một Lõi Thuần Hàm thống nhất.',
    },
    prerequisites: { en: 'Chapters 01–30 (esp. 13–20 & App. A) + 86–91', vi: 'Chương 01–30 (13–20 & Phụ lục A) + 86–91' },
    chapterIds: [...rangeIds(13, 20), 'phu-luc-a', 'ch86', 'ch89', ...rangeIds(113, 120)],
    capstoneId: 'ch120',
    starterCmd: 'cargo run -p ch120',
    caveat: {
      en: 'Strict Functional Core (step(S, E) -> (S, Vec<Effect>)) / Imperative Shell separation in pure std.',
      vi: 'Tách biệt hoàn toàn Lõi Thuần Hàm và Vỏ Mệnh Lệnh trên MockStudioShell tất định.',
    },
  },
];

export function getTrackMeta(id: TrackId): TrackMeta | undefined {
  return TRACKS.find((t) => t.id === id);
}

export const QUIZ_INDEX: QuizMeta[] = [
  {
    id: 'quiz-foundations',
    stage: 1,
    title: { en: 'Checkpoint 1 · Computing & Rust Basics (Ch 01–05)', vi: 'Kiểm tra 1 · Nền tảng Máy tính & Rust (Ch 01–05)' },
    questionCount: 4,
    relatedChapterId: 'ch05',
  },
  {
    id: 'quiz-ownership',
    stage: 1,
    title: { en: 'Checkpoint 2 · Ownership, Borrowing & Lifetimes (Ch 06–12)', vi: 'Kiểm tra 2 · Sở hữu, Vay mượn & Vòng đời (Ch 06–12)' },
    questionCount: 5,
    relatedChapterId: 'ch08',
  },
  {
    id: 'quiz-fp',
    stage: 1,
    title: { en: 'Checkpoint 3 · Functional Programming & Algebraic Laws (Ch 13–20)', vi: 'Kiểm tra 3 · Lập trình hàm & Luật Đại số (Ch 13–20)' },
    questionCount: 4,
    relatedChapterId: 'ch20',
  },
  {
    id: 'quiz-dsa-db',
    stage: 2,
    title: { en: 'Checkpoint 4 · Macros, DSA & Database Internals (Ch 21–36)', vi: 'Kiểm tra 4 · Macro, DSA & Lõi CSDL (Ch 21–36)' },
    questionCount: 4,
    relatedChapterId: 'ch36',
  },
  {
    id: 'quiz-systems-async',
    stage: 2,
    title: { en: 'Checkpoint 5 · Memory Safety, Tokio, Raft & Systems (Ch 37–69)', vi: 'Kiểm tra 5 · An toàn bộ nhớ, Tokio, Raft & Hệ thống (Ch 37–69)' },
    questionCount: 4,
    relatedChapterId: 'ch54',
  },
  {
    id: 'quiz-frontier',
    stage: 3,
    title: { en: 'Checkpoint 6 · Deep Tech: HFT, LLM, Security, CS & GAP (Ch 70–134)', vi: 'Kiểm tra 6 · Chuyên sâu: HFT, LLM, Bảo mật, KHMT & GAP (Ch 70–134)' },
    questionCount: 4,
    relatedChapterId: 'ch124',
  },
];

export function getQuizMeta(id: string): QuizMeta | undefined {
  return QUIZ_INDEX.find((q) => q.id === id);
}

export function getStageMeta(id: StageId): StageMeta | undefined {
  return STAGES.find((s) => s.id === id);
}
