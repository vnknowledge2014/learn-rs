# Mục lục

[Giới thiệu](README.md)
[Lộ trình học tập](ROADMAP.md)

# Chủ đề 1: Lập trình căn bản (Programming Fundamental) — Chương 01 đến 05

<!-- Khám phá nền tảng máy tính từ mức vật lý: CPU, RAM, thanh ghi, cách dữ liệu nhị phân vận hành và những dòng mã Rust đầu tiên. -->

- [Chương 01: Máy tính hoạt động thế nào? CPU, RAM và Ngôn ngữ máy (How Computers Work: CPU, RAM, Bits & Bytes)](chuong_01.md)
- [Chương 02: Bắt đầu với Rust & Cargo: Cài đặt và chương trình đầu tiên (Getting Started with Rust & Cargo: Installation and First Program)](chuong_02.md)
- [Chương 03: Biến, Bất biến và Kiểu dữ liệu nguyên bản (Variables, Mutability & Primitive Types)](chuong_03.md)
- [Chương 04: Điều khiển dòng chảy: Rẽ nhánh và Vòng lặp (Control Flow: If/Else and Loops)](chuong_04.md)
- [Chương 05: Hàm, Bộ nhớ Ngăn xếp vs Vùng nhớ tự do, và Nhập/Xuất chuẩn (Functions, Stack vs Heap, and Standard I/O)](chuong_05.md)

# Chủ đề 2: Cú pháp & Tư duy thiết kế Rust (Rust Syntax & Design) — Chương 06 đến 12

<!-- Làm chủ "linh hồn" của Rust: hệ thống sở hữu độc nhất vô nhị, quy tắc mượn tham chiếu an toàn, thời gian sống của biến và giao ước hành vi với Traits. -->

- [Chương 06: Trọng tâm Rust: Quy tắc Sở hữu & Cơ chế Di chuyển (The Core of Rust: Ownership Rules & Move Semantics)](chuong_06.md)
- [Chương 07: Vay mượn & Tham chiếu: Chia sẻ an toàn tuyệt đối (Borrowing & References: Sharing Safely)](chuong_07.md)
- [Chương 08: Vòng đời dữ liệu: Hiểu đúng mà không cần đau đầu (Lifetimes: Mental Models & Safe References)](chuong_08.md)
- [Chương 09: Cấu trúc dữ liệu tự tạo và Phương thức (Structs, Tuples & Associated Functions)](chuong_09.md)
- [Chương 10: Kiểu liệt kê, Option và So khớp mẫu (Enums, Option, and Pattern Matching)](chuong_10.md)
- [Chương 11: Xử lý lỗi chuyên nghiệp: Panic! vs Result<T, E> và Toán tử `?` (Error Handling: Panic vs Result and the `?` Operator)](chuong_11.md)
- [Chương 12: Giao ước hành vi, Kiểu tổng quát và Tổ chức dự án (Traits, Generics, Modules & Crates)](chuong_12.md)

# Chủ đề 3: Lập trình hàm (Functional Programming) — Chương 13 đến 20

<!-- Tám chương đi trọn con đường từ tư duy khai báo tới mô hình hóa nghiệp vụ: hàm thuần túy, phép ghép hàm, closure, đường ống iterator đầy đủ, cấu trúc đại số kèm luật, hàm tử/đơn nguyên, và cuối cùng là biến trạng thái sai thành thứ không thể biểu diễn được. -->

- [Chương 13: Lập trình hàm là gì? Bất biến, Minh bạch tham chiếu và Hàm toàn phần (Introduction to FP: Immutability, Referential Transparency & Total Functions)](chuong_13.md)
- [Chương 14: Ghép hàm, Curry hóa và Áp dụng từng phần (Function Composition, Currying & Partial Application)](chuong_14.md)
- [Chương 15: Hàm ẩn danh: Các chế độ bắt giữ giá trị Fn, FnMut, FnOnce (Closures & Capturing Traits: Fn, FnMut, FnOnce)](chuong_15.md)
- [Chương 16: Bộ lặp lười biếng & Toàn bộ đường ống dữ liệu: map, filter_map, fold, collect (Iterators & the Complete Data Pipeline Toolkit)](chuong_16.md)
- [Chương 17: Hàm bậc cao & Mẫu thiết kế lập trình hàm trong Rust (Higher-Order Functions & Functional Design Patterns)](chuong_17.md)
- [Chương 18: Cấu trúc đại số & Luật: Nửa nhóm, Vị nhóm và cách kiểm chứng (Semigroup, Monoid & Verifying Laws)](chuong_18.md)
- [Chương 19: Hàm tử, Hàm tử áp dụng và Đơn nguyên — bản đồ sang thư viện chuẩn Rust (Functor, Applicative & Monad)](chuong_19.md)
- [Chương 20: Mô hình hóa nghiệp vụ bằng kiểu: Kiểu bọc, Hàm khởi tạo có kiểm chứng và Typestate (Domain Modeling with Types)](chuong_20.md)

# Chủ đề 4: Siêu lập trình (Macro & Meta Programming) — Chương 21 đến 24

<!-- Làm chủ nghệ thuật viết mã để tự động sinh ra mã: từ Declarative Macros đơn giản đến Procedural Macros phân tích cây cú pháp trừu tượng AST cấp cao. -->

- [Chương 21: Khái niệm Siêu lập trình: Khi code tự động viết code (Declarative Macros: macro_rules! & Syntax Matchers)](chuong_21.md)
- [Chương 22: Tính vệ sinh trong Macro, Mẫu lặp lại & Các trường hợp biên (Macro Hygiene, Repetition Patterns & Edge Cases)](chuong_22.md)
- [Chương 23: Macro thủ tục: syn, quote & Khám phá Cây cú pháp trừu tượng (Procedural Macros: syn, quote & AST Traversal)](chuong_23.md)
- [Chương 24: Chế tạo Macro: Custom Derive, Thuộc tính và Macro dạng hàm (Custom Derive, Attribute & Function-like Macros)](chuong_24.md)

# Chủ đề 5: Cấu trúc dữ liệu & Thuật toán (DSA) — Chương 25 đến 30

<!-- Xây dựng nền móng thuật toán vững chắc: độ phức tạp Big-O trực quan hóa không toán học, mảng, danh sách liên kết, ngăn xếp, hàng đợi, cây nhị phân và đồ thị. -->

- [Chương 25: Độ phức tạp tính toán & Trực quan hóa Big-O (Computational Complexity & Big-O Visualized)](chuong_25.md)
- [Chương 26: Lưu trữ vùng nhớ liền kề: Mảng cố định, Vector động và Lát cắt (Contiguous Memory: Arrays, Vectors & Slices)](chuong_26.md)
- [Chương 27: Danh sách liên kết & Con trỏ thông minh: Box, Rc, RefCell (Linked Lists & Smart Pointers: Box, Rc, RefCell)](chuong_27.md)
- [Chương 28: Ngăn xếp, Hàng đợi & Hàng đợi hai đầu: Triển khai an toàn và Ứng dụng thực tế (Stacks, Queues & VecDeque)](chuong_28.md)
- [Chương 29: Cây, Cây nhị phân tìm kiếm & Duyệt đệ quy an toàn (Trees, Binary Search Trees & Safe Recursive Traversals)](chuong_29.md)
- [Chương 30: Bảng băm, Đồ thị & Các thuật toán tìm kiếm, sắp xếp cốt lõi (Hash Tables, Graphs & Core Search/Sort Algorithms)](chuong_30.md)

# Chủ đề 6: Thiết kế & Kiến trúc cơ sở dữ liệu (Database Internal & Design) — Chương 31 đến 36

<!-- Bóc tách bí mật đằng sau các hệ quản trị cơ sở dữ liệu: cấu trúc trang Slotted-Page 4KB, bộ nhớ đệm Buffer Pool, cây chỉ mục B-Tree / B+ Tree, nhật ký ghi trước WAL, LSM-Tree và tự tay dựng công cụ Key-Value Mini-Bitcask. -->

- [Chương 31: Cơ chế lưu trữ đĩa cứng & Thao tác vào ra tệp nhị phân (Disk Storage & File I/O Mechanics)](chuong_31.md)
- [Chương 32: Kiến trúc trang Slotted-Page & Quản lý bộ nhớ đệm Buffer Pool (Slotted-Page Architecture & Buffer Pool Management)](chuong_32.md)
- [Chương 33: Chỉ mục hiệu năng cao B-Tree & B+ Tree (High-Performance B-Tree & B+ Tree Indexing)](chuong_33.md)
- [Chương 34: Nhật ký ghi trước WAL & Động cơ lưu trữ hiện đại LSM-Tree (Write-Ahead Logging & LSM-Tree Engine)](chuong_34.md)
- [Chương 35: Giao dịch, Đảm bảo ACID & Kiểm soát đồng thời MVCC (Transactions, ACID Guarantees & MVCC Concurrency Control)](chuong_35.md)
- [Chương 36: Dự án lớn: Xây dựng động cơ lưu trữ Mini-Bitcask Key-Value bền vững (Capstone Project: Building a Persistent Mini-Bitcask Key-Value Engine)](chuong_36.md)

# Chủ đề 7: An toàn thông tin & Kỹ thuật tấn công/phòng thủ OSCP (Cyber Security) — Chương 37 đến 42

<!-- Tư duy bảo mật thâm nhập thực chiến: bản đồ bộ nhớ ảo, cơ chế khai thác lỗ hổng kinh điển (Buffer Overflow, UAF, Format String), Unsafe Rust và xây dựng công cụ quét mạng đa luồng siêu tốc. -->

- [Chương 37: Bản đồ bộ nhớ & Không gian địa chỉ ảo (Virtual Address Space & Memory Layout)](chuong_37.md)
- [Chương 38: Tam đại hiểm họa tham nhũng bộ nhớ: Buffer Overflow, Use-After-Free & Format Strings (Memory Corruption: Buffer Overflow, UAF & Format Strings)](chuong_38.md)
- [Chương 39: Kiểm chứng an toàn bộ nhớ Rust vs Unsafe Rust & FFI (Rust Memory Safety Verification vs Unsafe Rust & FFI)](chuong_39.md)
- [Chương 40: Tự chế công cụ quét cổng mạng đa luồng siêu tốc (High-Speed Concurrent Network Port Scanner Tool)](chuong_40.md)
- [Chương 41: Phân tích gói tin mạng không sao chép & Giải mã tệp nhị phân ELF/PE (Zero-Copy Network Packet Inspection & ELF/PE Parsing)](chuong_41.md)
- [Chương 42: Tư duy tấn công thực chiến OSCP, Mô hình hóa mối đe dọa & Gia cố bảo mật hệ thống (OSCP Offensive Mindset, Threat Modeling & Hardening)](chuong_42.md)

# Chủ đề 8: Lập trình hiện đại cùng AI (Vibe Coding) — Chương 43 đến 47

<!-- Phương pháp luận lập trình thời đại mới: trở thành tổng đạo diễn kiến trúc hệ thống, kiểm soát cửa sổ ngữ cảnh, phát triển theo đặc tả SDD, lấy trình biên dịch làm trọng tài tối cao và hoàn thiện công cụ CLI chuẩn sản xuất. -->

- [Chương 43: Tư Duy Vibe Coding: Từ Thợ Gõ Cú Pháp Thành Tổng Đạo Diễn Kiến Trúc (The Vibe Coding Paradigm: System Architect vs Syntax Typist)](chuong_43.md)
- [Chương 44: Kỹ Nghệ Prompt Kỹ Thuật Hệ Thống & Quản Lý Cửa Sổ Ngữ Cảnh (Systems Prompt Engineering & Context Management)](chuong_44.md)
- [Chương 45: Quy Trình Phát Triển Dựa Trên Đặc Tả & TDD Cùng AI (Spec-Driven Development SDD & AI-Assisted TDD)](chuong_45.md)
- [Chương 46: Trình Biên Dịch Là Trọng Tài Tối Cao: Tự Sửa Lỗi Cùng AI (Compiler as Supreme Arbiter: AI Self-Correction & Refactoring)](chuong_46.md)
- [Chương 47: Dự Án Thực Chiến: Xây Dựng Công Cụ CLI Chuẩn Sản Xuất Bằng Vibe Coding (Capstone Project: AI-Assisted Production CLI Tool)](chuong_47.md)

# Chủ đề 9: Thiết kế hệ thống phân tán & hiệu năng cao (System Design) — Chương 48 đến 54

<!-- Đỉnh cao kỹ nghệ phần mềm hệ thống: lập trình bất đồng bộ Tokio Runtime và Epoll, mô hình Actor giao tiếp qua kênh Channel, REST API với Axum, gRPC với Tonic, Redis Caching, Định lý CAP và thuật toán đồng thuận phân tán Raft. -->

- [Chương 48: Kiến trúc hệ thống: Từ khối đơn Monolith đến Microservices phân tán hiệu năng cao (Monolithic vs High-Performance Microservices)](chuong_48.md)
- [Chương 49: Động cơ bất đồng bộ Tokio Runtime, Vòng lặp sự kiện & Cơ chế Epoll (Asynchronous Tokio Runtime, Event Loops & Epoll)](chuong_49.md)
- [Chương 50: Mô hình Actor & Giao tiếp hộp thư đa luồng qua Channel (Actor Model & Thread-Safe Channels mpsc/oneshot)](chuong_50.md)
- [Chương 51: Dịch vụ REST & gRPC thông lượng cao với Axum & Tonic (High-Throughput REST & gRPC Services with Axum & Tonic)](chuong_51.md)
- [Chương 52: Tầng lưu trữ đệm phân tán Redis & Hàng đợi thông điệp (Distributed Caching with Redis & Message Queuing)](chuong_52.md)
- [Chương 53: Nền tảng hệ phân tán, Định lý CAP & Thuật toán đồng thuận Raft (Distributed Consensus, CAP Theorem & Raft Protocol)](chuong_53.md)
- [Chương 54: Đại dự án tốt nghiệp: Xây dựng Động cơ Xử lý Đơn hàng Phân tán (Capstone Project: Distributed Order Processing Engine)](chuong_54.md)

# Chủ đề 10: Kiểm thử & Đảm bảo chất lượng (Testing & Quality) — Chương 55

<!-- Kim tự tháp kiểm thử và toàn bộ phương pháp: unit, integration, E2E, TDD, BDD, property-based, doctest, mocking và fuzzing — tất cả bằng công cụ tích hợp sẵn của Rust. -->

- [Chương 55: Kim tự tháp Kiểm thử — Unit, Integration, E2E, TDD, BDD, Property & Doctest (The Testing Pyramid)](chuong_55.md)

# Chủ đề 11: Kỹ nghệ Tác tử AI (Agentic AI Engineering) — Chương 56

<!-- Bốn tầng kỹ nghệ đứng sau mọi ứng dụng AI thực chiến, vượt xa Prompt Engineering: quản trị ngân sách ngữ cảnh, thiết kế bộ khung công cụ, vòng lặp tác tử có điều kiện dừng, và đồ thị tri thức cho truy xuất nhiều bước. -->

- [Chương 56: Kỹ nghệ Ngữ cảnh, Bộ khung, Vòng lặp và Đồ thị cho Tác tử AI (Context, Harness, Loop & Graph Engineering)](chuong_56.md)

# Chủ đề 12: Bảo mật Ứng dụng Web — OSWE (Web Application Security) — Chương 57

<!-- Mười lỗ hổng web kinh điển theo tinh thần OSWE, mỗi lỗ hổng có bản dính lỗi và bản sửa kèm test: SQLi, XSS, IDOR, SSRF, xác thực, path traversal và Top 10 OWASP dưới góc nhìn Rust. -->

- [Chương 57: Bảo mật ứng dụng Web — OSWE: SQLi, XSS, IDOR, SSRF, Xác thực & Path Traversal (Web Application Security)](chuong_57.md)

# Chủ đề 13: Kỹ nghệ Dữ liệu & Phân tích (Data Engineering & Analytics) — Chương 58

<!-- Xây mini-DataFrame dạng cột từ đầu để hiểu cơ chế Polars/Arrow: đường ống ETL, group-by, window function, join — tất cả trên iterator và closure. -->

- [Chương 58: Kỹ nghệ Dữ liệu & Phân tích bằng Rust — ETL, DataFrame dạng cột, Group-By, Window & Join (Data Engineering & Analytics)](chuong_58.md)

# Chủ đề 14: Thiết kế hệ thống mở rộng (Scaling Patterns) — Chương 59

<!-- Bốn mẫu mở rộng ngang bổ sung cho Chủ đề 9: cân bằng tải, băm nhất quán, giới hạn tần suất và back-pressure. -->

- [Chương 59: Thiết kế hệ thống mở rộng — Cân bằng tải, Băm nhất quán, Giới hạn tần suất & Back-Pressure (Scaling Patterns)](chuong_59.md)

# Chủ đề 15: Khoa học Máy tính & Thuật toán nâng cao (Algorithm Design) — Chương 60

<!-- Bốn mô thức thiết kế thuật toán theo tinh thần TheAlgorithms/Rust và Rusty-CS: quy hoạch động, quay lui, tham lam và lý thuyết số — giải các bài LeetCode kinh điển. -->

- [Chương 60: Khoa học máy tính — Quy hoạch động, Quay lui, Tham lam & Lý thuyết số (Algorithm Design Paradigms)](chuong_60.md)

# Chủ đề 16: Phát triển Web — Backend & Frontend (Web Development) — Chương 61–62

<!-- Xây dịch vụ web với Axum và giao diện với Rust+WASM/Leptos: định tuyến, trích xuất, trạng thái, hệ phản ứng và Virtual DOM. -->

- [Chương 61: Phát triển Backend Web với Axum — Định tuyến, Bộ trích xuất, Trạng thái & Xử lý lỗi (Backend Web Development)](chuong_61.md)
- [Chương 62: Phát triển Frontend với Rust & WebAssembly — Hệ phản ứng, Phản ứng mịn & Virtual DOM (Frontend Development)](chuong_62.md)

# Chủ đề 17: Ứng dụng Desktop & Đa nền tảng (Desktop & Cross-Platform) — Chương 63

<!-- Xây ứng dụng desktop chạy mọi hệ điều hành: kiến trúc trạng thái Elm, cầu IPC, và ba con đường Tauri 2.0 + Svelte, gpui, wgpu. -->

- [Chương 63: Ứng dụng Desktop & Đa nền tảng — Tauri 2.0, gpui & wgpu (Desktop & Cross-Platform Apps)](chuong_63.md)

# Chủ đề 18: Hệ điều hành & Mạng máy tính (Operating Systems & Networking) — Chương 64–65

<!-- Hai tầng nền mà mọi chương trình đều đứng lên: hệ điều hành phân phối CPU và bộ nhớ, mạng máy tính chuyển bit qua dây. Lập lịch, phân trang, bế tắc; đóng gói theo tầng, máy trạng thái TCP, điều khiển tắc nghẽn, CIDR và DNS. -->

- [Chương 64: Hệ điều hành từ bên trong — Lập lịch CPU, Bộ nhớ ảo & Bế tắc (Operating Systems Internals)](chuong_64.md)
- [Chương 65: Mạng máy tính & Giao thức — Từ Bit Trên Dây Tới HTTP (Computer Networking & Protocols)](chuong_65.md)

# Chủ đề 19: Hệ thống nhúng & Phần cứng số (Embedded & Digital Hardware) — Chương 66–67

<!-- Rust ở nơi không có hệ điều hành, không có heap, không có tha thứ. Thanh ghi ánh xạ bộ nhớ, typestate cho chân GPIO, số dấu phẩy tĩnh — rồi đi xa hơn một bước: tự thiết kế mạch số bằng cổng logic, flip-flop và đường ống. -->

- [Chương 66: Lập trình nhúng & `no_std` — Rust Trên Con Chip 32 KB RAM (Embedded Rust)](chuong_66.md)
- [Chương 67: FPGA & Thiết kế phần cứng số — Khi Chương Trình Trở Thành Mạch Điện (Digital Hardware Design in Rust)](chuong_67.md)

# Chủ đề 20: Lập trình Game (Game Development) — Chương 68

<!-- Vòng lặp game bước cố định, hai bộ tích phân Euler, phát hiện va chạm và băm không gian, kiến trúc ECS hướng dữ liệu — toàn bộ lõi thuần túy, kiểm thử tất định. -->

- [Chương 68: Lập trình Game — Vòng Lặp, Vật Lý, Va Chạm & ECS (Game Development in Rust)](chuong_68.md)

# Chủ đề 21: Hệ thống giao dịch thuật toán (Algorithmic Trading Systems) — Chương 69

<!-- Bài tổng hợp cuối khóa: sổ lệnh ưu tiên giá–thời gian, động cơ khớp lệnh, cổng rủi ro bằng typestate, vị thế như một vị nhóm, và bộ kiểm định chiến lược không nhìn trộm tương lai. -->

- [Chương 69: Hệ thống giao dịch thuật toán — Sổ Lệnh, Khớp Lệnh & Kiểm Định Chiến Lược (Algorithmic Trading Systems)](chuong_69.md)

# Chủ đề 22: Blockchain & Web3 với Rust (Blockchain from Scratch) — Chương 70 đến 73

<!-- Dựng blockchain từ số không rồi mới dùng công cụ có sẵn: tự cài SHA-256 đối chiếu vector FIPS, cây Merkle có bằng chứng gộp, UTXO và bằng chứng công việc; mạng ngang hàng Kademlia, gossip và ngưỡng Byzantine đúng công thức; hợp đồng thông minh CosmWasm và Solana; và toàn bộ lớp mã hoá Ethereum — Keccak-256 kiểm chứng bằng chữ ký hàm ERC-20 công khai, ABI, RLP, EIP-1559. -->

- [Chương 70: Blockchain từ đầu — SHA-256, Cây Merkle, UTXO & Bằng chứng công việc (Building a Blockchain from Scratch)](chuong_70.md)
- [Chương 71: Mạng ngang hàng — Kademlia, Gossip & Đồng thuận Byzantine (P2P Networking)](chuong_71.md)
- [Chương 72: Hợp đồng thông minh với Rust — CosmWasm & Solana (Smart Contracts in Rust)](chuong_72.md)
- [Chương 73: Ethereum với Rust — Keccak-256, ABI, RLP & Alloy (Ethereum Tooling in Rust)](chuong_73.md)

# Chủ đề 23: Hệ sinh thái giao dịch tần suất cao (HFT Ecosystem) — Chương 74 đến 78, và 85

<!-- Năm chương dựng một hệ sinh thái HFT hoàn chỉnh, ở mức tương đương những gì Jane Street làm bằng OCaml: đo độ trễ theo phân vị và vòng Disruptor không cấp phát; giao thức nhị phân, phát hiện khe và sổ lệnh L2/L3; môi trường phục dựng phiên giao dịch thật qua ghi–phát lại có đồng hồ ảo và mô hình độ trễ; cổng rủi ro trước lệnh cùng định cỡ vị thế; và cuối cùng là thị trường blockchain với AMM, MEV và chênh lệch CEX–DEX. -->

- [Chương 74: Nền tảng HFT — Đo độ trễ, Vòng Disruptor & Bố cục bộ nhớ (HFT Foundations)](chuong_74.md)
- [Chương 75: Dữ liệu thị trường — Giao thức nhị phân, Phát hiện khe & Sổ lệnh (Market Data Pipeline)](chuong_75.md)
- [Chương 76: Phục dựng phiên giao dịch — Ghi phiên, Đồng hồ ảo & Phát lại (Session Capture & Replay)](chuong_76.md)
- [Chương 77: Chiến lược & Quản trị rủi ro — Cổng rủi ro, Tín hiệu & Định cỡ vị thế (Strategy & Risk Management)](chuong_77.md)
- [Chương 78: Thị trường blockchain — AMM, MEV & Chênh lệch giá CEX–DEX (Blockchain Market Microstructure)](chuong_78.md)
- [Chương 85: Hệ sinh thái HFT tích hợp — Nối mọi mảnh thành một hệ chạy được (Integrated HFT Ecosystem)](chuong_85.md) — **đọc sau cùng trong nhóm này**

# Chủ đề 24: Hiệu năng cấp phần cứng (Hardware-Level Performance) — Chương 79 đến 81

<!-- Ba chương về nơi phần mềm chạm trần vật lý. Tư duy FPGA cho giao dịch — tương ứng Rust của Hardcaml, tức là RHDL — nơi `if` trở thành bộ chọn và thời gian là hằng số tuyệt đối. Rồi hiệu năng CPU sâu theo tinh thần leetcpu.com: cache, dự đoán rẽ nhánh, ILP, SIMD. Và mô hình lập trình GPU theo tinh thần leetgpu.com: SIMT, phân kỳ warp, gộp truy cập, xung đột ngân hàng. -->

- [Chương 79: Tăng tốc phần cứng — Tư duy FPGA cho giao dịch (Hardcaml / RHDL)](chuong_79.md)
- [Chương 80: Hiệu năng CPU sâu — Cache, Dự đoán rẽ nhánh, ILP & SIMD (LeetCPU)](chuong_80.md)
- [Chương 81: Mô hình lập trình GPU — SIMT, Gộp truy cập & Bờ ngân hàng (LeetGPU)](chuong_81.md)

# Chủ đề 25: Tài chính định lượng bằng Rust (Quantitative Finance — OpenAlgo) — Chương 82 đến 84

<!-- Toàn bộ phần lập trình được của giáo trình OpenAlgo, cài lại từ đầu bằng Rust không thư viện ngoài: phân tích kỹ thuật với bất biến chống nhìn trộm tương lai được kiểm thử; định giá quyền chọn Black-Scholes, Greeks và biến động ngụ ý kèm giới hạn số học của nó; và chênh lệch thống kê với đồng liên kết, bộ lọc Kalman, kiểm định tiến và bằng chứng thực nghiệm về quá khớp. -->

- [Chương 82: Phân tích kỹ thuật bằng Rust — Nến, Chỉ báo & Bẫy nhìn trộm tương lai (Technical Analysis — OpenAlgo I)](chuong_82.md)
- [Chương 83: Quyền chọn & Greeks bằng Rust — Black-Scholes, Biến động ngụ ý (Options & Greeks — OpenAlgo II)](chuong_83.md)
- [Chương 84: Định lượng & Chênh lệch thống kê — Đồng liên kết, Kalman & Kiểm định tiến (Quant & Statistical Arbitrage — OpenAlgo III)](chuong_84.md)

# Chủ đề 26: Kỹ nghệ Bộ khung, Ngữ cảnh, Kỹ năng & Đồ thị Tác tử Cấp sản xuất (Production Agent Harness, Context, Skills & Graph Engineering) — Chương 86 đến 91
<!-- 6 chương: Vòng lặp SSE, KV-Cache, SKILL.md, Đồ thị kép, Độ bền WAL/Saga, và Đại dự án Coding-Agent -->
- [Chương 86: Vòng lặp Tác tử Streaming, Kinh tế học KV-Cache, Nén Hai Tầng & Gương Ngữ cảnh Tự quản (Streaming Agent Loop, KV-Cache Economics & Live Context Mirror)](chuong_86.md)
- [Chương 87: Hệ thống Công cụ Định kiểu, Chuẩn Kỹ năng SKILL.md, Đường nối Năng lực, Vá Tệp Nguyên tử & Hộp cát (Typed Tool System, SKILL.md Standard, Capability Seam & Atomic Patching)](chuong_87.md)
- [Chương 88: Suy luận Có Cấu trúc, Kỹ nghệ Đồ thị Kép, Máy Trạng thái HITL & Truy xuất Lai BM25 + RRF (Structured Reasoning, Dual-Graph Engineering, HITL StateGraph & Hybrid RAG)](chuong_88.md)
- [Chương 89: Độ bền Phục hồi Sự cố — Cổng Mô hình, Nhật ký WAL, Cây Phiên, Outbox, Saga & Giao thức MCP + A2A + ANP (Crash-Resilient Durability, Session Tree, Saga & Agent Protocols)](chuong_89.md)
- [Chương 90: Điều phối Đa Tác tử, Cổng Kỷ luật Bàn thợ, Hiến pháp, Bánh cóc Tự tiến hóa & Diễn tập LoopDrill (Multi-Agent Orchestration, Workbench Gates, RSI Ratchet & LoopDrill Evals)](chuong_90.md)
- [Chương 91: Đại dự án Tích hợp I — Bộ khung Tác tử Lập trình Tự hành An toàn End-to-End (Integrated Autonomous Coding Agent Harness)](chuong_91.md) — **đọc sau cùng trong nhóm này**

# Chủ đề 27: Kiến trúc, Suy luận & Hậu huấn luyện Mô hình Ngôn ngữ Lớn Từ số không (LLMs & Reasoning RLVR from Scratch in Pure Rust) — Chương 92 đến 97
<!-- 6 chương: BPE/Autograd, Transformer hiện đại (MLA/MoE), Huấn luyện & Phục vụ (Muon/Radix), SFT/LoRA/DPO, RLVR (GRPO) và Đại dự án Micro-LLM -->
- [Chương 92: Bộ tách từ Byte-Level BPE Tăng tốc Heap, Tensor Bước nhảy & Động cơ Vi phân ngược Autograd (Byte-Level Heap BPE, Strided Tensor & Reverse-Mode Autograd)](chuong_92.md)
- [Chương 93: Từ GPT-2 Cổ điển Đến Bộ giải mã Hiện đại — RMSNorm, RoPE/YaRN, SwiGLU, GQA, DeepSeek MLA, DeltaNet & MoE (Modern Transformer Decoder Architectures)](chuong_93.md)
- [Chương 94: Tiền huấn luyện (AdamW, Muon, WSD) & Động cơ Phục vụ Suy luận (PagedAttention, RadixAttention, Giải mã Suy đoán & Int8) (Pretraining Optimizers & LLM Serving Engine)](chuong_94.md)
- [Chương 95: Huấn luyện Hậu kỳ I — Tinh chỉnh Có Mặt nạ SFT, LoRA Trộn Không Chi phí, Mô hình Phần thưởng & Năm Hàm Ưu tiên DPO/IPO/SimPO/ORPO/KTO (Supervised Fine-Tuning, LoRA & Preference Alignment)](chuong_95.md)
- [Chương 96: Huấn luyện Hậu kỳ II — Học Tăng cường Có Phần thưởng Kiểm chứng RLVR: PPO + GAE So với GRPO / Dr. GRPO / DAPO / GSPO (Reinforcement Learning with Verifiable Rewards)](chuong_96.md)
- [Chương 97: Đại dự án Tích hợp II — Đường ống Micro-LLM Suy luận End-to-End Từ Byte-BPE Tới GRPO & Tác tử Gọi Công cụ Nội sinh (End-to-End Reasoning Micro-LLM & Native Tool Agent)](chuong_97.md) — **đọc sau cùng trong nhóm này**

# Chủ đề 28: OSCP Thế Hệ Mới — Bộ Công Cụ Khai Thác Bảo Mật & Tác Tử Pentest Tự Hành Bằng Rust 2024 Thuần std (Offensive Security Engineering & Autonomous Pentest Agent) — Chương 98 đến 105
<!-- 8 chương: Phòng thí nghiệm binary exploit, Bộ công cụ mạng, Động cơ khai thác web & LLM, Kerberos & tấn công thông tin xác thực, Động cơ leo thang đặc quyền, Xoay chiều & C2, và hai đại dự án Red Team + Tác tử Pentest Tự hành -->
- [Chương 98: Phòng thí nghiệm Khai thác Nhị phân — Mã Dính Lỗi, Mẫu Tuần hoàn, Mã hoá Shellcode & Chuỗi ROP (Binary Exploit Lab: Vulnerable Binaries, Cyclic Patterns, Shellcode Encoding & ROP Chains)](chuong_98.md)
- [Chương 99: Bộ Công cụ Thâm nhập Mạng — Proxy SOCKS5, Chuyển tiếp Cổng, Nhận dạng Dịch vụ & Đầu độc ARP/DNS (Network Pentest Toolkit: SOCKS5 Proxy, Port Forwarding, Service Fingerprinting & ARP/DNS Spoofing)](chuong_99.md)
- [Chương 100: Động cơ Khai thác Web & Kiểm thử Bảo mật LLM — SQLi Mù, LFI/RFI, JWT, Tiêm Lệnh & Tấn công Prompt AI (Web Exploit Engine & LLM Security: Blind SQLi, LFI, JWT, Command Injection & AI Prompt Attacks)](chuong_100.md)
- [Chương 101: Tấn công Thông tin xác thực & Kerberos — Bẻ khoá Băm, Giao thức Kerberos, RC4-HMAC/AES & Đột biến Từ điển (Credential Attacks: Hash Cracking, Kerberos Protocol, RC4-HMAC/AES & Wordlist Mutation)](chuong_101.md)
- [Chương 102: Động cơ Leo thang Đặc quyền — SUID/Sudo/Cron/Capabilities Linux, Token/Service/DLL Windows & Kiểm chứng Sự thật Nền (Privilege Escalation Engine: Linux & Windows PrivEsc with Ground-truth Verification)](chuong_102.md)
- [Chương 103: Xoay chiều Mạng & Khung Chỉ huy-Kiểm soát — Đường hầm SSH, Chuỗi SOCKS, C2 Mini & Kênh Mã hoá (Pivoting & C2: SSH Tunnels, SOCKS Relay, Mini C2 & Encrypted Channels)](chuong_103.md)
- [Chương 104: Đại dự án Tích hợp I — Bộ Công cụ Red Team Khai Thác Toàn Diện End-to-End kèm Chứng minh Khai thác (Red Team Exploit Kit with Proof-by-Exploitation)](chuong_104.md) — **đọc sau cùng trong nhóm này**
- [Chương 105: Đại dự án Tích hợp II — Tác tử Pentest Tự hành Đa Tác tử, Phần thưởng RL, Đối kháng Red-vs-Blue & Hiến pháp An toàn (Autonomous Multi-Agent Pentest: RL Reward, Red-vs-Blue Adversarial & Constitutional Safety)](chuong_105.md) — **đọc sau cùng trong nhóm này**

# Chủ đề 29: OSWP, Active Directory, OSINT & Red Team Methodology — Phần II
<!-- Phần mở rộng sau ch105: wireless security, Active Directory, Agentic OSINT thụ động, post-exploitation/persistence audit, methodology/reporting/CVSS và capstone đa module trên dữ liệu tổng hợp; không điều khiển radio, không socket/LDAP/Kerberos/OSINT network call hay thao tác OS thật; cloud pentest nằm ngoài phạm vi. -->
- [Chương 106: An ninh Không dây & Phòng lab OSWP Tổng hợp — RF, 802.11, WPA2/WPA3, Handshake, PMKID & Evil Twin (Wireless Security & OSWP Lab)](chuong_106.md)
- [Chương 107: Active Directory Fundamentals & Enumeration — Domain, LDAP, Kerberos, GPO, ACL & Typed Attack-Path Graph](chuong_107.md)
- [Chương 108: Active Directory Attack Paths & Detection — Roasting, Delegation, ACL, DCSync, PtH/OPtH & Precondition Graph](chuong_108.md)
- [Chương 109: Agentic OSINT & Evidence Graph — ReAct Harness, Sáu Nguồn Passive Giả, Provenance & Báo Cáo Tái Lập](chuong_109.md)
- [Chương 110: Post-Exploitation & Persistence Audit — Baseline Diff, Kiểm Kê Persistence, Lateral Graph, Telemetry & Cleanup Lũy Đẳng](chuong_110.md)
- [Chương 111: Methodology, Reporting, CVSS 3.1 & Legal — Rules of Engagement, Chuỗi Bằng Chứng, Tái Kiểm Thử & Báo Cáo Tất Định](chuong_111.md)
- [Chương 112: Red Team Capstone II — Tác tử Đa Module Tự Hành, Điều Phối Scope/Checkpoint, Đối Kháng Red-vs-Blue & Báo Cáo End-to-End](chuong_112.md) — **đọc sau cùng trong nhóm này**

# Chủ đề 30: Xây Dựng Công Cụ AI Hiện Đại Từ Số Không Bằng Rust Thuần & Lập Trình Hàm (Building Modern AI Developer Tools from Scratch in Pure Rust & FP) — Chương 113 đến 120

<!-- Phân tích mã nguồn thật và xây dựng lại từ con số 0 bảy hệ sinh thái công cụ AI mã nguồn mở tiêu biểu bằng Rust 2024 thuần std theo kiến trúc Lõi Thuần Hàm / Vỏ Mệnh Lệnh (Functional Core / Imperative Shell) kèm kiểm chứng luật đại số. -->

- [Chương 113: Xây Dựng OpenCode Từ Đầu — Event Sourcing CQRS, Phân Quyền Đại Số, Ảnh Chụp Merkle & Lõi Tác Tử Thuần Hàm (Building OpenCode from Scratch: Event Sourcing, Algebraic Policy & Merkle Snapshots)](chuong_113.md)
- [Chương 114: Xây Dựng Oh-My-OpenCode Từ Đầu — Định Tuyến Danh Mục, Hook Kleisli 5 Tầng, Cổng Lũy Đẳng & Vòng Lặp Bền Bỉ (Building Oh-My-OpenCode from Scratch: Category Routing, Kleisli Hooks & Continuation Loops)](chuong_114.md)
- [Chương 115: Xây Dựng OpenCode Rune Từ Đầu — Hạt Nhân Giao Diện Không Unsafe, Bộ Lập Lịch Kahn 4 Pha, Máy Trạng Thái Attempt & DSL UI Sinh (Building OpenCode Rune from Scratch: Safe Shell Kernel, Kahn Scheduler & Generative UI DSL)](chuong_115.md)
- [Chương 116: Xây Dựng Pi Từ Đầu — Tối Giản 4 Công Cụ, Chuyển Ngữ Cảnh Đa Nhà Cung Cấp, Cây Phiên JSONL & Bộ Kết Xuất TUI Vi Sai (Building Pi from Scratch: 4-Tool Core, Cross-Provider Handoff, JSONL Tree & Differential TUI)](chuong_116.md)
- [Chương 117: Xây Dựng Oh-My-Pi Từ Đầu — Đại Số Chỉnh Sửa Hashline v2, Luật Dòng Du Hành Thời Gian TTSR & Cô Lập Tác Tử Phụ CoW (Building Oh-My-Pi from Scratch: Hashline v2 Edit Algebra, TTSR Rollback & CoW Subagents)](chuong_117.md)
- [Chương 118: Xây Dựng OpenSEO Từ Đầu — Bộ Tách HTML Không DOM, Monoid Kiểm Toán, Đồ Thị Liên Kết & Đánh Giá Hiển Thị AI GEO (Building OpenSEO from Scratch: Zero-DOM Streaming Audit, Link-Graph Cycles & AI Visibility GEO)](chuong_118.md)
- [Chương 119: Xây Dựng OpenDesign Từ Đầu — Hợp Đồng Design Token 4 Tầng, Đồ Thị Cảnh Auto-Layout, Huet Zipper & Hội Đồng Thẩm Định Critique Theater (Building OpenDesign from Scratch: Token Compiler, Scene-Graph Zipper, Critique Theater & CLI Adapters)](chuong_119.md)
- [Chương 120: Đại Dự Án Tích Hợp III — Xưởng Tác Tử Lập Trình Hàm End-to-End Hợp Nhất Cả Bảy Kiến Trúc (Capstone III: End-to-End Functional Agentic Studio)](chuong_120.md) — **đọc sau cùng trong nhóm này**

# Chủ đề 31: Tác Tử AI Thực Chiến Bằng Rust Thuần std — Agent Harness (Practical AI Agent Harness in Pure std Rust) — Chương 121 đến 124

<!-- Chuyển thể toàn bộ 15 mô-đun khóa học Agent Harness (jiminelee/agent-harness-course, MIT) sang Rust 2024 thuần std không phụ thuộc ngoài: từ vòng lặp đa lượt, ngữ cảnh trượt, lập kế hoạch Typestate, Semaphore song song, HITL guardrails, JSONL tracing, MCP JSON-RPC 2.0 tới kiểm toán sẵn sàng sản xuất. -->

- [Chương 121: Từ Một Lời Gọi LLM Đến Vòng Lặp Tác Tử & Sổ Đăng Ký Công Cụ Định Kiểu (From Single LLM Call to Agent Loop & Typed Tool Registry)](chuong_121.md)
- [Chương 122: Ngữ Cảnh Trượt, Trí Nhớ Bền Vững, Lập Kế Hoạch Typestate & Tự Phục Hồi (Context Compaction, Persistent Memory, Typestate Planning & Self-Correction)](chuong_122.md)
- [Chương 123: Thực Thi Song Song Giới Hạn, Hàng Rào An Toàn HITL, Truy Vết Observability & Đa Tác Tử (Parallel Bounded Execution, Safety Guardrails, Tracing & Sub-Agents)](chuong_123.md)
- [Chương 124: Đại Dự Án Tích Hợp IV — Khai Thác Sản Xuất, Giao Thức MCP Thuần std & Kiểm Toán Sẵn Sàng (Capstone IV: Production Agent Harness, Pure-std MCP & Readiness Audit)](chuong_124.md) — **đọc sau cùng trong nhóm này**

# Chủ đề 32: Nền tảng Khoa học Máy tính & Hệ thống Cốt lõi Nâng cao (Advanced CS & Systems Core) — Chương 125 đến 129

<!-- Năm mảng nền tảng kinh điển đạt chuẩn giáo trình quốc tế bằng Rust 2024 thuần std: Đồng thời tầng thấp (Atomics, Memory Ordering, Pin, Lock-Free Treiber & Boehm SeqSnapshot), DSA nâng cao (AVL, LLRB, LazySegTree, Aho-Corasick, Bellman-Ford, Tarjan SCC, A*, Dinic Max-Flow), Trình biên dịch & Bytecode VM (Zero-copy Lexer, Pratt Parser, TypeChecker, Stack VM & Mark-Sweep GC), Động cơ SQL + CBO + ARIES 3 pha, và Mật mã học Ứng dụng hiện đại (Constant-time, ChaCha20-Poly1305 RFC 8439, HKDF RFC 5869, X25519 RFC 7748 & TLS 1.3 RFC 8446). -->

- [Chương 125: Đồng thời Tầng thấp — Atomics, Thứ tự Bộ nhớ, Pin & Cấu trúc Không Khóa (Low-Level Concurrency: Atomics, Memory Ordering & Lock-Free)](chuong_125.md)
- [Chương 126: Cấu trúc Dữ liệu & Thuật toán Nâng cao — AVL, Red-Black, Segment Tree, Aho-Corasick, SCC & Luồng Cực Đại (Advanced DSA: Balanced Trees, Strings & Network Flows)](chuong_126.md)
- [Chương 127: Trình Biên Dịch & Máy Ảo Bytecode Từ Số Không — Lexer, Pratt Parser, Type Checker & Stack VM (Crafting a Compiler & Bytecode VM)](chuong_127.md)
- [Chương 128: Động cơ Thực thi SQL, Bộ Tối ưu Hóa Truy vấn & Phục hồi ARIES (SQL Query Execution, CBO & ARIES Crash Recovery)](chuong_128.md)
- [Chương 129: Mật mã Học Ứng dụng Hiện đại — Constant-Time, ChaCha20-Poly1305, HKDF, X25519 & TLS 1.3 (Applied Modern Cryptography & TLS 1.3)](chuong_129.md)

# Chủ đề 33: Kiến trúc Giao thức Agent Hiệu năng cao — GraphProtocol GAP v1.5.1 (High-Throughput Agent Protocol: GraphProtocol GAP v1.5.1) — Chương 130 đến 134

<!-- Chuyển thể clean-room GraphProtocol (`GAP v1.5.1` / Milestones M17–M20, Apache-2.0) sang Rust 2024 thuần std (`#![forbid(unsafe_code)]`, 0 crate ngoài): Unified GAP Gateway, Progressive Discovery 651 token tĩnh & điểm hòa vốn ADR-017, DataLoaderBatcher chống N+1 (INV-18), Confluent Tree-Fold (FLOW-013), System-1 Routing không sinh token (INV-17), M18 NOUL/Conformal & CalibrationTable (ADR-054, RTE-067); Zero-Trust Cedar RBAC (INV-04/09), Rule-of-Two Taint Spotlighting, Redactor, SSRF IPv4/IPv6 CIDR, AntiHarvest (GQL-063..064), Offline LAN TOFU (ADR-049) & Biên lai băm nối chuỗi (REC-005); Safe-Rust LMAX Disruptor (`RUN-100..105`, CachePadded<64B>, SPSC/MPSC/SPMC, Diamond 3 làn WAL, Cancel-on-Drop INV-12, MicroBatchCoalescer); Capstone V GAPB 10-byte Binary Wire, Auto-Negotiation, Two-Tier Fast-Path Cache (`RUN-106..108`), Hot-Toggle Transports & CUA-014/015; Semantic-First Computer Use (`CUA-001..016`, `ADR-055`, `ADR-056`); và M20 Full-Workspace Security/Concurrency/Contract Hardening (`safe_fetch_limit`, `CidrBlock` IMDS overlap, `PublishGuard`, `ParkSignal`, `GAPB_KNOWN_FLAGS_MASK`, `RUN-060`, `GatewayAdmission`, `canonicalize_hotkey`, `gap-approval-v2`). -->

- [Chương 130: Cổng GAP Hợp nhất, Khám phá Lũy tiến & Định tuyến System-1 (Unified GAP Gateway, Progressive Discovery & System-1 Routing)](chuong_130.md)
- [Chương 131: Quản trị Tác tử Zero-Trust — Cedar RBAC, Rule-of-Two, SSRF CIDR & Biên lai Nối chuỗi (Zero-Trust Agent Governance: Cedar RBAC, Taint Spotlighting, SSRF & Receipts)](chuong_131.md)
- [Chương 132: Động cơ LMAX Disruptor Thuần Safe Rust — Ring Buffers, Cache Padding & Diamond Audit (Safe-Rust LMAX Disruptor: Ring Buffers, Cache Padding & Micro-Batching)](chuong_132.md)
- [Chương 133: Đại Dự Án Tích Hợp V — Giao thức Nhị phân GAPB, Cache Hai Tầng & Kênh Bật Tắt Nóng (Capstone V: GAPB Binary Wire, Two-Tier Fast-Path & Hot-Toggle Transports)](chuong_133.md)
- [Chương 134: Điều khiển Máy tính & Trình duyệt Ngữ nghĩa — W3C WebMCP, RFC 6455 & Panic-Free UI Graph (Semantic-First Computer Use, W3C WebMCP & Panic-Free UI Graph)](chuong_134.md) — **đọc sau cùng trong nhóm này**

---

[Phụ lục A: Bản đồ đầy đủ 24 Cấu trúc Đại số của Fantasy Land trong Rust](PHU_LUC_A_FANTASY_LAND.md)
[Bảng thuật ngữ Việt–Anh (Vietnamese–English Glossary)](GLOSSARY.md)
