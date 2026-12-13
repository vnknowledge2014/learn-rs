import type { RustResourceEntry, StageId, TrackId, BilingualText } from './types';

export interface LearningStageMilestone {
  stage: string;
  stageId: StageId;
  code: string;
  timeframe: BilingualText;
  title: BilingualText;
  goal: BilingualText;
  checkpoint: BilingualText;
  chapterId: string;
}

export const LEARNING_STAGES: LearningStageMilestone[] = [
  {
    stage: '0',
    stageId: 1,
    code: 'STAGE 0 · BASICS',
    timeframe: { en: 'Week 1', vi: 'Tuần 1' },
    title: { en: 'CPU, RAM, Stack vs Heap & Expressions', vi: 'CPU, RAM, Stack vs Heap & Biểu thức' },
    goal: {
      en: 'Build a physical mental model of bits, bytes, registers, Stack frames, and Heap allocations before writing complex Rust.',
      vi: 'Nắm bản chất vật lý bit, byte, thanh ghi, Stack và Heap trước khi đụng hệ thống kiểu Rust.',
    },
    checkpoint: {
      en: 'Explain why Stack frames pop instantly while Heap data needs explicit cleanup.',
      vi: 'Giải thích vì sao dữ liệu Stack tự thu hồi tức thì còn dữ liệu Heap cần cơ chế giải phóng.',
    },
    chapterId: 'ch05',
  },
  {
    stage: '1',
    stageId: 1,
    code: 'STAGE 1 · OWNERSHIP',
    timeframe: { en: 'Weeks 2–3', vi: 'Tuần 2–3' },
    title: { en: 'Ownership, Move vs Copy, Borrowing & Lifetimes', vi: 'Sở hữu, Move/Copy, Vay mượn & Vòng đời' },
    goal: {
      en: 'Master the Borrow Checker using concrete mental models and resolve E0382, E0502, and E0597 cleanly.',
      vi: 'Làm chủ Borrow Checker bằng hình tượng Sổ đỏ và Thẻ thư viện; xử lý sạch lỗi E0382, E0502, E0597.',
    },
    checkpoint: {
      en: 'Pass Checkpoint 2 Quiz and `cargo test` in Chapters 06–12.',
      vi: 'Đạt điểm tối đa Quiz 2 và chạy `cargo run -p ch06`, `ch07`, `ch08`.',
    },
    chapterId: 'ch06',
  },
  {
    stage: '2',
    stageId: 1,
    code: 'STAGE 2 · FP & TYPES',
    timeframe: { en: 'Weeks 4–5', vi: 'Tuần 4–5' },
    title: { en: 'Functional Rust, Monoid/Monad Laws & Typestate', vi: 'Lập trình hàm, Luật Monoid/Monad & Typestate' },
    goal: {
      en: 'Write total functions, lazy iterator pipelines, verifiable algebraic laws, and illegal-state-unrepresentable domain types.',
      vi: 'Viết hàm toàn phần, đường ống Iterator lười biếng, kiểm chứng luật Monoid/Monad bằng test và Typestate.',
    },
    checkpoint: {
      en: 'Run `cargo test -p ch18`, `ch19`, `ch20` and inspect Appendix A.',
      vi: 'Chạy xanh `cargo test -p ch18`, `ch19`, `ch20` và tra cứu Phụ lục A.',
    },
    chapterId: 'ch20',
  },
  {
    stage: '3',
    stageId: 1,
    code: 'STAGE 3 · METAPROG & DSA',
    timeframe: { en: 'Weeks 6–7', vi: 'Tuần 6–7' },
    title: { en: 'Macros, Smart Pointers & Data Structures', vi: 'Macro, Con trỏ thông minh & Cấu trúc Dữ liệu' },
    goal: {
      en: 'Build declarative/proc macros and implement Vec, Box/Rc/RefCell, trees, hash tables, and graphs safely.',
      vi: 'Tự tạo macro và cài đặt Vec, Box/Rc/RefCell, cây, bảng băm, đồ thị bằng Rust an toàn.',
    },
    checkpoint: {
      en: 'Run `cargo test -p ch27` and `ch30` with zero leaks.',
      vi: 'Chạy xanh toàn bộ test `ch27` và `ch30`.',
    },
    chapterId: 'ch27',
  },
  {
    stage: '4',
    stageId: 2,
    code: 'STAGE 4 · SYSTEMS CORE',
    timeframe: { en: 'Month 2', vi: 'Tháng 2' },
    title: { en: 'Storage Engines, Tokio Async, Actor & Raft', vi: 'Động cơ CSDL, Tokio Bất đồng bộ, Actor & Raft' },
    goal: {
      en: 'Construct Slotted-Page, B+ Tree, WAL, LSM-Tree, MVCC, Tokio event loops, and distributed consensus.',
      vi: 'Tự tay dựng Mini-Bitcask (Ch 36) và động cơ xử lý đơn hàng phân tán Raft (Ch 54).',
    },
    checkpoint: {
      en: 'Execute `cargo run -p ch36` and `cargo run -p ch54`.',
      vi: 'Chạy thành công hai đại dự án `ch36` và `ch54`.',
    },
    chapterId: 'ch36',
  },
  {
    stage: '5',
    stageId: 2,
    code: 'STAGE 5 · PLATFORM & LABS',
    timeframe: { en: 'Month 3', vi: 'Tháng 3' },
    title: { en: 'Security, AI Harness, Web, OS, Embedded & Game', vi: 'Bảo mật, Tác tử AI, Web, HĐH, Nhúng & Game' },
    goal: {
      en: 'Connect pure Rust cores to real domains: OSWE/OSCP security, Axum/WASM, no_std MMIO, ECS, and Trading.',
      vi: 'Áp dụng lõi thuần túy sang Web Axum, OS/Network, Nhúng no_std, ECS Game và Sổ lệnh.',
    },
    checkpoint: {
      en: 'Complete your chosen Stage II branch before entering Track A–H.',
      vi: 'Hoàn thành nhánh Stage II tương ứng trước khi vào chuyên sâu Chủ đề 22–31.',
    },
    chapterId: 'ch56',
  },
  {
    stage: '6',
    stageId: 3,
    code: 'STAGE 6 · SPECIALIST CAPSTONES',
    timeframe: { en: 'Months 4+', vi: 'Tháng 4+' },
    title: { en: 'Pick ONE Track (A–H) & Ship Deterministic Capstones', vi: 'Chọn MỘT Nhánh (A–H) & Hoàn tất Đại dự án' },
    goal: {
      en: 'Master one frontier track end-to-end: HFT (ch85), Agent Harness (ch91), Micro-LLM (ch97), Red Team II (ch112), or Studio (ch120).',
      vi: 'Đi trọn một nhánh mũi nhọn: HFT (ch85), Agent (ch91), Micro-LLM (ch97), Red Team II (ch112), hoặc Studio (ch120).',
    },
    checkpoint: {
      en: 'Run `cargo test --workspace` with 2,559 passing tests and 0 warnings.',
      vi: 'Chạy `cargo test --workspace` đạt 2.559 test xanh, 0 cảnh báo clippy.',
    },
    chapterId: 'ch120',
  },
];

export const ANTI_BURNOUT_RULES: BilingualText[] = [
  {
    en: '1. Complete Chapters 01–30 sequentially. Skipping Ownership or Lifetimes stalls every system chapter later.',
    vi: '1. Học tuần tự Chương 01–30. Nhảy cóc Sở hữu hay Vòng đời sẽ khiến mọi chương hệ thống phía sau tắc nghẽn.',
  },
  {
    en: '2. Let `rustc` reject your code and read error codes (`E0382`, `E0502`, `E0597`) instead of guessing fixes.',
    vi: '2. Đọc thẳng mã lỗi `rustc` (`E0382`, `E0502`, `E0597`) để hiểu nguyên nhân gốc thay vì thử mò.',
  },
  {
    en: '3. Use `.clone()` first while modeling domain logic. Optimize into `&T` borrows and lifetimes after tests pass.',
    vi: '3. Dùng `.clone()` trước để chạy đúng logic; tối ưu sang `&T` và lifetime sau khi kiểm thử đã xanh.',
  },
  {
    en: '4. Pick ONE Track (A–H) at a time after Stage I. Do not read eight frontier tracks simultaneously.',
    vi: '4. Chỉ chọn MỘT nhánh (A–H) tại một thời điểm sau Chặng I. Không đọc song song tám nhánh.',
  },
  {
    en: '5. Verify every mental model by running `cargo test -p chNN` rather than relying on memory.',
    vi: '5. Kiểm chứng mọi kiến thức bằng lệnh `cargo test -p chNN` thay vì chỉ đọc lướt lý thuyết.',
  },
];

export const RUST_RESOURCES: RustResourceEntry[] = [
  {
    id: 'rust-book',
    title: 'The Rust Programming Language',
    url: 'https://doc.rust-lang.org/book/',
    category: 'core',
    level: 'beginner',
    tracks: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'],
    summary: {
      en: 'Official Rust Book covering syntax, ownership, generics, concurrency, and smart pointers.',
      vi: 'Sách chính thức của đội ngũ Rust bao quát cú pháp, ownership, generic và đa luồng.',
    },
    whyItMatters: {
      en: 'Best English reference right after finishing Stage I (Ch 01–30).',
      vi: 'Tài liệu tiếng Anh chuẩn mực để đối chiếu ngay sau Chặng I.',
    },
    relatedChapterId: 'ch06',
  },
  {
    id: 'rust-book-brown',
    title: 'Rust Book Experiment (Aquascope Permissions)',
    url: 'https://rust-book.cs.brown.edu/',
    category: 'core',
    level: 'beginner',
    tracks: ['A', 'D', 'H'],
    summary: {
      en: 'Interactive edition by Brown University showing Read/Write/Own permission flow on each line.',
      vi: 'Phiên bản tương tác của ĐH Brown vẽ trực tiếp quyền Read/Write/Own từng dòng mã.',
    },
    whyItMatters: {
      en: 'Directly reinforces the visual Borrow Checker intuition taught in Ch 06–08.',
      vi: 'Củng cố trực giác Borrow Checker ở Chương 06–08.',
    },
    relatedChapterId: 'ch07',
  },
  {
    id: 'rust-by-example',
    title: 'Rust by Example',
    url: 'https://doc.rust-lang.org/rust-by-example/',
    category: 'core',
    level: 'beginner',
    tracks: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'],
    summary: {
      en: 'Runnable code snippets illustrating standard library traits, macros, and error handling.',
      vi: 'Tập hợp ví dụ chạy ngay minh họa trait, macro và xử lý lỗi chuẩn.',
    },
    whyItMatters: {
      en: 'Fast syntax lookup paired with the interactive Rust Playground.',
      vi: 'Tra cứu cú pháp nhanh và chạy thử trực tiếp.',
    },
    relatedChapterId: 'ch11',
  },
  {
    id: 'rust-playground',
    title: 'Official Rust Playground',
    url: 'https://play.rust-lang.org/',
    category: 'core',
    level: 'beginner',
    tracks: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'],
    summary: {
      en: 'Browser compiler running Rust 2024 stable/nightly snippets without local installation.',
      vi: 'Trình biên dịch Rust 2024 trực tuyến chạy không cần cài máy.',
    },
    whyItMatters: {
      en: 'Integrated directly into our Rust Lab and every runnable chapter code block.',
      vi: 'Được tích hợp thẳng vào Phòng Lab và từng khối mã trong giáo trình.',
    },
    relatedChapterId: 'ch02',
  },
  {
    id: 'dmmf',
    title: 'Domain Modeling Made Functional (Scott Wlaschin)',
    url: 'https://pragprog.com/titles/swdddf/domain-modeling-made-functional/',
    category: 'fp-types',
    level: 'intermediate',
    tracks: ['A', 'E', 'H'],
    summary: {
      en: 'Uses algebraic data types and pipelines to make illegal business states unrepresentable.',
      vi: 'Dùng kiểu dữ liệu đại số và pipeline để biến trạng thái sai thành không thể biểu diễn.',
    },
    whyItMatters: {
      en: 'Core theoretical foundation for Chapter 20 and Track H Pure Core architecture.',
      vi: 'Nền tảng trực tiếp cho Chương 20 và toàn bộ Nhánh H.',
    },
    relatedChapterId: 'ch20',
  },
  {
    id: 'fantasy-land',
    title: 'Fantasy Land Algebraic Specification',
    url: 'https://github.com/fantasyland/fantasy-land',
    category: 'fp-types',
    level: 'advanced',
    tracks: ['H'],
    summary: {
      en: 'Formal hierarchy and equational laws for 24 algebraic structures from Setoid to Profunctor.',
      vi: 'Đặc tả chuẩn và luật đẳng thức cho 24 cấu trúc đại số từ Setoid đến Profunctor.',
    },
    whyItMatters: {
      en: 'Mapped 1-to-1 to Rust standard traits and verified runnable tests in Appendix A.',
      vi: 'Được ánh xạ 1-1 sang Rust và kiểm chứng bằng test trong Phụ lục A.',
    },
    relatedChapterId: 'phu-luc-a',
  },
  {
    id: 'tokio-docs',
    title: 'Tokio Asynchronous Runtime',
    url: 'https://tokio.rs/tokio/tutorial',
    category: 'systems-async',
    level: 'intermediate',
    tracks: ['A', 'E'],
    summary: {
      en: 'Production async runtime powering tasks, bounded mpsc channels, and epoll/kqueue I/O.',
      vi: 'Runtime bất đồng bộ sản xuất cho task, kênh mpsc và epoll/kqueue I/O.',
    },
    whyItMatters: {
      en: 'Next step after building async loops and actors in Chapters 49–54.',
      vi: 'Bước nối tiếp cho Chương 49–54.',
    },
    relatedChapterId: 'ch49',
  },
  {
    id: 'axum-docs',
    title: 'Axum Ergonomic Web Framework',
    url: 'https://docs.rs/axum/latest/axum/',
    category: 'systems-async',
    level: 'intermediate',
    tracks: ['A'],
    summary: {
      en: 'Type-safe HTTP routing, extractors, and shared state built on Tower and Hyper.',
      vi: 'Định tuyến HTTP, bộ trích xuất và trạng thái chia sẻ an toàn kiểu trên Tower/Hyper.',
    },
    whyItMatters: {
      en: 'Used directly in workspace crate `ch61_axum` for Backend Web development.',
      vi: 'Dùng trực tiếp trong crate `ch61_axum` ở Chương 61.',
    },
    relatedChapterId: 'ch61',
  },
  {
    id: 'embedded-rust-book',
    title: 'The Embedded Rust Book',
    url: 'https://docs.rust-embedded.org/book/',
    category: 'embedded-hw',
    level: 'intermediate',
    tracks: ['D'],
    summary: {
      en: 'Zero-heap `no_std` programming, MMIO register safety, and HAL typestates on microcontrollers.',
      vi: 'Lập trình `no_std` không Heap, thanh ghi MMIO và typestate cho vi điều khiển.',
    },
    whyItMatters: {
      en: 'Direct companion to Chapter 66 (`no_std` on 32 KB RAM chips).',
      vi: 'Tài liệu nền của Chương 66.',
    },
    relatedChapterId: 'ch66',
  },
  {
    id: 'rhdl',
    title: 'RHDL — Digital Hardware Design in Rust',
    url: 'https://github.com/samitbasu/rhdl',
    category: 'embedded-hw',
    level: 'advanced',
    tracks: ['B', 'D'],
    summary: {
      en: 'Write cycle-accurate FPGA digital circuits and logic gates as strongly typed Rust code.',
      vi: 'Thiết kế mạch phần cứng số FPGA chính xác từng xung nhịp bằng hệ thống kiểu Rust.',
    },
    whyItMatters: {
      en: 'Basis for Chapter 67 (Digital Logic) and Chapter 79 (FPGA for Trading).',
      vi: 'Cơ sở cho Chương 67 và Chương 79.',
    },
    relatedChapterId: 'ch79',
  },
  {
    id: 'leetcpu-gpu',
    title: 'LeetCPU & LeetGPU Hardware Challenges',
    url: 'https://www.leetgpu.com/',
    category: 'embedded-hw',
    level: 'advanced',
    tracks: ['B', 'D', 'F'],
    summary: {
      en: '22 CPU pipeline/cache problems and 99 GPU SIMT/memory-coalescing challenges.',
      vi: '22 bài tối ưu CPU cache/SIMD và 99 thử thách GPU SIMT.',
    },
    whyItMatters: {
      en: 'Mapped and modeled in pure Rust in Chapters 80 and 81.',
      vi: 'Được mô hình hóa bằng Rust thuần trong Chương 80–81.',
    },
    relatedChapterId: 'ch80',
  },
  {
    id: 'alloy-rs',
    title: 'Alloy — High-Performance Ethereum Rust Toolkit',
    url: 'https://github.com/alloy-rs/alloy',
    category: 'blockchain-hft',
    level: 'advanced',
    tracks: ['C'],
    summary: {
      en: 'Modern Ethereum ABI, RLP, Keccak-256, and EIP-1559 transaction library in Rust.',
      vi: 'Thư viện Rust hiện đại cho ABI, RLP, Keccak-256 và giao dịch EIP-1559.',
    },
    whyItMatters: {
      en: 'Follow-up after implementing Ethereum primitives from scratch in Chapter 73.',
      vi: 'Đọc nối tiếp sau khi tự cài đặt lớp mã hóa Ethereum ở Chương 73.',
    },
    relatedChapterId: 'ch73',
  },
  {
    id: 'openalgo-learn',
    title: 'OpenAlgo Learn Curriculum',
    url: 'https://www.openalgo.in/learn',
    category: 'blockchain-hft',
    level: 'intermediate',
    tracks: ['B'],
    summary: {
      en: 'Technical indicators, Options Greeks, statistical arbitrage, and lookahead prevention.',
      vi: 'Phân tích kỹ thuật, Options Greeks, chênh lệch thống kê và bẫy nhìn trộm tương lai.',
    },
    whyItMatters: {
      en: 'All programmable modules are translated into pure Rust invariants in Chapters 82–84.',
      vi: 'Nền tảng toán và bất biến của Chương 82–84.',
    },
    relatedChapterId: 'ch82',
  },
  {
    id: 'llms-from-scratch',
    title: 'Modern Transformer & RLVR Architecture Specs',
    url: 'https://github.com/rasbt/LLMs-from-scratch',
    category: 'ai-agents',
    level: 'advanced',
    tracks: ['F'],
    summary: {
      en: 'Byte-BPE, RoPE, SwiGLU, GQA, MLA, MoE, PagedAttention, LoRA, DPO, and GRPO.',
      vi: 'Byte-BPE, RoPE, SwiGLU, GQA, MLA, MoE, PagedAttention, LoRA, DPO và GRPO.',
    },
    whyItMatters: {
      en: 'Clean-room reimplemented from zero in pure std Rust across Chapters 92–97.',
      vi: 'Cài đặt sạch hoàn toàn bằng Rust 2024 thuần std ở Chương 92–97.',
    },
    relatedChapterId: 'ch97',
  },
  {
    id: 'opencode-pi',
    title: 'OpenCode, Rune, Pi & OpenDesign Architectures',
    url: 'https://github.com/anomalyco/opencode',
    category: 'ai-agents',
    level: 'advanced',
    tracks: ['E', 'H'],
    summary: {
      en: 'CQRS EventLog, Policy lattices, Hashline atomic edits, SessionTree JSONL, and Huet Zippers.',
      vi: 'CQRS EventLog, lưới Policy, vá Hashline nguyên tử, SessionTree JSONL và Huet Zipper.',
    },
    whyItMatters: {
      en: 'Distilled into deterministic Functional Core / Imperative Shell crates in Ch 113–120.',
      vi: 'Chưng cất thành Lõi Thuần Hàm chuẩn mực ở Chủ đề 30 (Ch 113–120).',
    },
    relatedChapterId: 'ch120',
  },
  {
    id: 'agent-harness-course',
    title: 'Agent Harness Course — 15 Modules (jiminelee, MIT)',
    url: 'https://jiminelee.github.io/agent-harness-course/',
    category: 'ai-agents',
    level: 'intermediate',
    tracks: ['E'],
    summary: {
      en: 'Step-by-step curriculum from M00 Baseline to M14 Production: Tool Loop, Context Pinning, Planning, Parallelism, HITL, Tracing, Cost, Cache, and MCP.',
      vi: 'Khóa học từ M00 Baseline tới M14 Sản xuất: Vòng lặp tool, Ghim ngữ cảnh, Lập kế hoạch, Semaphore, HITL, Trace, Chi phí, Cache & MCP.',
    },
    whyItMatters: {
      en: 'Converted cleanly 100% into zero-dependency Rust 2024 pure-std crates across Topic 31 (Ch 121–124).',
      vi: 'Đã chuyển thể 100% sang Rust 2024 thuần std không crate ngoài ở Chủ đề 31 (Ch 121–124).',
    },
    relatedChapterId: 'ch124',
  },
  {
    id: 'rustonomicon',
    title: 'The Rustonomicon (Dark Arts of Unsafe Rust)',
    url: 'https://doc.rust-lang.org/nomicon/',
    category: 'security',
    level: 'advanced',
    tracks: ['D', 'G'],
    summary: {
      en: 'Subtyping, aliasing models, FFI boundaries, drop check, and raw pointer invariants.',
      vi: 'Mô hình con trỏ thô, FFI, Drop Check và bất biến an toàn khi dùng `unsafe`.',
    },
    whyItMatters: {
      en: 'Essential companion to Chapters 38–39 and memory exploit analysis in Chapter 98.',
      vi: 'Tài liệu bổ trợ cho Chương 38–39 và phòng lab nhị phân Chương 98.',
    },
    relatedChapterId: 'ch39',
  },
  {
    id: 'first-cvss',
    title: 'FIRST.org CVSS v3.1 Specification',
    url: 'https://www.first.org/cvss/v3.1/specification-document',
    category: 'security',
    level: 'intermediate',
    tracks: ['G'],
    summary: {
      en: 'Exact mathematical scoring formulas and Roundup function for security vulnerability severity.',
      vi: 'Công thức chuẩn xác và hàm Roundup tính điểm nghiêm trọng lỗ hổng CVSS v3.1.',
    },
    whyItMatters: {
      en: 'Implemented cleanly with deterministic reporting gates in Chapters 111–112.',
      vi: 'Được cài đặt đúng công thức appendix A trong Chương 111–112.',
    },
    relatedChapterId: 'ch111',
  },
];

export type { TrackId };
