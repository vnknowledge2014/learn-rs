import type { QuizDef } from './types';

export const QUIZZES: QuizDef[] = [
  {
    id: 'quiz-foundations',
    stage: 1,
    title: {
      en: 'Checkpoint 1 · Computing & Rust Basics',
      vi: 'Kiểm tra 1 · Nền tảng Máy tính & Rust Cơ bản',
    },
    description: {
      en: 'Verify Stack vs Heap, immutability, and expression return rules across Chapters 01–05.',
      vi: 'Kiểm chứng hiểu biết về Stack vs Heap, bất biến mặc định và biểu thức từ Chương 01–05.',
    },
    relatedChapterId: 'ch05',
    questions: [
      {
        id: 'q1-1',
        kind: 'choice',
        prompt: {
          en: 'Why does `let x = 5; x = 6;` fail to compile in Rust?',
          vi: 'Vì sao lệnh `let x = 5; x = 6;` báo lỗi biên dịch trong Rust?',
        },
        options: [
          { en: 'Variables are immutable by default unless declared with `mut`.', vi: 'Biến mặc định là bất biến trừ khi thêm từ khóa `mut`.' },
          { en: 'Integers live on the Heap and require `.clone()`.', vi: 'Số nguyên nằm trên Heap và cần `.clone()`.' },
          { en: 'Statements cannot assign integers without a semicolon.', vi: 'Câu lệnh không thể gán số nguyên.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Rust bindings default to immutable. Add `let mut x = 5;` to allow reassignment.',
          vi: 'Biến trong Rust mặc định bất biến. Thêm `mut` (`let mut x = 5;`) để cho phép gán lại.',
        },
      },
      {
        id: 'q1-2',
        kind: 'choice',
        prompt: {
          en: 'Which region stores fixed-size frames in LIFO order with nanosecond speed?',
          vi: 'Vùng nhớ nào lưu khung dữ liệu kích thước cố định theo thứ tự LIFO?',
        },
        options: [
          { en: 'The Stack', vi: 'Bộ nhớ Ngăn xếp (Stack)' },
          { en: 'The Heap', vi: 'Vùng nhớ tự do (Heap)' },
          { en: 'NVMe SSD storage', vi: 'Ổ cứng SSD' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'The Stack pushes and pops fixed-size frames in strict LIFO order.',
          vi: 'Stack đẩy và thu hồi các khung kích thước cố định theo nguyên tắc LIFO.',
        },
      },
      {
        id: 'q1-3',
        kind: 'input',
        prompt: {
          en: 'Which Cargo command builds and runs crate `ch05` inside `code/`?',
          vi: 'Gõ lệnh Cargo để biên dịch và chạy crate `ch05` trong thư mục `code/`?',
        },
        placeholder: 'cargo run -p ch05',
        acceptedPatterns: ['^\\s*cargo\\s+run\\s+-p\\s+ch05\\s*$'],
        exampleAnswer: 'cargo run -p ch05',
        explanation: {
          en: 'Run `cargo run -p ch05` to execute the Chapter 05 binary crate.',
          vi: 'Dùng `cargo run -p ch05` để biên dịch và chạy chương trình Chương 05.',
        },
      },
      {
        id: 'q1-4',
        kind: 'choice',
        prompt: {
          en: 'What makes `{ let y = 2; y + 3 }` evaluate to `5` instead of `()`?',
          vi: 'Điều gì khiến khối `{ let y = 2; y + 3 }` trả về `5` thay vì `()`?',
        },
        options: [
          { en: 'The final expression `y + 3` omits the trailing semicolon.', vi: 'Biểu thức cuối `y + 3` không có dấu chấm phẩy `;`.' },
          { en: 'Blocks automatically return the first variable.', vi: 'Khối lệnh luôn trả về biến đầu tiên.' },
          { en: 'The `let` statement returns an integer.', vi: 'Câu lệnh `let` tự trả về số nguyên.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Omitting `;` keeps `y + 3` as an expression whose value becomes the block result.',
          vi: 'Không đặt `;` biến `y + 3` thành biểu thức trả về ngầm định cho cả khối.',
        },
      },
    ],
  },
  {
    id: 'quiz-ownership',
    stage: 1,
    title: {
      en: 'Checkpoint 2 · Ownership, Borrowing & Lifetimes',
      vi: 'Kiểm tra 2 · Sở hữu, Vay mượn & Vòng đời',
    },
    description: {
      en: 'Test Move vs Copy, Aliasing XOR Mutability, lifetimes, and rustc error codes (Ch 06–12).',
      vi: 'Kiểm tra quy tắc Move/Copy, Độc quyền truy cập, Lifetime và mã lỗi rustc (Ch 06–12).',
    },
    relatedChapterId: 'ch08',
    questions: [
      {
        id: 'q2-1',
        kind: 'input',
        prompt: {
          en: 'Enter the `rustc` error code triggered when using a `String` after it moves (`E0xxx`).',
          vi: 'Nhập mã lỗi `rustc` khi dùng lại `String` sau khi đã Move (`E0xxx`):',
        },
        placeholder: 'E0382',
        acceptedPatterns: ['^\\s*E0382\\s*$'],
        exampleAnswer: 'E0382',
        explanation: {
          en: '`E0382` prevents double-free bugs by blocking access to moved values.',
          vi: '`E0382` (borrow of moved value) ngăn lỗi giải phóng hai lần ngay lúc biên dịch.',
        },
      },
      {
        id: 'q2-2',
        kind: 'choice',
        prompt: {
          en: 'Which rule defines Rust borrowing safety (`Aliasing XOR Mutability`)?',
          vi: 'Quy tắc nào mô tả đúng nguyên lý Độc quyền truy cập khi vay mượn?',
        },
        options: [
          { en: 'At any point, allow multiple `&T` OR one `&mut T`, never both.', vi: 'Tại một thời điểm: nhiều `&T` HOẶC duy nhất một `&mut T`, không bao giờ cả hai.' },
          { en: 'Allow two `&mut T` references if both are read-only.', vi: 'Cho phép hai `&mut T` nếu chỉ đọc.' },
          { en: 'Move ownership every time a function reads a `String`.', vi: 'Luôn Move quyền sở hữu mỗi khi đọc `String`.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Multiple readers (`&T`) or one exclusive writer (`&mut T`) prevents data races.',
          vi: 'Hoặc nhiều người đọc (`&T`), hoặc một người ghi độc quyền (`&mut T`) để chống xung đột dữ liệu.',
        },
      },
      {
        id: 'q2-3',
        kind: 'input',
        prompt: {
          en: 'Which `rustc` error code fires when borrowing `&mut x` while an immutable `&x` is still active?',
          vi: 'Mã lỗi `rustc` nào xuất hiện khi mượn `&mut x` trong lúc `&x` đang hoạt động?',
        },
        placeholder: 'E0502',
        acceptedPatterns: ['^\\s*E0502\\s*$'],
        exampleAnswer: 'E0502',
        explanation: {
          en: '`E0502` rejects simultaneous mutable and immutable borrows.',
          vi: '`E0502` chặn việc tồn tại đồng thời tham chiếu khả biến và bất biến.',
        },
      },
      {
        id: 'q2-4',
        kind: 'input',
        prompt: {
          en: 'Which `rustc` error code reports that a borrowed value does not live long enough (dangling reference)?',
          vi: 'Mã lỗi `rustc` nào báo biến cho mượn hết hạn trước tham chiếu (`borrowed value does not live long enough`)?',
        },
        placeholder: 'E0597',
        acceptedPatterns: ['^\\s*E0597\\s*$'],
        exampleAnswer: 'E0597',
        explanation: {
          en: '`E0597` stops dangling pointers when an inner owner drops before an outer reference.',
          vi: '`E0597` chặn con trỏ lơ lửng khi biến bên trong bị drop trước tham chiếu bên ngoài.',
        },
      },
      {
        id: 'q2-5',
        kind: 'choice',
        prompt: {
          en: 'What does `Null Pointer Optimization (NPO)` give to `Option<&T>`?',
          vi: 'Tối ưu hóa con trỏ rỗng (NPO) mang lại lợi ích gì cho `Option<&T>`?',
        },
        options: [
          { en: '`Option<&T>` uses 8 bytes (same as `&T`) by encoding `None` as address 0.', vi: '`Option<&T>` giữ đúng 8 byte vì mã hóa `None` thành địa chỉ 0.' },
          { en: 'It converts `&T` into `Box<T>` automatically.', vi: 'Tự chuyển `&T` thành `Box<T>`.' },
          { en: 'It disables lifetime checking on `Option`.', vi: 'Tắt kiểm tra vòng đời trên `Option`.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Because valid Rust references are never null, `Option<&T>` requires zero extra tag bytes.',
          vi: 'Tham chiếu hợp lệ không bao giờ rỗng, nên `Option<&T>` dùng luôn bit 0 cho `None`.',
        },
      },
    ],
  },
  {
    id: 'quiz-fp',
    stage: 1,
    title: {
      en: 'Checkpoint 3 · Functional Programming & Types',
      vi: 'Kiểm tra 3 · Lập trình hàm & Mô hình hóa bằng Kiểu',
    },
    description: {
      en: 'Verify pure functions, Iterator pipelines, Semigroup/Monoid laws, Monad `and_then`, and Typestate (Ch 13–20).',
      vi: 'Kiểm tra hàm thuần túy, Iterator, luật Monoid, `and_then` và Typestate (Ch 13–20).',
    },
    relatedChapterId: 'ch20',
    questions: [
      {
        id: 'q3-1',
        kind: 'choice',
        prompt: {
          en: 'Which two properties must every `Monoid` satisfy?',
          vi: 'Một `Monoid` (Vị nhóm) bắt buộc phải thỏa mãn hai điều kiện nào?',
        },
        options: [
          { en: 'An associative combine operation AND an identity element (`empty`).', vi: 'Phép gộp có tính kết hợp VÀ có phần tử đơn vị (`empty`).' },
          { en: 'Commutativity AND an inverse element.', vi: 'Tính giao hoán VÀ phần tử nghịch đảo.' },
          { en: 'Only `PartialEq` without associativity.', vi: 'Chỉ cần `PartialEq`, không cần kết hợp.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'A Monoid is a Semigroup (associative `combine`) plus an identity element `empty`.',
          vi: 'Vị nhóm (Monoid) = Nửa nhóm (tính kết hợp) + phần tử đơn vị `empty`.',
        },
      },
      {
        id: 'q3-2',
        kind: 'choice',
        prompt: {
          en: 'In standard Rust, which method acts as Monad `bind` / `flatMap` on `Option` and `Result`?',
          vi: 'Trong thư viện chuẩn Rust, phương thức nào đóng vai trò Monad `bind` trên `Option` và `Result`?',
        },
        options: [
          { en: '`and_then`', vi: '`and_then`' },
          { en: '`unwrap_or`', vi: '`unwrap_or`' },
          { en: '`inspect`', vi: '`inspect`' },
        ],
        correctIndex: 0,
        explanation: {
          en: '`Option::and_then` and `Result::and_then` chain fallible steps without nesting.',
          vi: '`and_then` nối các phép biến đổi có thể lỗi mà không làm lồng `Result<Result<...>>`.',
        },
      },
      {
        id: 'q3-3',
        kind: 'choice',
        prompt: {
          en: 'How does the `Typestate` pattern prevent invalid state transitions?',
          vi: 'Mẫu `Typestate` ngăn chuyển trạng thái sai bằng cách nào?',
        },
        options: [
          { en: 'It encodes states as distinct generic type parameters checked at compile time.', vi: 'Mã hóa trạng thái thành tham số kiểu riêng để `rustc` chặn chuyển sai ngay khi biên dịch.' },
          { en: 'It logs warnings at runtime when a field is `None`.', vi: 'In cảnh báo khi chạy nếu trường bị `None`.' },
          { en: 'It stores all states in a string hash map.', vi: 'Lưu toàn bộ trạng thái trong `HashMap<String, String>`.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Methods consume `Order<Draft>` and return `Order<Paid>`, making illegal calls uncompilable.',
          vi: 'Hàm tiêu thụ `Order<Draft>` và trả về `Order<Paid>` nên mọi lệnh sai bị `rustc` chặn đứng.',
        },
      },
      {
        id: 'q3-4',
        kind: 'choice',
        prompt: {
          en: 'Which closure trait consumes captured ownership and runs at most once?',
          vi: 'Trait closure nào tiêu thụ quyền sở hữu biến bắt giữ và chỉ chạy tối đa một lần?',
        },
        options: [
          { en: '`FnOnce`', vi: '`FnOnce`' },
          { en: '`Fn`', vi: '`Fn`' },
          { en: '`FnMut`', vi: '`FnMut`' },
        ],
        correctIndex: 0,
        explanation: {
          en: '`FnOnce` takes `self` by value and moves captured owned values out.',
          vi: '`FnOnce` nhận `self` theo giá trị nên chỉ gọi được một lần.',
        },
      },
    ],
  },
  {
    id: 'quiz-dsa-db',
    stage: 2,
    title: {
      en: 'Checkpoint 4 · Macros, DSA & Storage Engines',
      vi: 'Kiểm tra 4 · Macro, Cấu trúc Dữ liệu & Lõi CSDL',
    },
    description: {
      en: 'Test smart pointers, Big-O, Slotted-Page, WAL, LSM-Tree, and MVCC (Ch 21–36).',
      vi: 'Kiểm tra con trỏ thông minh, Big-O, Slotted-Page, WAL, LSM-Tree và MVCC (Ch 21–36).',
    },
    relatedChapterId: 'ch36',
    questions: [
      {
        id: 'q4-1',
        kind: 'choice',
        prompt: {
          en: 'Why do `Rc<T>` and `RefCell<T>` pair together in single-threaded graphs?',
          vi: 'Vì sao `Rc<T>` thường đi cùng `RefCell<T>` trong cấu trúc dữ liệu đơn luồng?',
        },
        options: [
          { en: '`Rc<T>` shares ownership; `RefCell<T>` adds runtime-checked interior mutability.', vi: '`Rc<T>` chia sẻ quyền sở hữu; `RefCell<T>` bổ sung khả biến nội tại kiểm tra lúc chạy.' },
          { en: '`Rc<T>` shares across threads automatically.', vi: '`Rc<T>` tự động an toàn đa luồng.' },
          { en: '`RefCell<T>` bypasses drop cleanup.', vi: '`RefCell<T>` bỏ qua việc dọn bộ nhớ.' },
        ],
        correctIndex: 0,
        explanation: {
          en: '`Rc` alone only allows immutable sharing; `RefCell` restores mutation inside.',
          vi: '`Rc` chỉ cho mượn `&T`; kết hợp `RefCell` cho phép mượn `&mut T` có kiểm tra lúc chạy.',
        },
      },
      {
        id: 'q4-2',
        kind: 'choice',
        prompt: {
          en: 'What is the core job of a Write-Ahead Log (WAL) in a storage engine?',
          vi: 'Vai trò cốt lõi của Write-Ahead Log (WAL) trong động cơ lưu trữ là gì?',
        },
        options: [
          { en: 'Append every mutation sequentially to disk before modifying in-memory pages.', vi: 'Ghi nối tiếp thay đổi xuống đĩa trước khi cập nhật cấu trúc trên RAM để phục hồi khi mất điện.' },
          { en: 'Compress cold SSTable files on read.', vi: 'Nén tệp SSTable khi đọc dữ liệu.' },
          { en: 'Replace B+ Tree leaf pointers.', vi: 'Thay thế hoàn toàn chỉ mục B+ Tree.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Sequential WAL appends guarantee durability even if the process crashes mid-write.',
          vi: 'Ghi tuần tự xuống WAL đảm bảo độ bền dữ liệu khi sập nguồn đột ngột.',
        },
      },
      {
        id: 'q4-3',
        kind: 'choice',
        prompt: {
          en: 'In an LSM-Tree, what happens when the in-memory `MemTable` fills up?',
          vi: 'Trong LSM-Tree, điều gì xảy ra khi `MemTable` trên RAM đầy?',
        },
        options: [
          { en: 'It freezes and flushes sorted key-values into an immutable `SSTable` on disk.', vi: 'Nó đóng băng và xả danh sách khóa đã sắp xếp xuống đĩa thành `SSTable` bất biến.' },
          { en: 'It drops the oldest keys silently.', vi: 'Nó âm thầm xóa các khóa cũ nhất.' },
          { en: 'It rewrites the entire database file in-place.', vi: 'Nó ghi đè tại chỗ toàn bộ tệp CSDL.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Turning random writes into sequential MemTable->SSTable flushes maximizes write throughput.',
          vi: 'Biến ghi ngẫu nhiên thành ghi tuần tự MemTable → SSTable giúp tăng thông lượng ghi.',
        },
      },
      {
        id: 'q4-4',
        kind: 'choice',
        prompt: {
          en: 'What does `cargo test -p ch36` verify?',
          vi: 'Lệnh `cargo test -p ch36` kiểm chứng dự án nào?',
        },
        options: [
          { en: 'The persistent Mini-Bitcask Key-Value storage engine.', vi: 'Động cơ lưu trữ Key-Value Mini-Bitcask bền vững.' },
          { en: 'The Tokio Raft consensus cluster.', vi: 'Cụm đồng thuận Raft trên Tokio.' },
          { en: 'The procedural derive macro crate.', vi: 'Crate macro thủ tục derive.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Chapter 36 caps Topic 6 by building a persistent Mini-Bitcask KV engine.',
          vi: 'Chương 36 tổng hợp Chủ đề 6 với động cơ Mini-Bitcask Key-Value.',
        },
      },
    ],
  },
  {
    id: 'quiz-systems-async',
    stage: 2,
    title: {
      en: 'Checkpoint 5 · Security, Tokio, Raft & Systems',
      vi: 'Kiểm tra 5 · An toàn Bộ nhớ, Tokio, Raft & Hệ thống',
    },
    description: {
      en: 'Check Unsafe Rust invariants, Tokio channels, CAP theorem, and pure systems cores (Ch 37–69).',
      vi: 'Kiểm tra bất biến Unsafe Rust, kênh Tokio, định lý CAP và lõi hệ thống (Ch 37–69).',
    },
    relatedChapterId: 'ch54',
    questions: [
      {
        id: 'q5-1',
        kind: 'choice',
        prompt: {
          en: 'What does an `unsafe` block actually allow that safe Rust forbids?',
          vi: 'Khối `unsafe` thực sự mở khóa quyền gì mà Rust an toàn cấm?',
        },
        options: [
          { en: 'Dereferencing raw pointers, calling `unsafe` FFI/fns, and mutating static muts; borrow rules still apply.', vi: 'Giải tham chiếu con trỏ thô, gọi FFI/hàm `unsafe`, đọc ghi union/static mut; kiểm tra mượn vẫn chạy.' },
          { en: 'Disabling the Borrow Checker across the entire crate.', vi: 'Tắt hoàn toàn Borrow Checker trên cả crate.' },
          { en: 'Skipping type checking at compile time.', vi: 'Bỏ qua kiểm tra kiểu lúc biên dịch.' },
        ],
        correctIndex: 0,
        explanation: {
          en: '`unsafe` grants 5 specific powers and requires the programmer to uphold memory invariants.',
          vi: '`unsafe` chỉ mở 5 năng lực đặc biệt; Borrow Checker vẫn kiểm tra tham chiếu bình thường.',
        },
      },
      {
        id: 'q5-2',
        kind: 'choice',
        prompt: {
          en: 'According to the CAP theorem, during a network partition (`P`), a distributed store must choose between:',
          vi: 'Theo định lý CAP, khi mạng bị phân mảnh (`P`), hệ phân tán phải chọn giữa:',
        },
        options: [
          { en: 'Consistency (`C`) or Availability (`A`).', vi: 'Tính nhất quán (`C`) hoặc Tính sẵn sàng (`A`).' },
          { en: 'Latency or Throughput only.', vi: 'Chỉ chọn giữa Độ trễ hoặc Thông lượng.' },
          { en: 'Stack or Heap allocation.', vi: 'Cấp phát Stack hay Heap.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'When messages drop between partitions, nodes either refuse writes (CP) or serve potentially stale state (AP).',
          vi: 'Khi mất liên lạc giữa các nút, hệ thống chỉ có thể chọn CP (giữ nhất quán) hoặc AP (luôn trả lời).',
        },
      },
      {
        id: 'q5-3',
        kind: 'choice',
        prompt: {
          en: 'Why prefer bounded `mpsc::channel(cap)` over unbounded channels in Actor systems?',
          vi: 'Vì sao hệ thống Actor ưu tiên `mpsc::channel(cap)` có giới hạn thay vì vô hạn?',
        },
        options: [
          { en: 'Bounded channels enforce backpressure and prevent unbounded RAM growth.', vi: 'Kênh có giới hạn tạo lực cản ngược (backpressure) chống tràn RAM khi người gửi nhanh hơn người nhận.' },
          { en: 'Bounded channels run without Tokio.', vi: 'Kênh có giới hạn không cần Tokio.' },
          { en: 'Unbounded channels do not preserve FIFO order.', vi: 'Kênh vô hạn làm sai thứ tự FIFO.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Backpressure slows producers when mailbox queues fill up.',
          vi: 'Backpressure làm chậm bên gửi khi hộp thư đầy, giữ ổn định bộ nhớ hệ thống.',
        },
      },
      {
        id: 'q5-4',
        kind: 'choice',
        prompt: {
          en: 'In Chapter 66 (`no_std`), why wrap GPIO pins in Typestate (`Pin<Output>` vs `Pin<Input>`)?',
          vi: 'Ở Chương 66 (`no_std`), vì sao bọc chân GPIO bằng Typestate (`Pin<Output>` vs `Pin<Input>`)?',
        },
        options: [
          { en: 'To prevent calling `set_high()` on an unconfigured or input pin at zero runtime cost.', vi: 'Ngăn gọi lệnh ghi mức điện áp trên chân đầu vào ngay lúc biên dịch với chi phí runtime = 0.' },
          { en: 'To allocate heap strings for pin labels.', vi: 'Để cấp phát chuỗi trên Heap.' },
          { en: 'To bypass MMIO volatile writes.', vi: 'Để bỏ qua thao tác ghi thanh ghi MMIO.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Zero-sized phantom type markers catch hardware misconfiguration at compile time.',
          vi: 'Đánh dấu kiểu không kích thước giúp phát hiện sai cấu hình phần cứng ngay lúc biên dịch.',
        },
      },
    ],
  },
  {
    id: 'quiz-frontier',
    stage: 3,
    title: {
      en: 'Checkpoint 6 · Frontier Systems & Functional AI Studio',
      vi: 'Kiểm tra 6 · Hệ thống Chuyên sâu & Xưởng AI Thuần hàm',
    },
    description: {
      en: 'Verify invariants across Blockchain, HFT, AI Agents & Harness, Micro-LLM, Security clean-room, and Ch 120/124 Capstones (Ch 70–124).',
      vi: 'Kiểm chứng bất biến từ Blockchain, HFT, Tác tử & Harness AI, Micro-LLM, Bảo mật clean-room tới Ch 120/124 (Ch 70–124).',
    },
    relatedChapterId: 'ch124',
    questions: [
      {
        id: 'q6-1',
        kind: 'choice',
        prompt: {
          en: 'Why does Chapter 86 freeze the system prompt and tool definitions at the front of an LLM KV-cache?',
          vi: 'Vì sao Chương 86 đóng băng tiền tố prompt hệ thống và danh sách công cụ ở đầu cửa sổ ngữ cảnh?',
        },
        options: [
          { en: 'Stable prefixes maximize KV-cache hits and prevent full prompt recomputation each turn.', vi: 'Tiền tố cố định tối đa hóa tỷ lệ trúng KV-cache và tránh tính lại toàn bộ prompt mỗi lượt.' },
          { en: 'Because JSON tool schemas cannot change types in Rust.', vi: 'Vì schema JSON không đổi được trong Rust.' },
          { en: 'To make token count grow exponentially.', vi: 'Để số token tăng theo cấp số nhân.' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Inserting dynamic timestamps at the start invalidates the entire KV prefix cache.',
          vi: 'Chèn dữ liệu động ở đầu prompt sẽ phá vỡ toàn bộ bộ đệm KV phía sau.',
        },
      },
      {
        id: 'q6-2',
        kind: 'choice',
        prompt: {
          en: 'In Chapter 99, which OSI layer does SOCKS5 (RFC 1928) operate at?',
          vi: 'Trong Chương 99, giao thức SOCKS5 (RFC 1928) hoạt động ở tầng OSI nào?',
        },
        options: [
          { en: 'Session Layer (Layer 5)', vi: 'Tầng Phiên (Layer 5)' },
          { en: 'Application Layer (Layer 7)', vi: 'Tầng Ứng dụng (Layer 7)' },
          { en: 'Physical Layer (Layer 1)', vi: 'Tầng Vật lý (Layer 1)' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Per RFC 1928 and AGENTS.md verified facts, SOCKS5 sits at OSI Layer 5 (Session).',
          vi: 'Theo RFC 1928 và bảng kiểm chứng AGENTS.md, SOCKS5 nằm ở Tầng Phiên (tầng 5).',
        },
      },
      {
        id: 'q6-3',
        kind: 'choice',
        prompt: {
          en: 'In Chapter 101, which RFC specifies Kerberos `rc4-hmac` and what is its encryption type ID?',
          vi: 'Ở Chương 101, RFC nào đặc tả Kerberos `rc4-hmac` và mã `etype` của nó là bao nhiêu?',
        },
        options: [
          { en: 'RFC 4757 (`etype = 23` for rc4-hmac, `24` for rc4-hmac-exp)', vi: 'RFC 4757 (`rc4-hmac = 23`, `rc4-hmac-exp = 24`)' },
          { en: 'RFC 4758 (`etype = 19`)', vi: 'RFC 4758 (`etype = 19`)' },
          { en: 'RFC 1928 (`etype = 16`)', vi: 'RFC 1928 (`etype = 16`)' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'RFC 4757 defines `rc4-hmac` (23) and `rc4-hmac-exp` (24); `des-cbc-crc` is 1.',
          vi: 'RFC 4757 quy định `rc4-hmac` (23), `rc4-hmac-exp` (24); `des-cbc-crc` là 1.',
        },
      },
      {
        id: 'q6-4',
        kind: 'choice',
        prompt: {
          en: 'What is the signature of the Pure Core transition function unifying all 7 tools in Chapter 120?',
          vi: 'Chữ ký hàm chuyển trạng thái của Lõi Thuần Hàm hợp nhất 7 kiến trúc trong Chương 120 là gì?',
        },
        options: [
          { en: '`step(state: StudioState, event: StudioEvent) -> (StudioState, Vec<StudioEffect>)`', vi: '`step(state: StudioState, event: StudioEvent) -> (StudioState, Vec<StudioEffect>)`' },
          { en: '`run_io(&mut self) -> Result<()>`', vi: '`run_io(&mut self) -> Result<()>`' },
          { en: '`mutate_global_disk(cmd: &str)`', vi: '`mutate_global_disk(cmd: &str)`' },
        ],
        correctIndex: 0,
        explanation: {
          en: 'Pure transitions emit `StudioEffect` values as data so `MockStudioShell` replays bit-identically.',
          vi: 'Hàm thuần trả về dữ liệu `StudioEffect` để vỏ `MockStudioShell` phát lại tất định từng bit.',
        },
      },
    ],
  },
];
