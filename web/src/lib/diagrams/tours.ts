import type { BilingualText, DiagramKind } from '../curriculum/types';

export interface IsoTourBeat {
  id: string;
  tag: string;
  cmd: string;
  durationMs: number;
  caption: BilingualText;
}

export const ISO_TOURS: Record<DiagramKind, IsoTourBeat[]> = {
  'memory-stack-heap': [
    {
      id: 'mem-init',
      tag: 'Stack LIFO',
      cmd: 'reset',
      durationMs: 2200,
      caption: {
        vi: 'Stack lưu khung cố định (`i32`, `bool`). `title: String` giữ con trỏ tới Heap `0xA1`.',
        en: 'Stack holds fixed frames (`i32`, `bool`). `title: String` points to Heap `0xA1`.',
      },
    },
    {
      id: 'mem-alloc',
      tag: 'Heap Alloc',
      cmd: 'alloc buf Rust 2024',
      durationMs: 2400,
      caption: {
        vi: 'Cấp phát động `buf: String` tạo khối `0xA2` trên Heap và đẩy mô tả 24B lên Stack.',
        en: 'Dynamic allocation creates Heap block `0xA2` and pushes a 24B descriptor onto Stack.',
      },
    },
    {
      id: 'mem-let',
      tag: 'Copy Slot',
      cmd: 'let score:i32 = 99',
      durationMs: 2200,
      caption: {
        vi: 'Số nguyên `score: i32` nằm gọn trên Stack, không cần trỏ sang Heap.',
        en: 'Fixed scalar `score: i32` lives directly on the Stack without Heap indirection.',
      },
    },
    {
      id: 'mem-drop',
      tag: 'RAII Drop',
      cmd: 'drop buf',
      durationMs: 2500,
      caption: {
        vi: 'Khi `buf` rời scope, Rust tự giải phóng khối `0xA2` (không cần GC).',
        en: 'Dropping `buf` frees Heap `0xA2` deterministically with zero garbage collector.',
      },
    },
  ],
  'ownership-move': [
    {
      id: 'own-init',
      tag: 'Single Owner',
      cmd: 'reset',
      durationMs: 2100,
      caption: {
        vi: 'Mỗi vùng nhớ Heap chỉ thuộc 1 chủ sở hữu (`s1 -> 0xA1`).',
        en: 'One Heap buffer has exactly one active owner (`s1 -> 0xA1`).',
      },
    },
    {
      id: 'own-move',
      tag: 'Move Ptr',
      cmd: 'move s1 s2',
      durationMs: 2400,
      caption: {
        vi: 'Gán `s2 = s1` chuyển quyền sở hữu sang `s2`. Rust vô hiệu hóa `s1` ngay.',
        en: 'Assigning `s2 = s1` moves ownership to `s2`. Rust invalidates `s1` immediately.',
      },
    },
    {
      id: 'own-e0382',
      tag: 'E0382 Trap',
      cmd: 'use s1',
      durationMs: 2600,
      caption: {
        vi: 'Đọc `s1` sau Move bị chặn bằng lỗi `E0382` để ngăn lỗi giải phóng kép (Double Free).',
        en: 'Using moved `s1` raises `E0382`, preventing double-free bugs at compile time.',
      },
    },
    {
      id: 'own-clone',
      tag: 'Deep Clone',
      cmd: 'clone s2 s3',
      durationMs: 2600,
      caption: {
        vi: 'Gọi `.clone()` nhân bản vùng nhớ `0xA2` mới. Cả `s2` và `s3` đều hợp lệ.',
        en: 'Calling `.clone()` allocates a fresh Heap buffer `0xA2`. Both `s2` and `s3` work.',
      },
    },
  ],
  'borrow-checker': [
    {
      id: 'bc-init',
      tag: 'Shared Read',
      cmd: 'reset',
      durationMs: 2000,
      caption: {
        vi: 'Mượn bất biến `r1: &s1` cho phép đọc an toàn mà không lấy quyền sở hữu.',
        en: 'Shared borrow `r1: &s1` reads safely without taking ownership.',
      },
    },
    {
      id: 'bc-two-readers',
      tag: 'Multiple &T',
      cmd: 'borrow &s1',
      durationMs: 2200,
      caption: {
        vi: 'Nhiều tham chiếu `&T` có thể cùng tồn tại đồng thời vì dữ liệu không đổi.',
        en: 'Multiple `&T` readers coexist safely because shared data stays immutable.',
      },
    },
    {
      id: 'bc-conflict',
      tag: 'E0502 Conflict',
      cmd: 'borrow &mut s1',
      durationMs: 2600,
      caption: {
        vi: 'Mở `&mut s1` khi `&T` đang sống vi phạm luật Aliasing XOR Mutability (`E0502`).',
        en: 'Requesting `&mut s1` while `&T` lives triggers `E0502` (Aliasing XOR Mutability).',
      },
    },
    {
      id: 'bc-release',
      tag: 'NLL Release',
      cmd: 'release',
      durationMs: 2000,
      caption: {
        vi: 'NLL kết thúc toàn bộ `&T` ngay sau lần dùng cuối. Chủ sở hữu mở khóa.',
        en: 'Non-Lexical Lifetimes drop unused `&T` early, unlocking the owner.',
      },
    },
    {
      id: 'bc-mut',
      tag: 'Exclusive &mut',
      cmd: 'borrow &mut s1',
      durationMs: 2600,
      caption: {
        vi: 'Không còn người đọc: `&mut s1` độc quyền ghi dữ liệu không lo data race.',
        en: 'Zero readers remain: exclusive `&mut s1` mutates data free of data races.',
      },
    },
  ],
  'lifetimes-nll': [
    {
      id: 'lt-valid',
      tag: 'Valid Scope',
      cmd: 'reset',
      durationMs: 2200,
      caption: {
        vi: 'Chủ sở hữu `x` (`\'b`) sống tối thiểu bằng tham chiếu `r` (`\'a`). Tham chiếu an toàn.',
        en: 'Owner `x` (`\'b`) outlives reference `r` (`\'a`). Reference stays valid.',
      },
    },
    {
      id: 'lt-shrink',
      tag: 'E0597 Dangling',
      cmd: 'scope shrink',
      durationMs: 2800,
      caption: {
        vi: '`x` bị `drop` ở dòng 6 trước khi `r` kết thúc ở dòng 10 $\\rightarrow$ `E0597`.',
        en: 'Owner `x` drops at line 6 while `r` lives until line 10 $\\rightarrow$ `E0597`.',
      },
    },
    {
      id: 'lt-expand',
      tag: 'Fix Outlives',
      cmd: 'scope expand',
      durationMs: 2400,
      caption: {
        vi: 'Mở rộng scope chủ sở hữu `\'b` phủ hết `\'a` (hoặc trả về sở hữu) để biên dịch sạch.',
        en: 'Extend owner lifetime `\'b` to cover `\'a` (or return owned data) to compile cleanly.',
      },
    },
  ],
  'iterator-fp': [
    {
      id: 'fp-init',
      tag: 'Lazy Chain',
      cmd: 'reset',
      durationMs: 2100,
      caption: {
        vi: 'Bộ lặp `.iter().filter().map()` lười biếng: chỉ chạy khi `.collect()` kéo giá trị.',
        en: 'Iterator adapters stay lazy until `.collect()` pulls values step by step.',
      },
    },
    {
      id: 'fp-filter',
      tag: 'Toggle Filter',
      cmd: 'pipe filter',
      durationMs: 2300,
      caption: {
        vi: 'Tắt `filter()` cho mọi phần tử đi qua `map(*10)` mà không cấp phát mảng trung gian.',
        en: 'Toggling `filter()` passes all items straight into `map(*10)` with zero extra allocations.',
      },
    },
    {
      id: 'fp-err',
      tag: 'Short-Circuit',
      cmd: 'pipe toggle-err',
      durationMs: 2800,
      caption: {
        vi: 'Mô hình hai đường ray: gặp `Err("ParseErr")` lập tức rẽ nhánh và dừng phần tử sau.',
        en: 'Two-track Railway: `Err("ParseErr")` diverts immediately and halts downstream items.',
      },
    },
  ],
  'async-actor-system': [
    {
      id: 'async-init',
      tag: 'Bounded mpsc',
      cmd: 'reset',
      durationMs: 2100,
      caption: {
        vi: 'Kênh `mpsc(3)` giới hạn sức chứa giúp Actor không làm tràn RAM.',
        en: 'Bounded `mpsc(3)` channel protects Actor mailboxes from unbounded memory growth.',
      },
    },
    {
      id: 'async-send1',
      tag: 'Enqueue 2/3',
      cmd: 'send req#2',
      durationMs: 1800,
      caption: {
        vi: 'Task đẩy `req#2` vào hàng đợi không khóa (`2/3` ô đã dùng).',
        en: 'Producer task enqueues `req#2` (`2/3` slots occupied).',
      },
    },
    {
      id: 'async-send2',
      tag: 'Queue Full 3/3',
      cmd: 'send req#3',
      durationMs: 1800,
      caption: {
        vi: 'Đệm đạt ngưỡng `3/3`. Hàng đợi đầy sẵn sàng kích hoạt áp lực ngược.',
        en: 'Buffer reaches `3/3` capacity, priming backpressure.',
      },
    },
    {
      id: 'async-bp',
      tag: 'Backpressure',
      cmd: 'send req#4',
      durationMs: 2600,
      caption: {
        vi: 'Gửi thêm `req#4` kích hoạt `CHANNEL_FULL`: tạm dừng sender cho tới khi consumer rút tin.',
        en: 'Sending `req#4` triggers `CHANNEL_FULL`: backpressure pauses producer until consumer polls.',
      },
    },
    {
      id: 'async-poll',
      tag: 'Actor::poll()',
      cmd: 'poll',
      durationMs: 2400,
      caption: {
        vi: 'Executor gọi `poll()` rút tin đầu hàng đợi và giải phóng áp lực ngược.',
        en: 'Executor calls `poll()`, drains one queued message, and clears backpressure.',
      },
    },
  ],
  'agent-pure-core': [
    {
      id: 'core-init',
      tag: 'Pure + Shell',
      cmd: 'reset',
      durationMs: 2100,
      caption: {
        vi: 'Lõi thuần hàm tính `step(S, E) -> (S\', Vec<Effect>)`; Vỏ ngoài kiểm soát tác dụng phụ.',
        en: 'Pure core computes `step(S, E) -> (S\', Vec<Effect>)`; Shell gates side effects.',
      },
    },
    {
      id: 'core-step',
      tag: 'Merkle Step',
      cmd: 'step ApplyPatch',
      durationMs: 2400,
      caption: {
        vi: 'Sự kiện mới cập nhật nhật ký bất biến và băm Merkle tất định.',
        en: 'Event transitions state deterministically and commits a fresh Merkle snapshot.',
      },
    },
    {
      id: 'core-deny',
      tag: 'Policy Deny',
      cmd: 'policy deny',
      durationMs: 2200,
      caption: {
        vi: 'Đặt giàn `Policy` về `Deny` (`Allow < Ask < Deny`) để khóa hành động nguy hiểm.',
        en: 'Setting Policy lattice to `Deny` locks all external side-effect execution.',
      },
    },
    {
      id: 'core-blocked',
      tag: 'Guard Active',
      cmd: 'step RunShell',
      durationMs: 2500,
      caption: {
        vi: 'Vỏ mệnh lệnh chặn `RunShell`: 0 hiệu ứng đĩa được thực thi.',
        en: 'Imperative Shell rejects `RunShell`: zero disk effects leak.',
      },
    },
    {
      id: 'core-rollback',
      tag: 'Merkle Revert',
      cmd: 'rollback',
      durationMs: 2500,
      caption: {
        vi: '`rollback` tua trạng thái về ảnh chụp Merkle trước đó một cách tất định.',
        en: '`rollback` rewinds state deterministically to the prior Merkle snapshot.',
      },
    },
  ],
};
