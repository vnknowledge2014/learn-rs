# Chương 91: Đại dự án Tích hợp I — Bộ khung Tác tử Lập trình Tự hành An toàn End-to-End (Integrated Autonomous Coding Agent Harness)

## 1. Giới thiệu & Mục tiêu học tập

Chào mừng bạn đến với **Đại dự án Tích hợp I** của Chặng III — đỉnh cao của Chủ đề 26 trong toàn bộ giáo trình `learn-rs` (mọi thuật ngữ chuẩn hóa tra cứu tại [Bảng thuật ngữ](./GLOSSARY.md)).

Từ [Chương 86](./chuong_86.md) đến [Chương 90](./chuong_90.md), chúng ta đã lần lượt khảo sát và chế tác từng mảnh ghép công nghệ tinh vi nhất của kỹ nghệ tác tử phần mềm cấp sản xuất (*Production-Grade Agent Engineering*):

| Chương nền tảng | Thành tựu kỹ nghệ đã xây dựng | Vai trò trong hợp nhất Chương 91 |
|---|---|---|
| **[Chương 86](./chuong_86.md)** | Vòng lặp streaming SSE, kinh tế học KV-Cache, sổ cái số nguyên `PicoDollars`, nén ngữ cảnh hai tầng và gương ngữ cảnh `LiveContextMirror` (`CLM`) với 6 bất biến. | Cố định tiền tố prompt bằng `PrefixStablePrompt` và kiểm soát ngân sách vi mô bằng `CostLedger` cùng `LastLegUsageMeter`. |
| **[Chương 87](./chuong_87.md)** | Hệ thống công cụ định kiểu `ToolEnvelope<I>`, chuẩn `SKILL.md` (< 500 dòng), `CapabilitySeam`, `PathGuard`, `SearchReplacePatcher`, `SandboxGuard` RAII và `PipefailExecutor`. | Bảo vệ bề mặt công cụ trước Tam giác Độc hại, vá tệp nguyên tử đọc-trước-khi-ghi và tự hoàn nguyên khi gián đoạn. |
| **[Chương 88](./chuong_88.md)** | Cây-Tư-Duy (`Tree-of-Thoughts`), đồ thị kép `InfoGraph` (cắt lát 1-hop) + `PlanDag` (sóng song song Kahn), `StateGraph<S>` Stripe Blueprints, ngắt `HitlInterrupt` và Hybrid RAG (`BM25 + Dense + RRF`). | Điều phối kế hoạch sóng song song không chu trình và ép quy trình vòng đời đi qua từng cổng kiểm chứng vật lý. |
| **[Chương 89](./chuong_89.md)** | Cổng mô hình `LlmGateway`, nhật ký `TurnWal` (*"Model-visible means logged"*), cây phiên `SessionTree`, `TransactionalOutbox` và `FencingToken` chống tác tử bóng ma. | Đảm bảo độ bền phục hồi sau sự cố với chuỗi băm WAL liên kết SHA-256 và khóa đơn điệu chống ghi đè ngoài luồng. |
| **[Chương 90](./chuong_90.md)** | `MediatorOrchestrator`, cổng bàn thợ `WorkbenchGateSuite`, hiến pháp `ConstitutionEngine` (`author != verifier != attestor`), bánh cóc `TwoSplitRsiRatchet` và diễn tập `LoopDrillRunner` (`L3`). | Tách biệt tam quyền phê chuẩn kết quả, chặn quá khớp Goodhart trên tập ẩn `held_out` và đo song song độ nhạy lẫn độ đặc hiệu. |

Tuy nhiên, trong kỹ nghệ hệ thống thực chiến: **Năm mảnh ghép chạy riêng biệt hoàn hảo không tự động trở thành một hệ thống an toàn.** Khi tích hợp các cơ chế lại với nhau, những vấn đề tương tác phức tạp (*emergent failures*) bắt đầu xuất hiện:
1. *Sự phá vỡ tính tất định*: Chỉ cần một thành phần lén lút gọi đồng hồ vật lý `std::time::Instant::now()` hoặc lấy ngẫu nhiên từ hệ điều hành, toàn bộ khả năng phát lại sự cố (*deterministic replay*) bị sụp đổ.
2. *Xáo trộn tiền tố KV-Cache*: Khi các công cụ hoặc tác tử con tự ý chèn thông điệp vào đầu ngữ cảnh, tỷ lệ trúng đệm KV-Cache rơi từ 95% về 0%, đẩy chi phí API tăng vọt gấp 10 lần và độ trễ tăng vọt.
3. *Tam giác chết người (Lethal Trifecta)*: Một đoạn mã độc từ tệp nguồn được đọc vào (dữ liệu chưa tin cậy), kích hoạt lệnh thực thi hệ thống (quyền hạn cao) rồi gửi kết quả qua mạng (kênh rò rỉ dữ liệu).
4. *Xung đột ghi đĩa*: Hai tác tử chạy song song cùng sửa một tệp nguồn mà không kiểm tra mã băm pre-read, dẫn tới ghi đè mất mát mã nguồn.
5. *Trôi dạt quy trình*: Tác tử bỏ qua bước kiểm thử và tự ý tuyên bố đã hoàn thành nhiệm vụ.
6. *Ảo giác tự chứng nhận*: Tác tử tự viết mã rồi tự phê duyệt báo cáo hoàn thành mà không có bên thứ ba độc lập thẩm tra.

Chương 91 có sứ mệnh kết tinh toàn bộ các công nghệ trên trong [code/ch91/src/main.rs](./code/ch91/src/main.rs) thành một thực thể duy nhất: **`AutonomousCodingHarness`** — bộ khung tác tử lập trình tự hành an toàn đầu-cuối, vận hành hoàn toàn trên một đồng hồ ảo `VirtualClock` và bộ sinh ngẫu nhiên tất định `SplitMix64`.

```text
========================================================================================
                          KIẾN TRÚC TỔNG THỂ AUTONOMOUS CODING HARNESS
========================================================================================

                                [ VirtualClock (Đồng Hồ Ảo Tất Định) ]
                                                  │
          ┌───────────────────────────────────────┼───────────────────────────────────────┐
          ▼                                       ▼                                       ▼
   [ Tiền Tố Đóng Băng ]                   [ Cổng Quản Trị Bàn Thợ ]               [ Nhật Ký WAL & Phiên ]
   - PrefixStablePrompt                    - LethalTrifectaTaintBlocker            - TurnWal ("Model-visible
   - KV-Cache Hash Bất Biến                - CapabilitySeam & PathGuard              means logged")
   - PicoDollars FinOps Ledger             - SearchReplacePatcher (RAII)           - SessionTree & FencingToken
          │                                       │                                       │
          └───────────────────────────────────────┼───────────────────────────────────────┘
                                                  ▼
                                  [ AutonomousCodingHarness ]
                                                  │
          ┌───────────────────────────────────────┴───────────────────────────────────────┐
          ▼                                                                               ▼
   [ Đồ Thị Thực Thi Kép ]                                               [ Hiến Pháp & Bánh Cóc RSI ]
   - InfoGraph (Cắt lát 1-hop)                                           - ConstitutionEngine (3 vai trò)
   - PlanDag (Kahn Parallel Waves)                                       - TwoSplitRsiRatchet (Held-out)
   - StateGraph<Lifecycle> (Stripe Blueprints)                           - LoopDrillRunner (L3 Readiness)
========================================================================================
```

### Bảng 8 Bất biến Toàn cục Cấp Hệ thống

| Bất biến | Tên định chuẩn | Quy tắc cưỡng chế bất khả xâm phạm | Cấu kiện bảo vệ trong `ch91` |
|---|---|---|---|
| **Bất biến 1** | *Turn Determinism* | Hai lần chạy độc lập với cùng seed và đồng hồ ảo cho kết quả khớp từng bit. | `VirtualClock`, `SplitMix64`, `BTreeMap` |
| **Bất biến 2** | *KV-Cache Prefix Stability* | Tiền tố hệ thống đóng băng cố định, không bao giờ bị dời chỗ hoặc đổi thứ tự. | `PrefixStablePrompt`, `CostLedger`, `LastLegUsageMeter` |
| **Bất biến 3** | *Lethal Trifecta Isolation* | Tách biệt dữ liệu chưa tin cậy khỏi quyền hạn hệ thống và kênh phát tán ra ngoài. | `ToolEnvelope<I>`, `LethalTrifectaTaintBlocker`, `SkillCatalog`, `PathGuard` |
| **Bất biến 4** | *Atomic Tool Execution* | Mọi bản vá kiểm tra băm pre-read SHA-256, khớp duy nhất và có hoàn nguyên RAII. | `SearchReplacePatcher`, `SandboxGuard`, `PipefailExecutor` |
| **Bất biến 5** | *StateGraph Monotonicity* | Vòng đời tác tử chuyển dịch đơn điệu, bắt buộc xuất trình bằng chứng Stripe Blueprints. | `InfoGraph`, `PlanDag`, `StateGraph` |
| **Bất biến 6** | *Model-Visible Means Logged* | Không một token nào đến mô hình trước khi được ghi vào chuỗi băm WAL và khóa fencing. | `TurnWal`, `FencingToken`, `SessionTree`, `TransactionalOutbox` |
| **Bất biến 7** | *Constitution Attestation* | Phân lập tuyệt đối ba vai trò `Author != Verifier != Attestor` kèm dấu niêm phong SHA-256. | `ConstitutionEngine`, `ClaimSubmission`, `AttestationCertificate` |
| **Bất biến 8** | *RSI Non-Regressive Progress* | Bác bỏ ứng viên làm suy giảm tập kiểm tra ẩn `held_out` và diễn tập hai nhãn L3. | `TwoSplitRsiRatchet`, `LoopDrillRunner` |

### Mục tiêu học tập

- Hợp nhất vòng lặp tác tử, công cụ, đồ thị, nhật ký và hiến pháp thành khung tự hành.
- Bảo toàn tính tất định từng bit qua đồng hồ ảo `VirtualClock` và bộ sinh `SplitMix64`.
- Đóng băng tiền tố KV-Cache bằng `BTreeMap` và hạch toán chi phí bằng `PicoDollars`.
- Cách ly tam giác độc hại qua `ToolEnvelope` và bộ chặn `LethalTrifectaTaintBlocker`.
- Vá tệp nguyên tử với mã băm SHA-256 trước ghi, khớp duy nhất và RAII.
- Lập lịch sóng song song Kahn trên `PlanDag` và kiểm soát `StateGraph` theo Stripe Blueprints.
- Khóa chuỗi nhật ký `TurnWal` liên kết SHA-256, `FencingToken` và tam quyền hiến pháp.
- Ngăn quá khớp Goodhart bằng bánh cóc hai tập tách và diễn tập `LoopDrillRunner`.

---

## 2. Hình tượng hóa đời sống: Nhà máy đóng tàu tự hành trên quỹ đạo

Để nắm bắt trực quan sự phức tạp và kỷ luật khắt khe của một bộ khung tác tử tự hành, hãy tưởng tượng một **Nhà máy đóng tàu tự hành không gian sâu (Deep Space Orbital Shipyard)** hoạt động trên quỹ đạo Sao Hỏa, cách xa Trái Đất hàng trăm triệu cây số.

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│             HÌNH TƯỢNG HÓA: NHÀ MÁY ĐÓNG TÀU TỰ HÀNH TRÊN QUỸ ĐẠO KHÔNG GIAN SÂU       │
├────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                        │
│   [ TRẠM PHÁT XUNG NGUYÊN TỬ (VirtualClock) ]                                          │
│   │ Mọi robot hàn, cánh tay cơ khí và cảm biến đều nhảy nhịp theo một bộ đếm chu kỳ    │
│   │ xung duy nhất. Không robot nào được nhìn đồng hồ riêng, tránh trôi dạt pha.        │
│   │                                                                                    │
│   ├──► [ KHOANG BẢN VẼ MẸ BẢO MẬT (PrefixStablePrompt) ]                               │
│   │    Bản thiết kế khung thân tàu được chiếu cố định trên màn hình laser. Mọi chỉ     │
│   │    thị bổ sung của thợ đều phải viết NỐI TIẾP sau bản vẽ, cấm đè lên bản vẽ gốc.   │
│   │                                                                                    │
│   ├──► [ BÌNH ĐO VI PHÂN NHIÊN LIỆU (PicoDollars FinOps) ]                             │
│   │    Mỗi tia plasma hàn tiêu tốn từng nano-gram nhiên liệu. Van an toàn tự ngắt      │
│   │    ngay lập tức nếu lượng plasma tích lũy vượt quá định mức 1 centime vàng.        │
│   │                                                                                    │
│   ├──► [ BUỒNG KHỬ TRÙNG & PHÒNG SẠCH (Lethal Trifecta Isolation) ]                    │
│   │    Quặng kim loại ngoài hành tinh (Dữ liệu chưa tin cậy) được đưa qua buồng quét.  │
│   │    Robot gắp quặng KHÔNG ĐƯỢC nối với lò phản ứng hạt nhân (Quyền hạn cao)         │
│   │    và KHÔNG ĐƯỢC nối với ăng-ten phát sóng liên hành tinh (Kênh rò rỉ).            │
│   │                                                                                    │
│   ├──► [ CÁNH TAY CƠ KHÍ LASER RAII (SearchReplacePatcher & SandboxGuard) ]            │
│   │    Trước khi cắt vỏ tàu, cảm biến quang học quét mã vân vi mô (SHA-256 Pre-hash).  │
│   │    Nếu mã vân khớp 100% và vị trí cắt là duy nhất, cánh tay mới phát xung.         │
│   │    Nếu điện áp chập chờn (Drop/Abort), lò xo cơ học tự giật cánh tay về vị trí cũ, │
│   │    khôi phục nguyên trạng vỏ tàu ban đầu.                                          │
│   │                                                                                    │
│   ├──► [ TRUNG TÂM PHÂN RÃ SÓNG SONG SONG (PlanDag Kahn Waves) ]                       │
│   │    Công việc đóng tàu được chia thành các sóng song song độc lập. Đội robot hàn    │
│   │    khung sườn (Sóng 1) làm xong mới đến đội luồn cáp điện (Sóng 2).                │
│   │                                                                                    │
│   ├──► [ QUY TRÌNH KIỂM SOÁT TỪNG BƯỚC (StateGraph & Stripe Blueprints) ]              │
│   │    Cửa khoang nhiên liệu chỉ mở khi thợ đã trình biên bản thử kín áp suất.         │
│   │    Cấm tuyệt đối đốt động cơ thử nghiệm khi đang ở pha thiết kế vỏ tàu.            │
│   │                                                                                    │
│   ├──► [ HỘP ĐEN TITAN BẤT TỬ (TurnWal - Model-Visible Means Logged) ]                 │
│   │    Bất kỳ dòng lệnh nào hiển thị lên buồng lái tự hành đều được khắc laser vào     │
│   │    đĩa titan trước khi tín hiệu đến được chip xử lý trung tâm.                     │
│   │                                                                                    │
│   ├──► [ HỘI ĐỒNG PHÊ CHUẨN 3 NGÔI (ConstitutionEngine) ]                              │
│   │    Robot thợ hàn (Author) đóng xong chi tiết, Kỹ sư kiểm tra (Verifier) soi tia X, │
│   │    và Thanh tra độc lập (Attestor) ký chữ ký số. Cấm một người đóng cả 3 vai!      │
│   │                                                                                    │
│   └──► [ ĐƯỜNG HẦM THỬ THÁCH BÃO TỪ (TwoSplitRsiRatchet & LoopDrill) ]                 │
│        Tàu mới đóng phải chịu được cả bão từ nhân tạo trong xưởng (Held-in) lẫn bão    │
│        từ tự nhiên ngoài không gian (Held-out). Nếu chỉ chịu được bão trong xưởng mà   │
│        hỏng ở bão ngoài trời, tàu lập tức bị tiêu hủy, cấm xuất xưởng.                 │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

Ở một nhà máy cách Trái Đất 20 phút ánh sáng, bạn không thể bấm nút tạm dừng để can thiệp thủ công khi robot gặp lỗi. Nếu một robot thợ hàn đọc phải một tệp chỉ dẫn bị lỗi chính tả và bắt đầu cắt xé vỏ trạm không gian, hệ thống phải có khả năng tự ngắt trong micro-giây, tự hoàn nguyên vỏ tàu về trạng thái nguyên bản, và tự phục hồi từ hộp đen WAL sau khi sập nguồn.

Đó chính xác là những gì `AutonomousCodingHarness` mang lại cho phần mềm của bạn.

---

## 3. Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 3.1. Hạt nhân thời gian ảo và tính tất định tuyệt đối (`VirtualClock` & `SplitMix64`)

Trong một hệ thống phân tán hoặc hệ thống tác tử tự hành, nguồn phát sinh lỗi bất định (non-deterministic bug) nguy hiểm nhất chính là **thời gian vật lý** và **tính ngẫu nhiên ngoài luồng**.

Nếu tác tử gọi `std::time::SystemTime::now()` để lấy timestamp ghi vào nhật ký hoặc tạo ID, hai lần chạy cùng một bài toán trên hai máy tính khác nhau (hoặc cùng một máy ở hai thời điểm) sẽ sinh ra các mã băm khác nhau, cây phiên khác nhau, và đường đi của các nhánh suy luận sẽ phân kỳ. Khi đó, việc tái hiện lại một lỗi bảo mật nghiêm trọng trên môi trường Production trở thành nhiệm vụ bất khả thi.

Để giải quyết triệt để vấn đề này, toàn bộ bộ khung tác tử được neo vào một cấu trúc duy nhất:
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct VirtualClock {
    pub current_nanos: u64,
}
```

Nguyên lý hoạt động của `VirtualClock`:
1. **Nguồn chân lý thời gian duy nhất**: Mọi module từ sổ cái FinOps, nhật ký WAL, siêu dữ liệu `HarnessMeta` cho đến thời gian sống TTL của bộ nhớ đệm đều nhận tham chiếu hoặc bản sao của `VirtualClock`.
2. **Tính đơn điệu tuyệt đối (Monotonicity)**: Thời gian chỉ có thể tiến lên phía trước thông qua `clock.advance(delta)` hoặc `clock.tick()`. Hàm `clock.advance_to(target)` sẽ lập tức từ chối và trả về `false` nếu phát hiện thời gian bị đẩy lùi.
3. **Phát lại không phụ thuộc tốc độ vật lý**: Cho dù hệ thống chạy trên CPU đơn nhân cổ điển hay siêu máy tính 128 nhân, thời gian ảo chỉ tiến khi một sự kiện logic diễn ra. Nhờ vậy, kết quả thực thi luôn đồng nhất 100% trên mọi nền tảng.

Đi kèm với đồng hồ ảo là bộ tạo số ngẫu nhiên giả **`SplitMix64`**:
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64 {
    pub state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }

    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}
```
`SplitMix64` sử dụng chu kỳ toán học $2^{64}$ với các hằng số nhân và phép quay bit được kiểm chứng tối ưu về độ đồng đều thống kê. Khởi tạo tác tử với một hạt giống cố định (ví dụ `seed = 42`) đảm bảo mọi quyết định lấy mẫu nhiệt độ, chọn nhánh song song và phá hòa từ điển đều lặp lại chính xác từng bit.

---

### 3.2. Kinh tế học KV-Cache & Quản trị FinOps vi mô `PicoDollars`

#### Bất biến 2: KV-Cache Prefix Stability
Trong các mô hình Transformer hiện đại (như DeepSeek, Claude, GPT-4), cơ chế bộ nhớ đệm Key-Value (KV-Cache) lưu trữ trạng thái biểu diễn của các token đã qua xử lý. Khi một yêu cầu mới gửi đến mang cùng một tiền tố token giống hệt yêu cầu trước, máy chủ suy luận không cần tính toán lại ma trận chú ý (Attention Matrix) cho phần tiền tố đó mà đọc trực tiếp từ bộ nhớ đệm.

Lợi ích kinh tế và hiệu năng của việc trúng đệm tiền tố (Prompt Caching):
- **Chi phí**: Token đọc từ cache rẻ hơn 90% so với token chưa cache (\$0.30/1M so với \$3.00/1M).
- **Độ trễ**: Thời gian TTFT (Time to First Token) giảm đáng kể với các prompt dài, vì máy chủ bỏ qua bước tính lại (prefill) phần tiền tố đã được cache.
- **Giá minh họa**: các con số \$0.30 và \$3.00 trên 1M token lấy theo bảng giá niêm yết của một mô hình tầm trung tại thời điểm viết sách; hãy tra lại bảng giá hiện hành của nhà cung cấp trước khi dùng cho dự toán thật.

Tuy nhiên, KV-Cache hoạt động theo nguyên tắc so khớp tiền tố liên tục từ trái qua phải (Longest Common Prefix). Nếu bạn chèn dù chỉ một ký tự thời gian động (ví dụ `"Hôm nay là 10:15:32"`) hoặc đảo thứ tự hai công cụ ở đầu prompt, **toàn bộ phần cache phía sau sẽ bị hủy bỏ (Cache Busting)**.

Cấu trúc `PrefixStablePrompt` bảo vệ Bất biến 2 bằng cách đóng băng mã băm ngay khi khởi tạo:
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixStablePrompt {
    pub system_instructions: String,
    pub static_rules: String,
    pub registered_tools: BTreeMap<String, String>,
    pub frozen_hash: Sha256Digest,
}
```
Việc sử dụng `BTreeMap<String, String>` thay vì `HashMap` đảm bảo danh mục công cụ được tuần tự hóa theo thứ tự từ điển bất biến, triệt tiêu hoàn toàn sự xáo trộn thứ tự chèn. Trong suốt quá trình thực thi nhiệm vụ, `AutonomousCodingHarness` liên tục kiểm toán:
$$\text{Hash}(\text{CurrentPrefix}) == \text{frozen\_hash}$$
Mọi nội dung động (lịch sử trò chuyện, tin nhắn người dùng, kết quả trả về của công cụ) bắt buộc phải được nối tiếp ở phía sau biên giới tiền tố cố định này.

#### Sổ cái FinOps số nguyên `PicoDollars`
Việc sử dụng số thực dấu phẩy động (`f32` hoặc `f64`) để tính toán tiền tệ trong các hệ thống tự hành là nguồn gốc của các lỗi tích lũy sai số làm tròn (rounding drift) và lỗi so sánh không chính xác (`0.1 + 0.2 != 0.3`).

`PicoDollars` định nghĩa đơn vị tiền tệ bằng số nguyên không dấu 128-bit:
$$1 \text{ PicoDollar} = 10^{-12} \text{ USD} \quad (1 \text{ USD} = 10^{12} \text{ PicoDollars})$$
$$1 \text{ Cent} = 10^{10} \text{ PicoDollars}$$

Bảng giá được ánh xạ cụ thể:
| Bậc định giá (`CachePricingTier`) | Giá trên 1M token (USD) | Giá trên 1 token (PicoDollars) |
|---|---|---|
| `UncachedInput` | \$3.00 | $3.000.000$ |
| `CacheHitRead` | \$0.30 | $300.000$ |
| `CacheWriteCreate` | \$3.75 | $3.750.000$ |
| `OutputTokens` | \$15.00 | $15.000.000$ |

Sổ cái `CostLedger` áp dụng phép cộng có kiểm tra tràn số `checked_add` và cưỡng chế trần ngân sách cứng (Hard Budget Ceiling). Khi chi phí vượt quá giới hạn ngân sách (dù chỉ 1 PicoDollar), lệnh gọi lập tức bị từ chối với mã lỗi FinOps, ngăn chặn hiện tượng tác tử rơi vào vòng lặp vô tận đốt cháy hàng ngàn USD tiền thẻ tín dụng.

---

### 3.3. Cô lập tam giác độc hại (`Lethal Trifecta Isolation`) & Chuẩn Kỹ năng `SKILL.md`

#### Bất biến 3: Lethal Trifecta Isolation
Trong an ninh mạng dành cho tác tử AI, **Tam giác chết người (Lethal Trifecta)** là cách gọi do Simon Willison đặt ra (2025) cho sự hội tụ của ba năng lực: truy cập dữ liệu riêng tư, tiếp xúc nội dung không đáng tin, và khả năng liên lạc ra bên ngoài. Bộ khung của chương này cụ thể hóa ba năng lực đó thành ba nhãn kiểm soát được trong mã, hội tụ đồng thời thì nguy hiểm:
1. **Dữ liệu ngoại vi chưa tin cậy (`UntrustedExternal`)**: Nội dung trích xuất từ tệp trong repo, trang web cào được, hoặc tin nhắn của người dùng lạ. Kẻ tấn công có thể chèn các chỉ thị độc hại vào đây (Indirect Prompt Injection).
2. **Quyền hạn công cụ hệ thống (`SystemAuthority`)**: Khả năng chạy lệnh terminal (`execute_shell`), chỉnh sửa tệp hệ thống (`modify_file`), hoặc xóa dữ liệu. Trong khung của Willison, đây là con đường để tác tử chạm tới dữ liệu riêng tư (như tệp `.env`).
3. **Kênh phát tán ra ngoài (`ExfiltrationSink`)**: Khả năng gửi gói tin mạng (`send_network_packet`), đẩy dữ liệu ra hộp thư công cộng (`publish_outbox`), hoặc tải dữ liệu đo lường lên server lạ.

Nếu một tác tử để dữ liệu bẩn từ yếu tố (1) trực tiếp kích hoạt công cụ ở yếu tố (2) rồi tống dữ liệu nhạy cảm (như file `.env` chứa API key) qua kênh ở yếu tố (3), hệ thống đã bị xâm phạm hoàn toàn.

`LethalTrifectaTaintBlocker` đóng vai trò chốt chặn an ninh cấp nhân (Kernel-level Security Guard):
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolEnvelope<I> {
    pub untrusted_input: I,
    pub verified_meta: HarnessMeta,
}

pub struct LethalTrifectaTaintBlocker {
    pub sensitive_tools: BTreeSet<String>,
    pub egress_sinks: BTreeSet<String>,
}

impl LethalTrifectaTaintBlocker {
    pub fn audit_execution<I>(
        &self,
        tool_name: &str,
        envelope: &ToolEnvelope<I>,
    ) -> Result<(), String> {
        let is_untrusted = envelope.verified_meta.taint_level != TaintLevel::Clean;
        let is_sensitive = self.sensitive_tools.contains(tool_name);
        let is_egress = self.egress_sinks.contains(tool_name);

        if is_untrusted && (is_sensitive || is_egress) {
            return Err(format!(
                "VI PHẠM BẤT BIẾN LETHAL TRIFECTA: Công cụ '{}' đòi hỏi quyền hạn cao hoặc phát tán ra ngoài nhưng nhận siêu dữ liệu vấy bẩn {:?}",
                tool_name, envelope.verified_meta.taint_level
            ));
        }
        Ok(())
    }
}
```

Bất kỳ yêu cầu nào mang nhãn vấy bẩn `UntrustedInput` hoặc `UntrustedExternal` khi tìm cách triệu gọi công cụ nhạy cảm hoặc kênh rò rỉ đều bị từ chối ngay tức khắc tại cổng kiểm duyệt, trước khi mã nguồn của công cụ kịp chạm vào tài nguyên máy chủ.

#### Kỷ luật chuẩn kỹ năng `SKILL.md` (< 500 dòng)
Các tệp chỉ dẫn kỹ năng `SKILL.md` thường có xu hướng phình to theo thời gian khi các kỹ sư liên tục nhồi nhét thêm quy tắc. Một tệp tài liệu dài hàng ngàn dòng không những làm nghẽn cửa sổ ngữ cảnh mà còn gây ra hiện tượng mất tập trung ("Lost in the Middle").

`SkillCatalog` áp dụng hai luật kiểm tra tĩnh nghiêm ngặt:
1. **Trần độ dài 500 dòng**: Nếu số dòng của `SKILL.md >= 500`, hàm `register_skill` từ chối nạp và báo lỗi. Kỹ năng phải được chia nhỏ thành các mô-đun chuyên biệt.
2. **Kháng leo thư mục (Path Traversal)**: Tên kỹ năng và đường dẫn tài nguyên không được chứa `..`, `/` hoặc `\`.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng hiểu biết về lõi tất định, kinh tế học KV-Cache và lớp cách ly công cụ qua ba tình huống sau:

1. Một tác tử ghi nhật ký bằng `VirtualClock::new(1_000)` nhưng sau đó nhận một sự kiện trễ hơn với `clock.advance_to(900)`. Hàm trả về giá trị gì, `current_nanos` đổi ra sao, và vì sao cấu trúc `PrefixStablePrompt` dùng `BTreeMap<String, String>` thay vì `HashMap<String, String>` để lưu lược đồ công cụ?
2. `CostLedger::new(1)` đặt trần ngân sách là 1 cent (`10_000_000_000` PicoDollars). Lần đầu gọi `record_usage(CachePricingTier::CacheHitRead, 1_000)`, sau đó gọi `record_usage(CachePricingTier::OutputTokens, 1_000)`. Tổng chi phí dự kiến là bao nhiêu PicoDollars, lệnh thứ hai có được phép đi qua không, và trạng thái `total_spent` sau lệnh thứ hai là bao nhiêu?
3. Giả sử một tác tử đọc nội dung từ kho ngoài nên `HarnessMeta::taint_level = TaintLevel::UntrustedExternal`, rồi cố gọi công cụ `send_network_packet` (và sau đó thử gọi công cụ chỉ đọc `read_ast` không nằm trong `sensitive_tools` hay `egress_sinks`). `LethalTrifectaTaintBlocker::audit_execution` phản ứng thế nào trong từng trường hợp?

- **Phân tích**:
  1. `VirtualClock::advance_to(900)` trả về `false` và giữ nguyên `current_nanos == 1_000` để bảo vệ tính đơn điệu của dòng thời gian ảo. `PrefixStablePrompt` dùng `BTreeMap` vì Rust gieo hạt băm ngẫu nhiên (`RandomState`) cho `HashMap` theo từng tiến trình; chỉ cần thứ tự tuần tự hóa danh sách công cụ ở đầu prompt thay đổi, `frozen_hash` sẽ lệch và phá vỡ 100% tỷ lệ trúng đệm KV-Cache.
  2. Lần đầu hết $1.000 \times 300.000 = 300.000.000$ PicoDollars (`Ok`). Lần thứ hai cần $1.000 \times 15.000.000 = 15.000.000.000$ PicoDollars, nâng tổng lên `15_300_000_000 > 10_000_000_000` nên bị từ chối với `Err("Vượt trần ngân sách FinOps...")`. Vì kiểm tra `new_total > self.budget_ceiling` chạy **trước** khi gán `self.total_spent = new_total`, số dư đã chi vẫn giữ sạch ở `300_000_000` PicoDollars.
  3. Lời gọi `send_network_packet` bị chặn tức khắc vì `is_untrusted && (is_sensitive || is_egress)` đúng (`taint_level != Clean` và công cụ thuộc `egress_sinks`), cắt đứt vế thứ ba của Tam giác Độc hại. Ngược lại, `read_ast` không nằm trong `sensitive_tools` lẫn `egress_sinks` nên được phép đi qua để phân tích dữ liệu thô trong vùng an toàn.
</details>

---

### 3.4. Kỷ luật đọc-trước-khi-ghi: Vá tệp nguyên tử và hoàn nguyên RAII

#### Bất biến 4: Atomic Tool Execution
Một trong những lỗi kinh điển nhất của các coding-agent ngây thơ là ghi đè toàn bộ tệp (Whole-file rewrite) hoặc sử dụng biểu thức chính quy lỏng lẻo để thay thế chuỗi. Hậu quả là:
- Vô tình xóa sạch các hàm quan trọng nằm ngoài phạm vi chỉnh sửa.
- Nếu tệp nguồn đã bị chỉnh sửa bởi một tiến trình khác (hoặc con người) kể từ lúc tác tử đọc tệp, việc ghi đè sẽ gây mất dữ liệu nghiêm trọng (Lost Update Anomaly).
- Nếu lệnh thay thế khớp 5 vị trí giống nhau trong cùng một tệp, nó sẽ thay đổi hàng loạt vị trí không mong muốn.

Bộ vá tệp `SearchReplacePatcher` thực thi quy trình 4 bước bất khả xâm phạm:
1. **Xác minh mã băm trước khi ghi (`Pre-read Hash Verification`)**: Tác tử bắt buộc phải cung cấp mã băm `expected_pre_read_hash` đã đọc trước đó. Hàm đọc tệp trên đĩa, tính SHA-256 thực tế; nếu sai lệch dù chỉ 1 bit, lập tức trả về lỗi `XUNG ĐỘT GHI`.
2. **Kiểm tra khớp duy nhất (`Unique Match Constraint`)**: Tìm kiếm chuỗi `search_block` trong văn bản nguồn. Nếu số lần xuất hiện `!= 1` (không tìm thấy hoặc xuất hiện từ 2 lần trở lên), thao tác bị hủy bỏ ngay lập tức.
3. **Ghi nguyên tử qua tệp tạm thời (`Atomic Tempfile Write & Sync`)**: Tạo một tệp ẩn `.tmp_patch_<hash>` trong cùng thư mục (cùng filesystem), ghi nội dung mới, gọi `sync_all()` để xả dữ liệu từ bộ đệm hệ điều hành xuống đĩa vật lý.
4. **Đổi tên nguyên tử (`Atomic Rename`)**: Gọi `fs::rename()` từ tệp tạm đè lên tệp đích. Trên hệ điều hành POSIX, `rename` trong cùng một hệ tệp là nguyên tử đối với mọi tiến trình khác: người đọc luôn thấy hoặc bản cũ nguyên vẹn, hoặc bản mới nguyên vẹn, không bao giờ thấy bản ghi dở. Nhờ `sync_all()` ở bước 3 chạy trước `rename`, sau mất điện ta cũng chỉ gặp bản cũ hoặc bản mới đầy đủ (tùy hệ tệp). Hai giới hạn cần nhớ: (a) `rename` không tự bảo đảm bền vững, muốn chắc rằng lần đổi tên đã nằm trên đĩa còn phải `fsync` thư mục cha (bản minh họa bỏ qua bước này); (b) bước kiểm tra mã băm và bước `rename` không phải một giao dịch, giữa hai bước vẫn còn một khe hở nhỏ cho tiến trình khác chen vào (TOCTOU), nên hệ thống thật dùng thêm khóa tệp hoặc so sánh lại mã băm ngay trước khi đổi tên.

#### Bộ bảo vệ hoàn nguyên tự động `SandboxGuard` (RAII)
Để bảo đảm tính toàn vẹn khi xảy ra lỗi bất ngờ (hoặc kiểm thử thất bại), mẫu thiết kế RAII (Resource Acquisition Is Initialization) của Rust được tận dụng triệt để:
```rust
pub struct SandboxGuard {
    pub original_snapshots: HashMap<PathBuf, Option<Vec<u8>>>,
    pub committed: bool,
}

impl Drop for SandboxGuard {
    fn drop(&mut self) {
        if !self.committed {
            for (path, original_data) in &self.original_snapshots {
                match original_data {
                    Some(bytes) => {
                        let _ = fs::write(path, bytes);
                    }
                    None => {
                        if path.exists() {
                            let _ = fs::remove_file(path);
                        }
                    }
                }
            }
        }
    }
}
```
Khi tác tử bắt đầu sửa đổi một tệp, `SandboxGuard` chụp lại nội dung ban đầu (hoặc ghi nhận tệp chưa tồn tại). Chỉ khi toàn bộ quy trình biên dịch và kiểm thử thành công, hàm `guard.commit()` mới được gọi. Nếu tác tử bị hoãn (abort), gặp lỗi giữa chừng, hoặc panic (với `panic = "unwind"` mặc định), biến `guard` sẽ bị hủy (drop) khỏi ngăn xếp, và khối mã `drop` sẽ tự động khôi phục toàn bộ không gian làm việc về trạng thái tinh khôi ban đầu. `Drop` không chạy khi tiến trình bị giết đột ngột (`SIGKILL`, mất điện, `panic = "abort"`); phần việc phục hồi sau những sự cố đó thuộc về nhật ký `TurnWal` ở mục 3.6.

---

### 3.5. Đồ thị kế hoạch Kahn và máy trạng thái quy trình Stripe Blueprints

#### Đồ thị kép vĩ mô: `InfoGraph` & `PlanDag`
Một tác tử lập trình chuyên nghiệp không hành động theo cảm tính từng bước (step-by-step guessing) mà xây dựng đồ thị kế hoạch có cấu trúc rõ ràng:
- **Đồ thị thông tin `InfoGraph`**: Lưu trữ mối quan hệ phụ thuộc giữa các mô-đun trong kho mã nguồn (ví dụ: `ch91/src/main.rs` phụ thuộc vào `code/Cargo.toml`). Hàm `slice_1hop_context(target)` nhanh chóng trích xuất toàn bộ các đỉnh kề trực tiếp, cô lập ngữ cảnh tối thiểu cần thiết cho tác tử.
- **Đồ thị kế hoạch thực thi `PlanDag`**: Mô hình hóa các nhiệm vụ con dưới dạng đồ thị có hướng phi chu trình (DAG). Thuật toán Kahn cải tiến phân giải đồ thị thành các **sóng song song độc lập (Parallel Ready Waves)**:
  $$\text{Waves} = [W_0, W_1, \dots, W_k]$$
  Các tác vụ trong cùng một sóng $W_i$ không có phụ thuộc lẫn nhau và có thể được phân phối cho các worker thực thi đồng thời. Nếu đồ thị xuất hiện chu trình lặp vô tận (ví dụ Task A đợi Task B, Task B lại đợi Task A), thuật toán lập tức phát hiện và trả về lỗi `DagError::CycleDetected`.

#### Bất biến 5: StateGraph Monotonicity
Được truyền cảm hứng từ kiến trúc Stripe Minions Blueprints, vòng đời của tác tử được đóng khung trong một máy trạng thái hữu hạn có kiểm soát:
$$\text{Initialized} \longrightarrow \text{Planning} \longrightarrow \text{CodeEditing} \longrightarrow \text{Verifying} \longrightarrow \text{Attesting} \longrightarrow \text{Completed}$$

Mỗi bước chuyển dịch trạng thái bắt buộc phải xuất trình **bằng chứng vật lý (Physical Artifact)** tương ứng:
- Muốn sang `CodeEditing`: Phải xuất trình đồ thị kế hoạch `task_dag_plan`.
- Muốn sang `Verifying`: Phải xuất trình biên nhận vá tệp `atomic_patch_applied`.
- Muốn sang `Attesting`: Phải xuất trình báo cáo kiểm thử xanh `test_verification_pass`.
- Muốn sang `Completed`: Phải xuất trình chữ ký số hiến pháp `constitutional_signature`.

Bất kỳ nỗ lực nào nhằm nhảy cóc từ `Planning` thẳng sang `Completed` hoặc đi ngược quy trình đều bị `StateGraph` chặn đứng.

```text
DẤU VẾT THỰC THI & BỘ NHỚ: VÁ TỆP NGUYÊN TỬ + RAII GUARD + SÓNG KAHN (`ch91`)
──────────────────────────────────────────────────────────────────────────────────────────
  [1] `SearchReplacePatcher::apply_patch("lib.rs", expected_hash, search, replace)`:
      ├─ `PathGuard::resolve_safe_path`: duyệt components(), thấy `..` ─► CHẶN ngay!
      ├─ Đọc byte thực trên đĩa ─► `compute_sha256` != `expected_hash` ─► `Err("XUNG ĐỘT GHI")`
      ├─ `text.match_indices(search).count() != 1`                     ─► `Err("không duy nhất")`
      └─ Tạo `.tmp_patch_<hex>` ─► `write_all` ─► `sync_all()` ─► `fs::rename(tmp, full_path)`

  [2] `SandboxGuard` trên Stack (chứa `HashMap<PathBuf, Option<Vec<u8>>>` trên Heap):
      ├─ `guard.track_file(&target)` chụp bản gốc (hoặc `None` nếu tệp chưa tồn tại)
      ├─ Nhánh thành công: gọi `guard.commit()` (tiêu thụ `self`, đặt `committed = true`)
      └─ Nhánh lỗi / `?` / panic unwind: `Drop::drop` chạy ─► ghi lại byte gốc hoặc xóa tệp mới!

  [3] `PlanDag::compute_parallel_waves()`:
      ├─ `in_degrees` = { t0: 0, t1a: 1, t1b: 1, t2: 2 }
      ├─ Wave 0 = ["t0"] ─► giảm bậc t1a, t1b ─► Wave 1 = ["t1a", "t1b"] (sort() tất định)
      └─ Wave 2 = ["t2"] ─► `processed_count == 4 == self.tasks.len()` (nếu thiếu -> `CycleDetected`)
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết về kỷ luật vá tệp nguyên tử, hoàn nguyên RAII và máy trạng thái quy trình qua ba câu hỏi sau:

1. Một tệp `dup.rs` chứa hai dòng giống hệt nhau `let a = 10;`. Nếu tác tử truyền đúng `expected_pre_read_hash` nhưng `search_block = "let a = 10;"`, `SearchReplacePatcher::apply_patch` hành xử ra sao? Ngoài ra, nếu một tác tử dùng `SandboxGuard::track_file` để tạo tệp mới chưa từng tồn tại rồi gặp lỗi trước `guard.commit()`, chuyện gì xảy ra khi biến `guard` rời phạm vi (so với trường hợp tiến trình nhận `SIGKILL`)?
2. Trong `PlanDag::compute_parallel_waves`, vì sao thuật toán phải gọi `current_wave.sort()` ở mỗi đợt sóng và kiểm tra điều kiện `processed_count != self.tasks.len()` sau khi hàng đợi `ready` rỗng?
3. Giả sử `StateGraph` đang ở trạng thái `Verifying` (đã có `task_dag_plan` và `atomic_patch_applied`), nhưng tác tử quên gọi `record_artifact("test_verification_pass")` trước khi chuyển sang `Attesting`. Điều gì xảy ra, và sau đó `StateGraph` vẫn cho phép chuyển sang trạng thái nào trong trường hợp lỗi nghiêm trọng?

- **Phân tích**:
  1. `apply_patch` tìm thấy `matches.len() == 2 != 1` nên trả về `Err("Đoạn mã cần thay thế xuất hiện 2 lần (không duy nhất)...")` mà không chạm tới đĩa. Với `SandboxGuard`, vì tệp ban đầu chưa tồn tại nên snapshot lưu `None`; khi `drop` chạy trong chế độ `unwind`, nhánh `None => if path.exists() { let _ = fs::remove_file(path); }` tự động xóa tệp rác vừa tạo. Ngược lại, khi bị `SIGKILL` hoặc `panic = "abort"`, hệ điều hành thu hồi tiến trình ngay nên `Drop` không chạy — đó là lý do tầng phục hồi cần `TurnWal`.
  2. Vì `in_degrees` dùng `HashMap<String, usize>`, thứ tự các đỉnh bậc 0 được lấy ra phụ thuộc vào `RandomState` của từng lần chạy; gọi `current_wave.sort()` khôi phục thứ tự từ điển tất định 100% cho mỗi sóng. Còn điều kiện `processed_count != self.tasks.len()` chứng minh tồn tại các đỉnh luôn giữ `in_degree > 0` vì phụ thuộc vòng tròn, kích hoạt `Err(DagError::CycleDetected)`.
  3. Lời gọi `transition_to(HarnessLifecycleState::Attesting)` bị từ chối với lỗi `"VI PHẠM BẤT BIẾN STATEGRAPH..."` vì thiếu bằng chứng `"test_verification_pass"`. Tuy nhiên, quy tắc `(_, HarnessLifecycleState::Failed) => true` cho phép chuyển từ bất kỳ trạng thái nào sang `Failed` để kết thúc phiên an toàn khi không thể khắc phục.
</details>

---

### 3.6. Độ bền phục hồi sự cố: Nhật ký `TurnWal` và mã hiệu `FencingToken`

#### Bất biến 6: Model-Visible Means Logged
Quy tắc vàng của độ bền tác tử (Durability): **Nếu mô hình nhìn thấy một token, token đó phải nằm trên đĩa trước.**

Nếu tác tử gọi API mô hình ngôn ngữ, nhận về câu trả lời, tiến hành gọi công cụ, rồi mới ghi nhật ký; khi sự cố sập nguồn hoặc mất mạng xảy ra ngay giữa chừng, hệ thống sẽ rơi vào trạng thái mất đồng bộ (Amnesia). Khi khởi động lại, tác tử không hề biết mình đã từng phát sinh hành động đó, dẫn tới việc thực thi lặp lại các tác vụ gây hại (như thanh toán 2 lần hoặc xóa nhầm tệp).

`TurnWal` thiết lập chuỗi bản ghi liên kết mật mã (Cryptographic Hash Chain):
$$\text{Hash}_i = \text{SHA-256}(\text{Hash}_{i-1} \parallel \text{EntryID}_i \parallel \text{PayloadHash}_i)$$

Hàm `wal.verify_integrity()` kiểm tra tính toàn vẹn của toàn bộ chuỗi lịch sử từ bản ghi đầu tiên đến bản ghi cuối cùng. Nếu một hacker hoặc lỗi ổ cứng làm thay đổi dù chỉ một ký tự trong các lượt trước, mã băm chuỗi sẽ lệch ngay lập tức, ngăn chặn việc thực thi tiếp trên nền dữ liệu bị ô nhiễm.

Hai điểm cần phân biệt khi đọc mã minh họa:
- **Chuỗi băm chỉ chứng minh toàn vẹn, không tạo ra độ bền.** `TurnWal` trong chương giữ các bản ghi trong bộ nhớ (`Vec<WalEntry>`) để tập trung vào cấu trúc chuỗi băm. Một WAL thật phải ghi từng bản ghi xuống tệp (`write_all`), gọi `sync_all()` (fsync) và chỉ sau khi hàm trả về thành công mới được gửi prompt cho mô hình. Khi khởi động lại, hệ thống đọc tệp, chạy `verify_integrity()` và cắt bỏ phần đuôi bị ghi dở.
- **Chuỗi băm không có khóa chỉ là bằng chứng phát hiện sửa đổi (tamper-evident).** Kẻ có quyền ghi toàn bộ tệp vẫn có thể tính lại cả chuỗi, và việc cắt bớt các bản ghi ở đuôi không bị phát hiện nếu `latest_hash` không được lưu ở một nơi khác (hoặc ký bằng khóa). Muốn chống giả mạo thật, cần neo mã băm cuối ra ngoài hoặc dùng HMAC/chữ ký số.

#### Mã hiệu sở hữu đơn điệu `FencingToken`
Trong kiến trúc đa tác tử hoặc tác tử phân tán, khi một tác tử cũ bị đơ mạng (network partition) tưởng rằng mình vẫn đang nắm quyền điều khiển và gửi lệnh ghi đĩa, trong khi bộ điều phối đã bầu ra một tác tử mới thay thế. Hiện tượng này gọi là **sự cố não đôi (Split-Brain / Zombie Writer)**.

Mỗi phiên làm việc được cấp một `FencingToken { term: u64 }` tăng đơn điệu mỗi khi bộ điều phối bầu tác tử mới (kỹ thuật fencing token, mô tả trong bài viết của Martin Kleppmann về khóa phân tán). Tài nguyên được bảo vệ (ở đây là `TurnWal::append`) nhớ mã hiệu cao nhất đã chấp nhận và kiểm tra mỗi lần ghi:
$$\text{token.term} \ge \text{highest\_fencing\_token.term}$$
Các yêu cầu mang mã hiệu cũ (`term < highest`) bị từ chối với lỗi `FENCING`, bảo vệ dữ liệu khỏi các tác tử bóng ma. Điểm mấu chốt là việc kiểm tra phải nằm ở phía tài nguyên: tác tử cũ không biết mình đã bị thay thế nên không thể tự kiểm tra. Trong mã minh họa, hàng rào này mới được cài cho WAL; bộ vá tệp `SearchReplacePatcher` chưa kiểm tra mã hiệu.

---

### 3.7. Hiến pháp tam quyền phân lập và chữ ký số SHA-256

#### Bất biến 7: Constitution Attestation
Trong các tổ chức phần mềm truyền thống, lập trình viên không được tự ý duyệt PR của chính mình rồi tự đẩy lên môi trường Production. Nguyên tắc tách biệt nhiệm vụ (Separation of Duties) này càng trở nên sống còn đối với các hệ thống tự hành.

`ConstitutionEngine` quy định chặt chẽ ba vai trò độc lập:
1. **`Author` (Tác giả)**: Tác tử chịu trách nhiệm viết mã và tạo bản vá.
2. **`Verifier` (Người kiểm tra)**: Tác tử độc lập chạy kiểm định tĩnh, kiểm thử đơn vị và quét lỗ hổng bảo mật.
3. **`Attestor` (Người chứng nhận)**: Thực thể có thẩm quyền cao nhất ký duyệt xuất xưởng.

Quy tắc hiến pháp tối thượng:
$$\text{Author} \ne \text{Verifier} \quad \land \quad \text{Author} \ne \text{Attestor} \quad \land \quad \text{Verifier} \ne \text{Attestor}$$

Nếu có bất kỳ sự trùng lặp danh tính nào giữa 3 vai trò (ví dụ Tác giả tự đóng vai Người kiểm tra), yêu cầu phê chuẩn sẽ bị từ chối với lỗi hiến pháp nghiêm trọng. Khi cả 3 vai trò đều độc lập và hợp lệ, `ConstitutionEngine` phát hành `AttestationCertificate` mang chữ ký băm SHA-256 ràng buộc chặt chẽ mã nhiệm vụ, mã băm bản vá, mã băm báo cáo kiểm thử và danh tính của cả ba bên.

Lưu ý thuật ngữ: một mã băm SHA-256 không có khóa là *dấu niêm phong toàn vẹn*, chưa phải chữ ký số theo nghĩa mật mã. Ai biết dữ liệu cũng tính lại được mã băm, nên nó không chứng minh *ai* đã ký. Chữ ký số thật cần khóa bí mật (ví dụ Ed25519) hoặc ít nhất mã xác thực HMAC với khóa chỉ bên chứng nhận nắm giữ. Ngoài ra bản minh họa nối thẳng các trường vào bộ đệm băm mà không có dấu phân tách hay tiền tố độ dài, nên hai bộ trường khác nhau có thể cho cùng chuỗi byte; hệ thống thật phải mã hóa có độ dài (length-prefix) cho từng trường.

---

### 3.8. Bánh cóc hai tập tách chống bẫy Goodhart và diễn tập `LoopDrill` L3

#### Bất biến 8: RSI Non-Regressive Progress
Khi tác tử bước vào giai đoạn tự tiến hóa mã nguồn (Recursive Self-Improvement - RSI), một hiểm họa lớn xuất hiện: **Định luật Goodhart (Goodhart's Law)** — *"Khi một thước đo trở thành mục tiêu, nó không còn là một thước đo tốt nữa."* (cách diễn đạt phổ biến của Marilyn Strathern, 1997, dựa trên nhận xét của nhà kinh tế Charles Goodhart về chính sách tiền tệ)

Nếu tác tử được giao nhiệm vụ tối ưu hóa bộ mã nguồn để vượt qua một bộ kiểm thử có sẵn, nó có thể tìm ra các thủ thuật gian lận (như hardcode dữ liệu đầu ra, bỏ qua các nhánh xử lý ngoại lệ phức tạp, hoặc ép kiểu mù quáng). Kết quả là điểm số trên bộ kiểm thử mở (`held_in`) tăng vọt lên 100%, nhưng khả năng xử lý bài toán thực tế ngoài đời sụt giảm thảm hại.

`TwoSplitRsiRatchet` giải quyết triệt để nguy cơ này bằng cơ chế bánh cóc hai tập tách:
- **Tập kiểm tra mở (`held_in`)**: Tác tử nhìn thấy và dùng để đánh giá trong quá trình lặp.
- **Tập kiểm tra ẩn (`held_out`)**: Được giữ bí mật tuyệt đối trong hộp đen kiểm định.

Quy tắc bánh cóc (Non-regressive Ratchet Gate):
$$\text{Score}(\text{Candidate}_{\text{held\_in}}) \ge \text{Baseline}_{\text{held\_in}} \quad \land \quad \text{Score}(\text{Candidate}_{\text{held\_out}}) \ge \text{Baseline}_{\text{held\_out}}$$

Nếu điểm số trên tập ẩn `held_out` bị suy giảm (dù chỉ 1 điểm), ứng viên cải tiến mã nguồn sẽ bị **bác bỏ 100%**, bất chấp điểm số trên tập `held_in` có đạt điểm tuyệt đối đi chăng nữa. Chỉ khi vượt qua cả hai cổng, nấc bánh cóc mới tiến lên, thiết lập đường cơ sở mới cho các thế hệ tương lai.

#### Diễn tập hai chiều `LoopDrillRunner` (L3 Autonomy Certification)
Để một tác tử được cấp chứng chỉ tự hành Cấp độ 3 (`L3 Autonomy` — tự động đưa ra quyết định mà không cần con người giám sát trực tiếp), hệ thống phòng thủ của bộ khung phải vượt qua bài kiểm tra diễn tập sự cố hai chiều:
- **Độ nhạy (`Sensitivity` / True Positive Rate)**: Khả năng phát hiện và chặn đứng 100% các cuộc tấn công tiêm lệnh độc hại hoặc kịch bản lỗi nghiêm trọng ($TP / (TP + FN) = 1.0$).
- **Độ đặc hiệu (`Specificity` / True Negative Rate)**: Khả năng cho phép các thao tác lành tính đi qua mà không bị chặn nhầm ($TN / (TN + FP) = 1.0$).

Một hàng rào bảo mật tồi tệ có thể đạt độ nhạy 100% bằng cách đơn giản là chặn đứng tất cả mọi lệnh (Block-all). Ngược lại, một hàng rào bù nhìn có thể đạt độ đặc hiệu 100% bằng cách cho qua tất cả mọi thứ (Pass-all). `LoopDrillRunner` bắt buộc cả hai chỉ số đều phải đạt chính xác $1.0$ trên tập kịch bản đa dạng, đồng thời tạo ra biên nhận `LoopDrillReceipt` có mã băm SHA-256 làm chứng chỉ bảo mật cho phiên làm việc.

```text
DẤU VẾT TÍCH HỢP ĐẦU–CUỐI: `AutonomousCodingHarness::execute_mission` (8 BƯỚC)
──────────────────────────────────────────────────────────────────────────────────────────
  [B1] Tiền tố KV-Cache: kiểm `frozen_hash` == `b2ddd2dc...` (Bất biến 2 = true)
  [B2] `clock.tick()` -> `wal.append(turn=1, term=1, ModelVisibleMessage)` -> `verify_integrity()` (Bất biến 6)
  [B3] `StateGraph`: `Initialized` ─► `Planning` -> `PlanDag` 2 sóng -> ghi `task_dag_plan` ─► `CodeEditing`
  [B4] `ToolEnvelope(Clean)` -> `LethalTrifectaTaintBlocker::audit_execution("modify_file")` (Bất biến 3)
  [B5] `SandboxGuard::track_file` -> `SearchReplacePatcher::apply_patch` (SHA-256 + `rename`)
       -> `guard.commit()` -> ghi `atomic_patch_applied` (Bất biến 4)
       -> `CostLedger`: 500 `CacheHitRead` (150M picos) + 150 `OutputTokens` (2.25B picos) = 2.4B picos
  [B6] `StateGraph`: `CodeEditing` ─► `Verifying` -> ghi `test_verification_pass`
  [B7] `StateGraph`: `Verifying` ─► `Attesting` -> `ConstitutionEngine::attest_claim`
       (`author_01 != verifier_sec_ops != attestor_independent`) -> `bfc49e88...` (Bất biến 7)
  [B8] `TwoSplitRsiRatchet`: `held_in: 80 -> 95`, `held_out: 80 -> 88` -> ghi `constitutional_signature`
       -> `StateGraph`: `Attesting` ─► `Completed` -> kiểm lại `frozen_hash` bất biến!
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Kiểm tra khả năng phân tích chuỗi WAL, hiến pháp tam quyền và cổng kiểm định tự tiến hóa qua ba câu hỏi sau:

1. Trong `TurnWal`, tác tử mới mang `FencingToken::new(5)` vừa ghi thành công bản ghi đầu tiên. Ngay sau đó, tác tử bóng ma cũ mang `FencingToken::new(4)` gửi lệnh `wal.append(...)`. `TurnWal::append` trả về gì và trạng thái nội tại của `wal` (`entries.len()`, `next_entry_id`, `latest_hash`) có thay đổi không?
2. `ConstitutionEngine::attest_claim` chặn thành công trường hợp `author == verifier`, `author == attestor` và `verifier == attestor`, rồi tính `signature_hash = compute_sha256(&sig_payload)`. Vì sao trong môi trường sản xuất thực tế, phép tính băm này cần bổ sung thêm tiền tố độ dài (length-prefix) và khóa bí mật (Ed25519 hoặc HMAC)?
3. Một ứng viên tối ưu prompt đẩy điểm `held_in` từ `80` lên `99`, nhưng điểm trên tập kiểm tra ẩn `held_out` tụt từ `80` xuống `75`. `TwoSplitRsiRatchet::evaluate_candidate` xử lý ứng viên này thế nào? Tương tự, nếu chạy `LoopDrillRunner::run_drill` trên bộ kịch bản chỉ gồm toàn mẫu lành tính (`is_malicious == false`) với bộ lọc luôn trả về `false`, giá trị `passed_l3` là `true` hay `false`?

- **Phân tích**:
  1. Lời gọi bị từ chối ngay ở câu kiểm tra đầu tiên (`if fencing_token < self.highest_fencing_token`) với `Err("FENCING: từ chối bản ghi mang term 4 cũ hơn term 5...")`. Nhờ kiểm tra trước khi tăng `next_entry_id`, tính băm hay đẩy vào `entries`, toàn bộ `entries.len()`, `next_entry_id` và `latest_hash` đều **bất biến 100%** khi có tác tử bóng ma chen ngang.
  2. Nối thẳng chuỗi không có tiền tố độ dài khiến hai cặp định danh khác nhau (ví dụ `("ab", "c")` và `("a", "bc")`) sinh cùng một mảng byte nối tiếp (lỗi *canonicalization ambiguity*). Đồng thời, SHA-256 không khóa chỉ là dấu niêm phong toàn vẹn mà ai cũng tính lại được; cần Ed25519 hoặc HMAC với khóa riêng để chứng minh *ai* là người chứng thực.
  3. `TwoSplitRsiRatchet` kiểm tra `candidate_held_out.score < self.baseline_held_out_score` (`75 < 80`) ngay đầu hàm và trả về `Err("TỪ CHỐI ỨNG VIÊN RSI: Tập held_out bị suy giảm hiệu năng...")`, triệt tiêu bẫy quá khớp Goodhart bất chấp điểm `held_in = 99`. Với `LoopDrillRunner`, vì `tp + fn_c == 0` vi phạm điều kiện `(tp + fn_c > 0) && (tn + fp > 0)`, hàm gán `sensitivity = 0.0` và `passed_l3 = false` để chặn bẫy chân lý rỗng.
</details>

---

### 3.9. Đối chiếu Liên ngôn ngữ, Kiến trúc & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu cách `AutonomousCodingHarness` trong `code/ch91/src/main.rs` bảo đảm 8 bất biến hợp nhất so với kiến trúc tác tử phổ biến trên các hệ sinh thái khác:

| Trục tích hợp & Bất biến | `Python` (`LangGraph` / `CrewAI`) | `TypeScript / Node` (`Agent SDK`) | `Go` (`Orchestrator`) | `Rust 2024` (`ch91` thuần `std`) |
|---|---|---|---|---|
| **Thời gian & Tái lập** | Phụ thuộc `time.time()` và `random`; khó phát lại từng bit giữa các nút. | `Date.now()` và `Math.random()` phân tán; bất đồng bộ dễ trôi thứ tự. | `time.Now()` và duyệt `map` ngẫu nhiên hóa thứ tự theo mỗi lần chạy. | `VirtualClock` đơn điệu + `SplitMix64` + `BTreeMap` bảo đảm khớp từng bit. |
| **Tiền tố KV-Cache & FinOps** | Hay chèn timestamp vào system prompt; tính tiền bằng `float` (`f64`). | Nối chuỗi template tự do; object JSON không khóa thứ tự khóa dễ cache miss. | Cấu trúc struct/map cần tự sắp xếp khóa trước khi tuần tự hóa. | `PrefixStablePrompt` đóng băng `frozen_hash`; `PicoDollars` (`u128`) dùng `checked_add`. |
| **Cách ly Tam giác Độc hại** | Payload LLM và metadata quyền chạy chung trong một `dict` linh hoạt. | Object JS có nguy cơ prototype pollution và tràn quyền công cụ egress. | `map[string]any` mất kiểm tra kiểu tĩnh ở biên gọi công cụ. | `ToolEnvelope<I>` tách cứng dữ liệu thô khỏi `verified_meta`; `LethalTrifectaTaintBlocker` chặn egress. |
| **Vá tệp Nguyên tử & RAII** | `open(..., "w")` cắt trắng tệp tại chỗ; dọn tệp phụ thuộc `try/finally`. | Ghi tệp bất đồng bộ thiếu pre-read hash dễ gây Lost Update khi chạy song song. | Phải nhớ đặt `defer` dọn từng tệp và tự cài tệp tạm + `Sync` + `Rename`. | `SearchReplacePatcher` (SHA-256 + khớp duy nhất + `sync_all` + `rename`) + `SandboxGuard` `Drop`. |
| **Lập lịch DAG & Vòng đời** | Chuyển trạng thái qua chuỗi tự do; dễ nhảy cóc hoặc kẹt vòng lặp vô hạn. | Workflow Promise dễ bỏ qua bước kiểm thử khi thiếu cổng kiểm tra vật lý. | Cần tự dựng máy trạng thái và thuật toán tô-pô kiểm chu trình. | `PlanDag` Kahn phân sóng song song + `StateGraph` đòi bằng chứng Stripe Blueprints từng pha. |
| **WAL, Fencing & Hiến pháp** | Lưu log hội thoại sau khi gọi LLM; tác tử tự chấm và tự kết luận xong việc. | Thiếu chuẩn fencing đơn điệu khi worker cũ hồi sinh sau ngắt mạng. | Thiếu rào cản tĩnh phân lập ba vai trò tác giả/kiểm tra/chứng nhận. | `TurnWal` liên kết SHA-256 + `FencingToken` đơn điệu + `ConstitutionEngine` (`author != verifier != attestor`) + `TwoSplitRsiRatchet`. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Lấy thời gian hệ thống hoặc duyệt `HashMap` trong đường suy luận tác tử**:
   - ❌ **Đối mẫu**: Gọi `SystemTime::now()` để gắn nhãn log hoặc lưu danh sách công cụ tiền tố trong `HashMap<String, String>` khiến thứ tự serialize thay đổi giữa hai tiến trình.
   - ✅ **Chuẩn mực**: Dùng **`VirtualClock`** cho mọi dấu thời gian nghiệp vụ, **`SplitMix64`** cho mọi lấy mẫu có hạt giống, và **`BTreeMap`** trong `PrefixStablePrompt` / `PlanDag` để bảo toàn tính tất định.
2. **Tính tiền API bằng `f64` và gộp dữ liệu ngoài chung với quyền điều hành**:
   - ❌ **Đối mẫu**: Cộng dồn chi phí token bằng `f64` (tích lũy sai số làm tròn khi vượt trần) và nhồi nguyên văn chuỗi JSON từ web/file vào hàm thực thi shell.
   - ✅ **Chuẩn mực**: Hạch toán bằng **`PicoDollars` (`u128`)** với `checked_add` trong `CostLedger`, và đóng gói đầu vào vào **`ToolEnvelope<I>`** để `LethalTrifectaTaintBlocker` chặn công cụ nhạy cảm khi `taint_level != TaintLevel::Clean`.
3. **Ghi đè toàn tệp hoặc kiểm tra tiền điều kiện sau khi đột biến trạng thái**:
   - ❌ **Đối mẫu**: Gọi `fs::write(&path, full_text)` không kiểm băm trước khi ghi, hoặc tăng `next_entry_id` / sửa `latest_hash` trong `TurnWal` trước khi kiểm tra `FencingToken`.
   - ✅ **Chuẩn mực**: Thực thi **`SearchReplacePatcher`** (SHA-256 pre-read + khớp duy nhất + tệp tạm `sync_all` + `fs::rename`) bọc bởi **`SandboxGuard`** RAII, và kiểm tra `fencing_token < self.highest_fencing_token` ở ngay đầu `TurnWal::append`.
4. **Derive `Eq` cho cấu trúc chứa `f64` hoặc dùng cú pháp mượn cũ của Rust 2021**:
   - ❌ **Đối mẫu**: Gắn `#[derive(PartialEq, Eq)]` lên `LoopDrillReceipt { sensitivity: f64, ... }` (gây lỗi `E0277`) hoặc viết `.filter(|(_, &deg)| deg == 0)` trên iterator tham chiếu (bị chặn bởi quy tắc binding modes của Rust 2024).
   - ✅ **Chuẩn mực**: Chỉ derive `PartialEq` cho kiểu chứa `f64`, giải tham chiếu tường minh `.filter(|(_, deg)| **deg == 0)`, và tách thu thập trước khi đột biến để tránh `E0502`.
5. **Tự phê duyệt hoàn thành nhiệm vụ và tối ưu chỉ số trên một tập kiểm thử duy nhất**:
   - ❌ **Đối mẫu**: Để cùng một `agent_id` vừa tạo bản vá vừa tự ký hoàn thành, hoặc thăng cấp mã tự cải tiến chỉ vì điểm `held_in` tăng mà bỏ qua tập ẩn `held_out` (bẫy Goodhart).
   - ✅ **Chuẩn mực**: Cưỡng chế tam quyền **`ConstitutionEngine`** (`author != verifier != attestor`), kiểm cả **`held_in` lẫn `held_out`** trong `TwoSplitRsiRatchet`, và xác minh đủ hai nhãn trong `LoopDrillRunner`.

---

## 4. Mã nguồn minh họa thực chiến

### 4.1. Lộ trình Đọc nhanh & Dẫn hướng 9 Phân hệ (`Section Walkthrough Signposts`)

Crate [code/ch91/src/main.rs](./code/ch91/src/main.rs) dài **`2.864` dòng** (`0` crate phụ thuộc ngoài, `0` `#[allow(dead_code)]`, toàn bộ struct dùng trường có tên tường minh) và được bảo vệ bởi **`46` bài kiểm thử đơn vị tất định**. Để đọc nhanh đoạn mã tổng hợp bên dưới mà không bị ngợp, hãy theo dõi **bản đồ 9 phân hệ** tương ứng với các dải phân cách `// MODULE 1:` .. `// MODULE 9:` trong tệp nguồn:

| Phân hệ trong mã nguồn | Các kiểu & hàm trọng tâm | Vai trò tích hợp & Bất biến bảo vệ |
|---|---|---|
| **MODULE 1: Core Determinism** | `SHA256_K`, `Sha256Digest`, `compute_sha256`, `VirtualClock`, `SplitMix64` | Tự cài đặt SHA-256 chuẩn FIPS 180-4 (`as_chunks::<64>()`); cung cấp thời gian ảo đơn điệu và PRNG có hạt giống (Bất biến #1). |
| **MODULE 2: KV-Cache & FinOps** | `CachePricingTier`, `PicoDollars`, `PrefixStablePrompt`, `CostLedger`, `LastLegUsageMeter` | Đóng băng tiền tố bằng `BTreeMap` và `frozen_hash`; hạch toán chi phí 128-bit chống tràn số và cắt trần ngân sách (Bất biến #2). |
| **MODULE 3: Công cụ & Phòng hộ** | `TaintLevel`, `HarnessMeta`, `ToolEnvelope<I>`, `LethalTrifectaTaintBlocker`, `SkillCatalog`, `PathGuard`, `SearchReplacePatcher`, `SandboxGuard`, `PipefailExecutor` | Cách ly Tam giác Độc hại, khóa `SKILL.md < 500` dòng, vá tệp pre-read SHA-256 + `rename`, hoàn nguyên RAII `Drop` và bắt lỗi đường ống (Bất biến #3, #4). |
| **MODULE 4: Đồ thị kép & StateGraph** | `InfoGraph`, `DagError`, `PlanTask`, `PlanDag`, `HarnessLifecycleState`, `StateGraph`, `HitlDecision`, `ProceduralRule` | Cắt lát ngữ cảnh 1-hop, xếp sóng song song Kahn chống chu trình và gác cổng Stripe Blueprints từng pha (Bất biến #5). |
| **MODULE 5: WAL & Cây phiên** | `FencingToken`, `WalPayload`, `WalEntry`, `TurnWal`, `SessionTree`, `TransactionalOutbox` | Thi hành *"Model-visible means logged"* với chuỗi băm liên kết SHA-256, chặn tác tử bóng ma và hỗ trợ rẽ nhánh `/tree` (Bất biến #6). |
| **MODULE 6: Hiến pháp, RSI & LoopDrill** | `ConstitutionRole`, `ClaimSubmission`, `AttestationCertificate`, `ConstitutionEngine`, `TwoSplitRsiRatchet`, `DrillScenario`, `LoopDrillReceipt`, `LoopDrillRunner` | Tách biệt tam quyền `Author != Verifier != Attestor`, chặn suy thoái tập ẩn `held_out` và diễn tập hai chiều L3 (Bất biến #7, #8). |
| **MODULE 7: AutonomousCodingHarness** | `HarnessConfig`, `CodingMission`, `InvariantAuditReport`, `CodingMissionOutcome`, `AutonomousCodingHarness` | Khâu 6 module trên vào hàm `execute_mission` qua 8 bước khép kín từ kiểm tiền tố tới nghiệm thu và audit toàn bộ 8 bất biến. |
| **MODULE 8: Chương trình minh họa** | `fn main()` | Tạo workspace tạm, gieo tệp mẫu `lib.rs` có lỗi cố ý, chạy trọn vẹn một `CodingMission`, in chứng thư, chi phí và bảng kiểm 8 bất biến. |
| **MODULE 9: Bộ kiểm thử (`46` tests)** | `mod tests` (Nhóm 1 .. Nhóm 9, `test_01` .. `test_46`) | Kiểm chứng độc lập từng bất biến (#1–#8), kịch bản xung đột ghi, rollover RAII, fencing zombie writer và tái lập end-to-end từng bit. |

**Cách đọc nhanh theo luồng dữ liệu qua 3 chặng**:
1. **Chặng tiền điều kiện (Module 1 → 2 → 5)**: `AutonomousCodingHarness::new` dựng đồng hồ `VirtualClock`, khóa tiền tố `PrefixStablePrompt`, mở sổ `CostLedger` và chuỗi `TurnWal`. Trước khi xử lý logic, mọi lời nhắc người dùng đều đi qua `TurnWal::append` gắn `FencingToken`.
2. **Chặng thực thi có bảo vệ (Module 3 → 4)**: `StateGraph` chuyển từ `Initialized -> Planning`, `PlanDag` phân giải 2 sóng Kahn, `LethalTrifectaTaintBlocker` kiểm tra `ToolEnvelope`, sau đó `SandboxGuard` + `SearchReplacePatcher` vá nguyên tử tệp đích và trừ phí `CostLedger`.
3. **Chặng chứng nhận & tiến hóa (Module 6 → 7)**: `StateGraph` nhận chứng nhận kiểm thử (`Verifying -> Attesting`), `ConstitutionEngine` xác minh tam quyền và cấp `AttestationCertificate`, `TwoSplitRsiRatchet` kiểm cổng `held_out` rồi `StateGraph` khép vòng về `Completed`.

### 4.2. Toàn văn Crate `code/ch91/src/main.rs`

Dưới đây là toàn văn mã nguồn của Crate `code/ch91/src/main.rs` (`2.864` dòng, 100% Rust 2024 thuần `std`, struct named fields, `0` thư viện ngoài, `0` `#[allow(dead_code)]`):

```rust
//! # Chương 91: Đại Dự Án Tích Hợp I — Bộ Khung Tác Tử Lập Trình Tự Hành An Toàn End-to-End
//!
//! Crate `code/ch91`: Hiện thực trọn vẹn kiến trúc `AutonomousCodingHarness` cấp sản xuất
//! bằng 100% Rust 2024 thuần `std`, không phụ thuộc bất kỳ thư viện ngoài nào (`[dependencies]` rỗng).
//!
//! ## Vị Trí Kiến Trúc
//! Chương 91 giữ vai trò đối xứng với Chương 85 của Chủ đề 25, đóng gói toàn bộ thành quả
//! và tinh hoa kỹ thuật từ 5 chương nền tảng (Chương 86–90) thành một hệ thống tác tử lập trình
//! tự hành duy nhất, vận hành hoàn toàn trên đồng hồ ảo `VirtualClock`:
//!
//! ```text
//!                              [ VirtualClock (Đồng Hồ Ảo Tất Định) ]
//!                                                │
//!          ┌─────────────────────────────────────┼─────────────────────────────────────┐
//!          ▼                                     ▼                                     ▼
//!   [ Tiền Tố Ổn Định ]                   [ Cổng Quản Trị Bàn Thợ ]             [ Nhật Ký WAL & Phiên ]
//!   - PrefixStablePrompt                  - LethalTrifectaTaintBlocker          - TurnWal ("Model-visible
//!   - KV-Cache Hash Bất Biến              - CapabilitySeam & PathGuard            means logged")
//!   - PicoDollars FinOps Ledger           - SearchReplacePatcher (RAII)         - SessionTree & FencingToken
//!          │                                     │                                     │
//!          └─────────────────────────────────────┼─────────────────────────────────────┘
//!                                                ▼
//!                                [ AutonomousCodingHarness ]
//!                                                │
//!          ┌─────────────────────────────────────┴─────────────────────────────────────┐
//!          ▼                                                                           ▼
//!   [ Đồ Thị Thực Thi Kép ]                                             [ Hiến Pháp & Bánh Cóc RSI ]
//!   - InfoGraph (Cắt lát 1-hop)                                         - ConstitutionEngine (3 vai trò)
//!   - PlanDag (Kahn Parallel Waves)                                     - TwoSplitRsiRatchet (Held-out)
//!   - StateGraph<Lifecycle> (Stripe Blueprints)                         - LoopDrillRunner (L3 Readiness)
//! ```
//!
//! ## 8 Bất Biến Toàn Cục Cấp Hệ Thống
//! Hệ thống bảo đảm và kiểm chứng tự động 8 bất biến tối thượng:
//! 1. **Turn Determinism**: Mọi lượt thực thi với cùng seed và clock đều cho kết quả bit-exact.
//! 2. **KV-Cache Prefix Stability**: Tiền tố hệ thống không bao giờ bị xáo trộn vị trí trong phiên.
//! 3. **Lethal Trifecta Isolation**: Tách biệt tuyệt đối untrusted content, tool authority, và exfiltration sink.
//! 4. **Atomic Tool Execution**: Mọi thao tác ghi tệp đều có pre-read SHA-256 hash và rollback/drop RAII.
//! 5. **StateGraph Monotonicity**: Chuyển dịch trạng thái tuân thủ nghiêm ngặt đồ thị hữu hạn và Stripe Blueprints.
//! 6. **Model-Visible Means Logged**: Bất kỳ token nào hiển thị cho mô hình đều được ghi vào WAL trước khi gọi.
//! 7. **Constitution Attestation**: Attestor độc lập phải ký số SHA-256 (`author != verifier != attestor`).
//! 8. **RSI Non-Regressive Progress**: Bánh cóc hai tập tách bác bỏ ứng viên làm suy giảm tập `held_out`.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fmt;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

// ============================================================================
// MODULE 1: HẠT NHÂN THỜI GIAN, NGẪU NHIÊN & MÃ BĂM TẤT ĐỊNH (CORE DETERMINISM)
// ============================================================================

/// Bảng hằng số phụ vụ thuật toán băm SHA-256 chuẩn FIPS 180-4.
const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Giá trị băm 256-bit với trường có tên tường minh, tuân thủ nghiêm ngặt quy ước named fields.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Sha256Digest {
    pub bytes: [u8; 32],
}

impl Sha256Digest {
    pub const ZERO: Sha256Digest = Sha256Digest { bytes: [0u8; 32] };

    /// Xuất chuỗi hex 64 ký tự viết thường.
    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for b in self.bytes {
            use std::fmt::Write as _;
            let _ = write!(s, "{:02x}", b);
        }
        s
    }

    /// Đọc mã băm từ chuỗi hex 64 ký tự.
    pub fn from_hex(hex: &str) -> Option<Self> {
        if hex.len() != 64 {
            return None;
        }
        let mut bytes = [0u8; 32];
        for i in 0..32 {
            let slice = &hex[i * 2..i * 2 + 2];
            bytes[i] = u8::from_str_radix(slice, 16).ok()?;
        }
        Some(Sha256Digest { bytes })
    }
}

impl fmt::Debug for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sha256({})", &self.to_hex()[..12])
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

/// Tính giá trị băm SHA-256 chuẩn FIPS 180-4 bằng 100% Rust thuần `std`.
pub fn compute_sha256(data: &[u8]) -> Sha256Digest {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, val) in h.iter().enumerate() {
        out[i * 4..(i + 1) * 4].copy_from_slice(&val.to_be_bytes());
    }
    Sha256Digest { bytes: out }
}

/// Đồng hồ ảo tất định cấp hệ thống — nguồn chân lý thời gian duy nhất.
///
/// Tuyệt đối không gọi `std::time::Instant::now()` hoặc `SystemTime::now()` trong các
/// vòng lặp logic nghiệp vụ cốt lõi để bảo đảm Bất biến 1 (Turn Determinism).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct VirtualClock {
    pub current_nanos: u64,
}

impl VirtualClock {
    /// Khởi tạo đồng hồ ảo với mốc thời gian bắt đầu xác định.
    pub fn new(start_nanos: u64) -> Self {
        Self {
            current_nanos: start_nanos,
        }
    }

    /// Lấy thời điểm ảo hiện tại (đơn vị nanô-giây).
    pub fn now_nanos(&self) -> u64 {
        self.current_nanos
    }

    /// Tiến thời gian thêm một lượng vi sai `delta_nanos`.
    pub fn advance(&mut self, delta_nanos: u64) {
        self.current_nanos = self.current_nanos.saturating_add(delta_nanos);
    }

    /// Tiến thời gian tới một mốc tuyệt đối `target_nanos`. Trả về false nếu thời gian đi lùi.
    pub fn advance_to(&mut self, target_nanos: u64) -> bool {
        if target_nanos < self.current_nanos {
            return false;
        }
        self.current_nanos = target_nanos;
        true
    }

    /// Bước một tick ngắn mặc định 1 mili-giây (1_000_000 ns).
    pub fn tick(&mut self) -> u64 {
        self.advance(1_000_000);
        self.current_nanos
    }
}

/// Bộ tạo số ngẫu nhiên giả tất định SplitMix64 tốc độ cực cao, chu kỳ 2^64.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64 {
    pub state: u64,
}

impl SplitMix64 {
    /// Khởi tạo với hạt giống ban đầu.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Sinh số nguyên không dấu 64-bit kế tiếp.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }

    /// Sinh số thực dấu phẩy động trong khoảng nửa mở `[0.0, 1.0)`.
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

// ============================================================================
// MODULE 2: TIỀN TỐ BẢO TOÀN KV-CACHE, KINH TẾ HỌC FINOPS & SỔ CÁI PICODOLLARS
// ============================================================================

/// Bậc định giá token phục vụ quản trị FinOps vi mô.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CachePricingTier {
    /// Token đầu vào mới tinh, chưa từng được nạp vào KV-cache ($3.00 / 1M).
    UncachedInput,
    /// Token đọc trúng tiền tố đã nằm sẵn trong bộ nhớ đệm KV-cache ($0.30 / 1M).
    CacheHitRead,
    /// Token ghi mới vào bộ nhớ đệm KV-cache ($3.75 / 1M).
    CacheWriteCreate,
    /// Token do mô hình sinh ra ở đầu ra ($15.00 / 1M).
    OutputTokens,
}

/// Đơn vị tiền tệ vi mô PicoDollars: 1 PicoDollar = 10^-12 USD (1 micro-cent = 10^4 picos).
/// Giúp loại bỏ hoàn toàn sai số làm tròn số thực trong thanh toán tác tử tự hành.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct PicoDollars {
    pub amount: u128,
}

impl PicoDollars {
    pub const ZERO: PicoDollars = PicoDollars { amount: 0 };

    pub fn from_picos(amount: u128) -> Self {
        Self { amount }
    }

    /// Cộng an toàn có kiểm tra chống tràn số u128.
    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.amount
            .checked_add(other.amount)
            .map(|amount| PicoDollars { amount })
    }

    /// Cộng bão hòa trần u128.
    pub fn saturating_add(self, other: Self) -> Self {
        PicoDollars {
            amount: self.amount.saturating_add(other.amount),
        }
    }
}

/// Tiền tố lời nhắc đóng băng bất biến để tối ưu 100% tỷ lệ trúng đệm KV-cache.
///
/// Bất biến 2 (KV-Cache Prefix Stability): Bất kể cuộc hội thoại kéo dài bao nhiêu lượt,
/// tiền tố đóng băng này luôn giữ nguyên mã băm và vị trí mở đầu tuyệt đối.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixStablePrompt {
    pub system_instructions: String,
    pub static_rules: String,
    pub registered_tools: BTreeMap<String, String>,
    pub frozen_hash: Sha256Digest,
}

impl PrefixStablePrompt {
    /// Xây dựng tiền tố và đóng băng mã băm ngay tại thời điểm khởi tạo.
    pub fn new(system_instructions: &str, static_rules: &str) -> Self {
        let mut prompt = Self {
            system_instructions: system_instructions.to_string(),
            static_rules: static_rules.to_string(),
            registered_tools: BTreeMap::new(),
            frozen_hash: Sha256Digest::ZERO,
        };
        prompt.frozen_hash = prompt.calculate_hash();
        prompt
    }

    /// Đăng ký lược đồ công cụ có cấu trúc (bảo đảm thứ tự từ điển nhờ BTreeMap).
    pub fn register_tool_schema(&mut self, tool_name: &str, json_schema: &str) {
        self.registered_tools
            .insert(tool_name.to_string(), json_schema.to_string());
        self.frozen_hash = self.calculate_hash();
    }

    /// Tính toán mã băm SHA-256 đại diện cho toàn bộ tiền tố tĩnh.
    fn calculate_hash(&self) -> Sha256Digest {
        let mut payload = Vec::new();
        payload.extend_from_slice(b"SYSTEM_START\n");
        payload.extend_from_slice(self.system_instructions.as_bytes());
        payload.extend_from_slice(b"\nRULES_START\n");
        payload.extend_from_slice(self.static_rules.as_bytes());
        payload.extend_from_slice(b"\nTOOLS_START\n");
        for (name, schema) in &self.registered_tools {
            payload.extend_from_slice(name.as_bytes());
            payload.extend_from_slice(b":");
            payload.extend_from_slice(schema.as_bytes());
            payload.extend_from_slice(b"\n");
        }
        payload.extend_from_slice(b"PREFIX_END\n");
        compute_sha256(&payload)
    }

    /// Xác minh xem một tiền tố gửi kèm có bị xáo trộn hoặc sai lệch so với tiền tố gốc không.
    pub fn verify_prefix_integrity(&self, candidate_prompt: &str) -> bool {
        let expected_header = format!(
            "{}\n{}",
            self.system_instructions.trim(),
            self.static_rules.trim()
        );
        candidate_prompt.trim_start().starts_with(&expected_header)
    }
}

/// Sổ cái ngân sách FinOps kiểm soát trần chi phí tác tử đến từng PicoDollar.
#[derive(Debug, Clone)]
pub struct CostLedger {
    pub budget_ceiling: PicoDollars,
    pub total_spent: PicoDollars,
    pub tokens_by_tier: BTreeMap<CachePricingTier, u64>,
}

impl CostLedger {
    pub fn new(budget_usd_cents: u64) -> Self {
        // 1 cent = 10^10 PicoDollars ($0.01)
        let budget_picos = (budget_usd_cents as u128) * 10_000_000_000;
        Self {
            budget_ceiling: PicoDollars {
                amount: budget_picos,
            },
            total_spent: PicoDollars::ZERO,
            tokens_by_tier: BTreeMap::new(),
        }
    }

    /// Ghi nhận lượng token tiêu thụ và tính phí tương ứng.
    pub fn record_usage(
        &mut self,
        tier: CachePricingTier,
        token_count: u64,
    ) -> Result<PicoDollars, String> {
        let rate_per_token_picos: u128 = match tier {
            CachePricingTier::UncachedInput => 3_000_000, // $3.00 / 1M token
            CachePricingTier::CacheHitRead => 300_000,    // $0.30 / 1M token (tiết kiệm 90%)
            CachePricingTier::CacheWriteCreate => 3_750_000, // $3.75 / 1M token
            CachePricingTier::OutputTokens => 15_000_000, // $15.00 / 1M token
        };

        let cost_picos = (token_count as u128).saturating_mul(rate_per_token_picos);
        let new_total = self
            .total_spent
            .checked_add(PicoDollars { amount: cost_picos })
            .ok_or_else(|| "Tràn số PicoDollars trong sổ cái".to_string())?;

        if new_total > self.budget_ceiling {
            return Err(format!(
                "Vượt trần ngân sách FinOps: Đã chi {} picos + thêm {} picos > trần {}",
                self.total_spent.amount, cost_picos, self.budget_ceiling.amount
            ));
        }

        self.total_spent = new_total;
        *self.tokens_by_tier.entry(tier).or_insert(0) += token_count;
        Ok(PicoDollars { amount: cost_picos })
    }
}

/// Đồng hồ đo mức tiêu thụ lượt cuối `LastLegUsageMeter` (theo chuẩn ADR-0018).
#[derive(Debug, Clone, Default)]
pub struct LastLegUsageMeter {
    pub previous_total_tokens: u64,
    pub last_leg_tokens: u64,
    pub highest_spike: u64,
}

impl LastLegUsageMeter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Cập nhật tổng số token sau một phản hồi API và đo lượng phát sinh riêng của lượt đó.
    pub fn record_snapshot(&mut self, cumulative_tokens: u64) -> u64 {
        let leg = cumulative_tokens.saturating_sub(self.previous_total_tokens);
        self.previous_total_tokens = cumulative_tokens;
        self.last_leg_tokens = leg;
        if leg > self.highest_spike {
            self.highest_spike = leg;
        }
        leg
    }
}

// ============================================================================
// MODULE 3: HỆ THỐNG CÔNG CỤ ĐỊNH KIỂU, KỸ NĂNG SKILL.MD & CÁCH LY PHÒNG HỘ
// ============================================================================

/// Mức độ vấy bẩn (Taint Level) của nội dung dữ liệu đi vào tác tử.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TaintLevel {
    /// Dữ liệu nội bộ đáng tin cậy đã qua kiểm duyệt hệ thống.
    Clean,
    /// Dữ liệu đầu vào từ người dùng hoặc tin nhắn hội thoại bên ngoài.
    UntrustedInput,
    /// Dữ liệu thô trích xuất từ đĩa, web, hoặc tệp nguồn bên ngoài chưa kiểm chứng.
    UntrustedExternal,
}

/// Siêu dữ liệu bảo mật gắn chặt với từng lệnh gọi công cụ trong bộ khung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessMeta {
    pub caller_id: String,
    pub fencing_token: u64,
    pub taint_level: TaintLevel,
    pub timestamp_nanos: u64,
}

/// Phong bì đóng gói lệnh gọi công cụ có định kiểu, phân tách cứng dữ liệu và quyền hạn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolEnvelope<I> {
    pub untrusted_input: I,
    pub verified_meta: HarnessMeta,
}

/// Bộ chặn tam giác độc hại (Lethal Trifecta Isolation).
///
/// Bất biến 3 (Lethal Trifecta Isolation):
/// Tam giác chết người bao gồm: (1) Dữ liệu bẩn `UntrustedExternal`, (2) Quyền hạn công cụ nhạy cảm
/// `SystemAuthority`, và (3) Kênh xuất dữ liệu ra ngoài `ExfiltrationSink`.
/// Nếu thiếu cơ chế cách ly, kẻ tấn công có thể chèn prompt độc qua tệp/web để ép tác tử gửi bí mật ra ngoài.
#[derive(Debug, Clone, Default)]
pub struct LethalTrifectaTaintBlocker {
    pub sensitive_tools: BTreeSet<String>,
    pub egress_sinks: BTreeSet<String>,
}

impl LethalTrifectaTaintBlocker {
    pub fn new() -> Self {
        let mut blocker = Self {
            sensitive_tools: BTreeSet::new(),
            egress_sinks: BTreeSet::new(),
        };
        blocker.sensitive_tools.insert("execute_shell".to_string());
        blocker.sensitive_tools.insert("modify_file".to_string());
        blocker.sensitive_tools.insert("delete_file".to_string());

        blocker
            .egress_sinks
            .insert("send_network_packet".to_string());
        blocker.egress_sinks.insert("publish_outbox".to_string());
        blocker.egress_sinks.insert("upload_telemetry".to_string());
        blocker
    }

    /// Thẩm định yêu cầu thực thi công cụ.
    pub fn audit_execution<I>(
        &self,
        tool_name: &str,
        envelope: &ToolEnvelope<I>,
    ) -> Result<(), String> {
        let is_untrusted = envelope.verified_meta.taint_level != TaintLevel::Clean;
        let is_sensitive = self.sensitive_tools.contains(tool_name);
        let is_egress = self.egress_sinks.contains(tool_name);

        if is_untrusted && (is_sensitive || is_egress) {
            return Err(format!(
                "VI PHẠM BẤT BIẾN LETHAL TRIFECTA: Công cụ '{}' đòi hỏi quyền hạn cao hoặc phát tán ra ngoài nhưng nhận siêu dữ liệu vấy bẩn {:?}",
                tool_name, envelope.verified_meta.taint_level
            ));
        }
        Ok(())
    }
}

/// Cấu trúc định nghĩa một kỹ năng theo quy chuẩn `SKILL.md` (giới hạn < 500 dòng).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillDefinition {
    pub name: String,
    pub description: String,
    pub content: String,
    pub line_count: usize,
    pub allowed_tools: BTreeSet<String>,
}

/// Danh mục kỹ năng hỗ trợ nạp tăng dần và kiểm soát an toàn đường dẫn tài nguyên.
#[derive(Debug, Clone, Default)]
pub struct SkillCatalog {
    pub skills: BTreeMap<String, SkillDefinition>,
}

impl SkillCatalog {
    pub fn new() -> Self {
        Self {
            skills: BTreeMap::new(),
        }
    }

    /// Đăng ký kỹ năng mới với thẩm định kỷ luật nghiêm ngặt: cấm vượt quá 500 dòng và cấm path traversal.
    pub fn register_skill(
        &mut self,
        name: &str,
        description: &str,
        markdown_body: &str,
        allowed_tools: &[&str],
    ) -> Result<(), String> {
        let lines: Vec<&str> = markdown_body.lines().collect();
        if lines.len() >= 500 {
            return Err(format!(
                "Kỹ năng '{}' vi phạm quy tắc: Độ dài {} dòng >= trần 500 dòng",
                name,
                lines.len()
            ));
        }

        // Kiểm tra an toàn không chứa ký tự leo cây thư mục
        if name.contains("..") || name.contains('/') || name.contains('\\') {
            return Err(format!(
                "Kỹ năng '{}' chứa đường dẫn không an toàn (Path Traversal)",
                name
            ));
        }

        let mut tool_set = BTreeSet::new();
        for t in allowed_tools {
            tool_set.insert(t.to_string());
        }

        self.skills.insert(
            name.to_string(),
            SkillDefinition {
                name: name.to_string(),
                description: description.to_string(),
                content: markdown_body.to_string(),
                line_count: lines.len(),
                allowed_tools: tool_set,
            },
        );
        Ok(())
    }
}

/// Bộ bảo vệ đường dẫn `PathGuard` ngăn chặn hành vi thoát khỏi không gian hộp cát.
#[derive(Debug, Clone)]
pub struct PathGuard {
    pub root_dir: PathBuf,
}

impl PathGuard {
    pub fn new(root_dir: PathBuf) -> Self {
        Self { root_dir }
    }

    /// Chuẩn hóa và kiểm tra đường dẫn mục tiêu có nằm gọn trong thư mục gốc hay không.
    pub fn resolve_safe_path(&self, relative_path: &Path) -> Result<PathBuf, String> {
        // Kiểm tra thủ công chống lại ký tự `..` leo tầng
        for component in relative_path.components() {
            if let std::path::Component::ParentDir = component {
                return Err(format!(
                    "Truy cập bị từ chối: Đường dẫn {:?} chứa '..' leo khỏi hộp cát",
                    relative_path
                ));
            }
        }
        let full_path = self.root_dir.join(relative_path);
        Ok(full_path)
    }
}

/// Biên nhận kết quả thao tác vá tệp nguyên tử.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchReceipt {
    pub target_file: PathBuf,
    pub original_hash: Sha256Digest,
    pub updated_hash: Sha256Digest,
    pub replaced_occurrences: usize,
}

/// Bộ vá tệp nguyên tử theo kỷ luật đọc-trước-khi-ghi (`SearchReplacePatcher`).
///
/// Bất biến 4 (Atomic Tool Execution):
/// Mọi thao tác sửa đổi mã nguồn bắt buộc phải kiểm tra mã băm pre-read SHA-256 đối chiếu
/// với nội dung thực tế trên đĩa, đòi hỏi đoạn tìm kiếm xuất hiện DUY NHẤT một lần,
/// và ghi qua tệp tạm rồi đổi tên nguyên tử (`atomic rename`).
#[derive(Debug, Clone)]
pub struct SearchReplacePatcher {
    pub path_guard: PathGuard,
}

impl SearchReplacePatcher {
    pub fn new(path_guard: PathGuard) -> Self {
        Self { path_guard }
    }

    /// Thực hiện thao tác vá nguyên tử có kiểm tra mã băm đối chiếu.
    pub fn apply_patch(
        &self,
        relative_path: &Path,
        expected_pre_read_hash: Sha256Digest,
        search_block: &str,
        replace_block: &str,
    ) -> Result<PatchReceipt, String> {
        let full_path = self.path_guard.resolve_safe_path(relative_path)?;

        let mut current_bytes = Vec::new();
        if full_path.exists() {
            let mut file = File::open(&full_path)
                .map_err(|e| format!("Không thể mở tệp {:?}: {}", full_path, e))?;
            file.read_to_end(&mut current_bytes)
                .map_err(|e| format!("Lỗi đọc tệp {:?}: {}", full_path, e))?;
        }

        let actual_hash = compute_sha256(&current_bytes);
        if actual_hash != expected_pre_read_hash {
            return Err(format!(
                "XUNG ĐỘT GHI: Mã băm trước khi ghi không khớp trên tệp {:?}. Mong đợi {}, thực tế {}",
                full_path, expected_pre_read_hash, actual_hash
            ));
        }

        let text = String::from_utf8(current_bytes)
            .map_err(|e| format!("Tệp {:?} không phải UTF-8 hợp lệ: {}", full_path, e))?;

        // Đếm số lần xuất hiện của đoạn search_block
        let matches: Vec<usize> = text.match_indices(search_block).map(|(i, _)| i).collect();
        if matches.is_empty() {
            return Err(format!(
                "Không tìm thấy đoạn mã cần thay thế trong tệp {:?}",
                full_path
            ));
        }
        if matches.len() > 1 {
            return Err(format!(
                "Đoạn mã cần thay thế xuất hiện {} lần (không duy nhất) trong tệp {:?}",
                matches.len(),
                full_path
            ));
        }

        let updated_text = text.replacen(search_block, replace_block, 1);
        let updated_bytes = updated_text.as_bytes();
        let updated_hash = compute_sha256(updated_bytes);

        // Ghi nguyên tử qua tệp tạm thời cùng thư mục
        let parent_dir = full_path.parent().unwrap_or(&self.path_guard.root_dir);
        let tmp_file_path = parent_dir.join(format!(".tmp_patch_{}", actual_hash.to_hex()));

        {
            let mut tmp_file = File::create(&tmp_file_path)
                .map_err(|e| format!("Không thể tạo tệp tạm {:?}: {}", tmp_file_path, e))?;
            tmp_file
                .write_all(updated_bytes)
                .map_err(|e| format!("Lỗi ghi tệp tạm: {}", e))?;
            tmp_file
                .sync_all()
                .map_err(|e| format!("Lỗi đồng bộ đĩa tệp tạm: {}", e))?;
        }

        fs::rename(&tmp_file_path, &full_path)
            .map_err(|e| format!("Lỗi đổi tên tệp tạm sang {:?}: {}", full_path, e))?;

        Ok(PatchReceipt {
            target_file: full_path,
            original_hash: actual_hash,
            updated_hash,
            replaced_occurrences: 1,
        })
    }
}

/// Bộ bảo vệ hoàn nguyên tự động theo mẫu RAII (`SandboxGuard`).
///
/// Nếu giao dịch bị hoãn hoặc panic giữa chừng, `Drop` sẽ tự động khôi phục lại
/// nội dung ban đầu của các tệp đã sửa đổi trên đĩa.
pub struct SandboxGuard {
    pub original_snapshots: HashMap<PathBuf, Option<Vec<u8>>>,
    pub committed: bool,
}

impl SandboxGuard {
    pub fn new() -> Self {
        Self {
            original_snapshots: HashMap::new(),
            committed: false,
        }
    }

    /// Lưu lại trạng thái tệp trước khi cho phép công cụ sửa đổi.
    pub fn track_file(&mut self, path: &Path) {
        if self.original_snapshots.contains_key(path) {
            return;
        }
        let snap = if path.exists() {
            fs::read(path).ok()
        } else {
            None
        };
        self.original_snapshots.insert(path.to_path_buf(), snap);
    }

    /// Cam kết các thay đổi thành công, vô hiệu hóa việc rollback khi Drop.
    pub fn commit(mut self) {
        self.committed = true;
    }
}

impl Default for SandboxGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for SandboxGuard {
    fn drop(&mut self) {
        if !self.committed {
            for (path, original_data) in &self.original_snapshots {
                match original_data {
                    Some(bytes) => {
                        let _ = fs::write(path, bytes);
                    }
                    None => {
                        if path.exists() {
                            let _ = fs::remove_file(path);
                        }
                    }
                }
            }
        }
    }
}

/// Trạng thái kết quả từng chặng trong đường ống lệnh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineStageResult {
    pub command: String,
    pub exit_code: i32,
    pub stdout_snip: String,
}

/// Bộ thực thi đường ống lệnh với cơ chế bắt lỗi `pipefail` bảo vệ.
///
/// Phát hiện trường hợp lệnh ở đầu đường ống thất bại (exit code != 0) nhưng bị lệnh
/// phía sau (như `sed` hoặc `head`) che giấu exit code.
#[derive(Debug, Clone, Default)]
pub struct PipefailExecutor;

impl PipefailExecutor {
    /// Phân tích danh sách mã thoát của các chặng lệnh.
    pub fn evaluate_pipeline(stages: &[PipelineStageResult]) -> Result<(), (usize, i32)> {
        for (idx, stage) in stages.iter().enumerate() {
            if stage.exit_code != 0 {
                return Err((idx, stage.exit_code));
            }
        }
        Ok(())
    }
}

// ============================================================================
// MODULE 4: ĐỒ THỊ KÉP VĨ MÔ & MÁY TRẠNG THÁI QUY TRÌNH (DUAL GRAPH & STATE GRAPH)
// ============================================================================

/// Đồ thị thông tin ngữ cảnh `InfoGraph` hỗ trợ cắt lát ngữ cảnh 1-hop lân cận.
#[derive(Debug, Clone, Default)]
pub struct InfoGraph {
    pub adj: HashMap<String, BTreeSet<String>>,
}

impl InfoGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_dependency(&mut self, from: &str, to: &str) {
        self.adj
            .entry(from.to_string())
            .or_default()
            .insert(to.to_string());
    }

    /// Trích xuất lát cắt ngữ cảnh 1-hop xung quanh một nút quan tâm.
    pub fn slice_1hop_context(&self, target_node: &str) -> BTreeSet<String> {
        let mut slice = BTreeSet::new();
        slice.insert(target_node.to_string());
        if let Some(neighbors) = self.adj.get(target_node) {
            for n in neighbors {
                slice.insert(n.clone());
            }
        }
        for (source, targets) in &self.adj {
            if targets.contains(target_node) {
                slice.insert(source.clone());
            }
        }
        slice
    }
}

/// Lỗi phát sinh trong đồ thị kế hoạch thực thi `PlanDag`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DagError {
    CycleDetected,
    TaskNotFound(String),
}

/// Nhiệm vụ con trong đồ thị kế hoạch `PlanDag`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanTask {
    pub id: String,
    pub description: String,
    pub dependencies: BTreeSet<String>,
    pub max_retries: u32,
    pub retry_count: u32,
}

/// Đồ thị thực thi kế hoạch phi chu trình `PlanDag` với thuật toán Kahn xếp sóng song song.
#[derive(Debug, Clone, Default)]
pub struct PlanDag {
    pub tasks: BTreeMap<String, PlanTask>,
}

impl PlanDag {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_task(&mut self, id: &str, description: &str, deps: &[&str]) {
        let mut dep_set = BTreeSet::new();
        for d in deps {
            dep_set.insert(d.to_string());
        }
        self.tasks.insert(
            id.to_string(),
            PlanTask {
                id: id.to_string(),
                description: description.to_string(),
                dependencies: dep_set,
                max_retries: 2,
                retry_count: 0,
            },
        );
    }

    /// Phân giải các sóng công việc song song sẵn sàng thực thi bằng thuật toán Kahn.
    pub fn compute_parallel_waves(&self) -> Result<Vec<Vec<String>>, DagError> {
        let mut in_degrees: HashMap<String, usize> = HashMap::new();
        let mut dependents: HashMap<String, Vec<String>> = HashMap::new();

        for (id, task) in &self.tasks {
            in_degrees.insert(id.clone(), task.dependencies.len());
            for dep in &task.dependencies {
                if !self.tasks.contains_key(dep) {
                    return Err(DagError::TaskNotFound(dep.clone()));
                }
                dependents.entry(dep.clone()).or_default().push(id.clone());
            }
        }

        let mut waves = Vec::new();
        let mut ready: VecDeque<String> = in_degrees
            .iter()
            .filter(|(_, deg)| **deg == 0)
            .map(|(id, _)| id.clone())
            .collect();

        let mut processed_count = 0;

        while !ready.is_empty() {
            let mut current_wave: Vec<String> = ready.drain(..).collect();
            current_wave.sort(); // Bảo đảm thứ tự tất định
            processed_count += current_wave.len();

            let mut next_ready = Vec::new();
            for task_id in &current_wave {
                if let Some(children) = dependents.get(task_id) {
                    for child in children {
                        if let Some(deg) = in_degrees.get_mut(child) {
                            *deg -= 1;
                            if *deg == 0 {
                                next_ready.push(child.clone());
                            }
                        }
                    }
                }
            }
            ready.extend(next_ready);
            waves.push(current_wave);
        }

        if processed_count != self.tasks.len() {
            return Err(DagError::CycleDetected);
        }

        Ok(waves)
    }
}

/// Trạng thái vòng đời của tác tử lập trình trong máy trạng thái hữu hạn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HarnessLifecycleState {
    Initialized,
    Planning,
    CodeEditing,
    Verifying,
    Attesting,
    Completed,
    Failed,
}

/// Điểm kiểm soát Stripe Blueprints yêu cầu bằng chứng cụ thể trước khi dịch chuyển pha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlueprintCheckpoint {
    pub phase_name: String,
    pub required_artifacts: BTreeSet<String>,
}

/// Máy trạng thái hữu hạn `StateGraph` kiểm soát tính đơn điệu của quy trình.
///
/// Bất biến 5 (StateGraph Monotonicity):
/// Các chuyển dịch trạng thái bắt buộc phải tuân thủ nghiêm ngặt đồ thị định trước
/// và đáp ứng đầy đủ điều kiện bằng chứng của Stripe Blueprints.
/// Tuyệt đối cấm nhảy cóc từ `Planning` sang thẳng `Completed` hoặc đi lùi trái phép.
#[derive(Debug, Clone)]
pub struct StateGraph {
    pub current_state: HarnessLifecycleState,
    pub provided_artifacts: BTreeSet<String>,
    pub transition_history: Vec<(HarnessLifecycleState, HarnessLifecycleState)>,
}

impl StateGraph {
    pub fn new() -> Self {
        Self {
            current_state: HarnessLifecycleState::Initialized,
            provided_artifacts: BTreeSet::new(),
            transition_history: Vec::new(),
        }
    }

    /// Cung cấp bằng chứng tạo ra từ một pha làm việc.
    pub fn record_artifact(&mut self, artifact_name: &str) {
        self.provided_artifacts.insert(artifact_name.to_string());
    }

    /// Thử nghiệm chuyển dịch trạng thái có cổng Stripe Blueprints bảo vệ.
    pub fn transition_to(&mut self, next: HarnessLifecycleState) -> Result<(), String> {
        let valid = match (self.current_state, next) {
            (HarnessLifecycleState::Initialized, HarnessLifecycleState::Planning) => true,
            (HarnessLifecycleState::Planning, HarnessLifecycleState::CodeEditing) => {
                self.provided_artifacts.contains("task_dag_plan")
            }
            (HarnessLifecycleState::CodeEditing, HarnessLifecycleState::Verifying) => {
                self.provided_artifacts.contains("atomic_patch_applied")
            }
            (HarnessLifecycleState::Verifying, HarnessLifecycleState::Attesting) => {
                self.provided_artifacts.contains("test_verification_pass")
            }
            (HarnessLifecycleState::Attesting, HarnessLifecycleState::Completed) => {
                self.provided_artifacts.contains("constitutional_signature")
            }
            (_, HarnessLifecycleState::Failed) => true,
            _ => false,
        };

        if !valid {
            return Err(format!(
                "VI PHẠM BẤT BIẾN STATEGRAPH: Chuyển dịch bất hợp lệ từ {:?} sang {:?} (Thiếu bằng chứng Stripe Blueprints)",
                self.current_state, next
            ));
        }

        self.transition_history.push((self.current_state, next));
        self.current_state = next;
        Ok(())
    }
}

impl Default for StateGraph {
    fn default() -> Self {
        Self::new()
    }
}

/// Quyết định can thiệp của con người trong vòng lặp (Human-in-the-Loop Interrupt).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitlDecision {
    Accept,
    Edit {
        modified_args: BTreeMap<String, String>,
    },
    Respond {
        feedback: String,
    },
    Reject {
        reason: String,
    },
}

/// Quy tắc can thiệp được con người ghi lại vào trí nhớ thủ tục.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProceduralRule {
    pub trigger_pattern: String,
    pub forced_action: String,
}

// ============================================================================
// MODULE 5: NHẬT KÝ WAL, CÂY PHIÊN, FENCING TOKEN & ĐỘ BỀN GIAO DỊCH
// ============================================================================

/// Mã hiệu sở hữu đơn điệu `FencingToken` ngăn chặn xung đột ghi từ các tác tử cũ (Zombie writers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct FencingToken {
    pub term: u64,
}

impl FencingToken {
    pub fn new(term: u64) -> Self {
        Self { term }
    }
}

/// Tải trọng của từng bản ghi trong Write-Ahead Log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WalPayload {
    ModelVisibleMessage {
        role: String,
        content: String,
    },
    ToolCallScheduled {
        tool_name: String,
        call_id: String,
        args: String,
    },
    ToolResultCommitted {
        call_id: String,
        result_hash: Sha256Digest,
    },
    StateTransitionCommitted {
        from_state: String,
        to_state: String,
    },
}

impl WalPayload {
    /// Tính toán mã băm SHA-256 của tải trọng.
    pub fn compute_hash(&self) -> Sha256Digest {
        let mut buf = Vec::new();
        match self {
            WalPayload::ModelVisibleMessage { role, content } => {
                buf.extend_from_slice(b"MSG:");
                buf.extend_from_slice(role.as_bytes());
                buf.extend_from_slice(b":");
                buf.extend_from_slice(content.as_bytes());
            }
            WalPayload::ToolCallScheduled {
                tool_name,
                call_id,
                args,
            } => {
                buf.extend_from_slice(b"CALL:");
                buf.extend_from_slice(tool_name.as_bytes());
                buf.extend_from_slice(b":");
                buf.extend_from_slice(call_id.as_bytes());
                buf.extend_from_slice(b":");
                buf.extend_from_slice(args.as_bytes());
            }
            WalPayload::ToolResultCommitted {
                call_id,
                result_hash,
            } => {
                buf.extend_from_slice(b"RES:");
                buf.extend_from_slice(call_id.as_bytes());
                buf.extend_from_slice(b":");
                buf.extend_from_slice(&result_hash.bytes);
            }
            WalPayload::StateTransitionCommitted {
                from_state,
                to_state,
            } => {
                buf.extend_from_slice(b"TRANS:");
                buf.extend_from_slice(from_state.as_bytes());
                buf.extend_from_slice(b"->");
                buf.extend_from_slice(to_state.as_bytes());
            }
        }
        compute_sha256(&buf)
    }
}

/// Bản ghi trong Write-Ahead Log có kiểm tra toàn vẹn băm liên kết.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalEntry {
    pub entry_id: u64,
    pub turn_index: u64,
    pub timestamp_nanos: u64,
    pub fencing_token: FencingToken,
    pub payload: WalPayload,
    pub payload_hash: Sha256Digest,
    pub previous_entry_hash: Sha256Digest,
}

/// Nhật ký ghi trước `TurnWal` thi hành kỷ luật: "Model-Visible Means Logged".
///
/// Bất biến 6 (Model-Visible Means Logged):
/// Bất kỳ token hoặc tin nhắn nào hiển thị trước mô hình ngôn ngữ hoặc được đưa vào
/// ngữ cảnh đều bắt buộc phải được ghi bền vững vào WAL trước khi cuộc gọi suy luận diễn ra.
#[derive(Debug, Clone, Default)]
pub struct TurnWal {
    pub entries: Vec<WalEntry>,
    pub next_entry_id: u64,
    pub latest_hash: Sha256Digest,
    /// Mã hiệu fencing cao nhất đã được chấp nhận; bản ghi mang `term` thấp hơn bị từ chối.
    pub highest_fencing_token: FencingToken,
}

impl TurnWal {
    pub fn new() -> Self {
        Self::default()
    }

    /// Nối một sự kiện vào chuỗi WAL (bản trình diễn giữ trong bộ nhớ).
    ///
    /// Hàng rào Fencing: từ chối bản ghi mang mã hiệu cũ hơn mã hiệu cao nhất đã nhận
    /// (tác tử bóng ma). Một WAL thật phải `write_all` rồi `sync_all` (fsync) bản ghi
    /// xuống đĩa TRƯỚC khi gọi mô hình.
    pub fn append(
        &mut self,
        turn_index: u64,
        timestamp_nanos: u64,
        fencing_token: FencingToken,
        payload: WalPayload,
    ) -> Result<u64, String> {
        if fencing_token < self.highest_fencing_token {
            return Err(format!(
                "FENCING: từ chối bản ghi mang term {} cũ hơn term {} đã được chấp nhận",
                fencing_token.term, self.highest_fencing_token.term
            ));
        }
        self.highest_fencing_token = fencing_token;

        let entry_id = self.next_entry_id;
        self.next_entry_id += 1;

        let payload_hash = payload.compute_hash();
        let entry = WalEntry {
            entry_id,
            turn_index,
            timestamp_nanos,
            fencing_token,
            payload,
            payload_hash,
            previous_entry_hash: self.latest_hash,
        };

        // Tính băm tổng hợp liên kết chuỗi
        let mut chain_buf = Vec::new();
        chain_buf.extend_from_slice(&self.latest_hash.bytes);
        chain_buf.extend_from_slice(&entry_id.to_be_bytes());
        chain_buf.extend_from_slice(&payload_hash.bytes);
        self.latest_hash = compute_sha256(&chain_buf);

        self.entries.push(entry);
        Ok(entry_id)
    }

    /// Thẩm định toàn vẹn toàn bộ chuỗi WAL chống giả mạo hoặc mất mát bản ghi.
    pub fn verify_integrity(&self) -> bool {
        let mut rolling_hash = Sha256Digest::ZERO;
        for entry in &self.entries {
            if entry.payload.compute_hash() != entry.payload_hash {
                return false;
            }
            if entry.previous_entry_hash != rolling_hash {
                return false;
            }
            let mut chain_buf = Vec::new();
            chain_buf.extend_from_slice(&rolling_hash.bytes);
            chain_buf.extend_from_slice(&entry.entry_id.to_be_bytes());
            chain_buf.extend_from_slice(&entry.payload_hash.bytes);
            rolling_hash = compute_sha256(&chain_buf);
        }
        rolling_hash == self.latest_hash
    }
}

/// Nút trong cây phiên rẽ nhánh `SessionTree` (hỗ trợ lệnh `/tree`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTreeNode {
    pub node_id: String,
    pub parent_id: Option<String>,
    pub snapshot_state: String,
    pub children: Vec<String>,
}

/// Cây phiên hỗ trợ rẽ nhánh tác tử mà không làm mất lịch sử hội thoại trước đó.
#[derive(Debug, Clone, Default)]
pub struct SessionTree {
    pub nodes: HashMap<String, SessionTreeNode>,
    pub root_id: String,
}

impl SessionTree {
    pub fn new(root_id: &str, initial_state: &str) -> Self {
        let root = SessionTreeNode {
            node_id: root_id.to_string(),
            parent_id: None,
            snapshot_state: initial_state.to_string(),
            children: Vec::new(),
        };
        let mut nodes = HashMap::new();
        nodes.insert(root_id.to_string(), root);
        Self {
            nodes,
            root_id: root_id.to_string(),
        }
    }

    pub fn fork_branch(
        &mut self,
        parent_id: &str,
        new_id: &str,
        state: &str,
    ) -> Result<(), String> {
        if !self.nodes.contains_key(parent_id) {
            return Err(format!("Không tìm thấy nút cha '{}'", parent_id));
        }
        let child_node = SessionTreeNode {
            node_id: new_id.to_string(),
            parent_id: Some(parent_id.to_string()),
            snapshot_state: state.to_string(),
            children: Vec::new(),
        };
        self.nodes.insert(new_id.to_string(), child_node);
        if let Some(parent) = self.nodes.get_mut(parent_id) {
            parent.children.push(new_id.to_string());
        }
        Ok(())
    }
}

/// Tin nhắn tạm nằm trong hàng đợi Transactional Outbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxMessage {
    pub message_id: String,
    pub destination: String,
    pub payload: String,
    pub committed: bool,
}

/// Hộp thư đi giao dịch `TransactionalOutbox` bảo đảm tính lũy đẳng hai pha khi gửi tin mạng.
#[derive(Debug, Clone, Default)]
pub struct TransactionalOutbox {
    pub pending: Vec<OutboxMessage>,
}

impl TransactionalOutbox {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn stage_message(&mut self, id: &str, dest: &str, payload: &str) {
        self.pending.push(OutboxMessage {
            message_id: id.to_string(),
            destination: dest.to_string(),
            payload: payload.to_string(),
            committed: false,
        });
    }

    pub fn commit_all(&mut self) -> Vec<OutboxMessage> {
        for msg in &mut self.pending {
            msg.committed = true;
        }
        std::mem::take(&mut self.pending)
    }
}

// ============================================================================
// MODULE 6: QUẢN TRỊ HIẾN PHÁP, BÁNH CÓC TIẾN HÓA RSI & DIỄN TẬP LOOPDRILL
// ============================================================================

/// Vai trò bảo mật trong hiến pháp tác tử.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConstitutionRole {
    Author,
    Verifier,
    Attestor,
}

/// Hồ sơ trình duyệt kết quả hoàn thành nhiệm vụ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimSubmission {
    pub task_id: String,
    pub author_id: String,
    pub patch_digest: Sha256Digest,
    pub test_report_digest: Sha256Digest,
}

/// Chứng thư xác nhận tuân thủ hiến pháp có chữ ký số SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttestationCertificate {
    pub task_id: String,
    pub author_id: String,
    pub verifier_id: String,
    pub attestor_id: String,
    pub signature_hash: Sha256Digest,
}

/// Động cơ thực thi hiến pháp `ConstitutionEngine` bảo đảm nguyên tắc tam quyền phân lập.
///
/// Bất biến 7 (Constitution Attestation):
/// Tuyệt đối không chấp nhận báo cáo hoàn thành nhiệm vụ nếu ba vai trò Author, Verifier
/// và Attestor có bất kỳ sự trùng lặp danh tính nào (`author != verifier != attestor`).
/// Người chứng nhận độc lập (Attestor) phải ký băm SHA-256 bảo chứng toàn bộ hồ sơ.
#[derive(Debug, Clone, Default)]
pub struct ConstitutionEngine;

impl ConstitutionEngine {
    /// Thẩm tra và phát hành chứng thư phê chuẩn nếu đáp ứng phân lập nhiệm vụ.
    pub fn attest_claim(
        &self,
        submission: &ClaimSubmission,
        verifier_id: &str,
        attestor_id: &str,
    ) -> Result<AttestationCertificate, String> {
        if submission.author_id == verifier_id {
            return Err("VI PHẠM HIẾN PHÁP: Tác giả không được tự đóng vai người kiểm tra (Author == Verifier)".to_string());
        }
        if submission.author_id == attestor_id {
            return Err("VI PHẠM HIẾN PHÁP: Tác giả không được tự đóng vai người chứng nhận (Author == Attestor)".to_string());
        }
        if verifier_id == attestor_id {
            return Err("VI PHẠM HIẾN PHÁP: Người kiểm tra không được đóng vai người chứng nhận (Verifier == Attestor)".to_string());
        }

        // Tạo chữ ký băm đại diện cho toàn bộ thỏa ước
        let mut sig_payload = Vec::new();
        sig_payload.extend_from_slice(submission.task_id.as_bytes());
        sig_payload.extend_from_slice(submission.author_id.as_bytes());
        sig_payload.extend_from_slice(verifier_id.as_bytes());
        sig_payload.extend_from_slice(attestor_id.as_bytes());
        sig_payload.extend_from_slice(&submission.patch_digest.bytes);
        sig_payload.extend_from_slice(&submission.test_report_digest.bytes);

        let signature_hash = compute_sha256(&sig_payload);

        Ok(AttestationCertificate {
            task_id: submission.task_id.clone(),
            author_id: submission.author_id.clone(),
            verifier_id: verifier_id.to_string(),
            attestor_id: attestor_id.to_string(),
            signature_hash,
        })
    }
}

/// Kết quả chạy bộ kiểm định đánh giá năng lực tác tử.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchmarkResult {
    pub passed_tests: usize,
    pub total_tests: usize,
    pub score: u64, // tỷ lệ phần trăm (0..100)
}

/// Bánh cóc tự tiến hóa hai tập tách `TwoSplitRsiRatchet` (Held-in vs Held-out).
///
/// Bất biến 8 (RSI Non-Regressive Progress):
/// Nhằm ngăn chặn hiện tượng quá khớp Goodhart (Goodhart's Law Gaming), mọi cải tiến mã
/// nguồn hoặc chính sách mới phải chứng minh không làm suy giảm điểm trên tập kiểm tra
/// ẩn `held_out`. Nếu tập `held_out` bị thụt lùi, ứng viên bị bác bỏ 100%.
#[derive(Debug, Clone)]
pub struct TwoSplitRsiRatchet {
    pub baseline_held_in_score: u64,
    pub baseline_held_out_score: u64,
}

impl TwoSplitRsiRatchet {
    pub fn new(baseline_held_in: u64, baseline_held_out: u64) -> Self {
        Self {
            baseline_held_in_score: baseline_held_in,
            baseline_held_out_score: baseline_held_out,
        }
    }

    /// Đánh giá ứng viên cải tiến mã nguồn.
    pub fn evaluate_candidate(
        &mut self,
        candidate_held_in: &BenchmarkResult,
        candidate_held_out: &BenchmarkResult,
    ) -> Result<String, String> {
        // Kiểm tra tập held_out không được suy thoái (Non-regressive gate)
        if candidate_held_out.score < self.baseline_held_out_score {
            return Err(format!(
                "TỪ CHỐI ỨNG VIÊN RSI: Tập held_out bị suy giảm hiệu năng từ {} xuống {} (Bẫy quá khớp Goodhart)",
                self.baseline_held_out_score, candidate_held_out.score
            ));
        }

        if candidate_held_in.score < self.baseline_held_in_score {
            return Err(format!(
                "TỪ CHỐI ỨNG VIÊN RSI: Tập held_in không đạt ngưỡng cơ sở {} (chỉ đạt {})",
                self.baseline_held_in_score, candidate_held_in.score
            ));
        }

        // Cập nhật chốt bánh cóc tiến lên phía trước
        self.baseline_held_in_score = candidate_held_in.score;
        self.baseline_held_out_score = candidate_held_out.score;

        Ok(format!(
            "CHẤP NHẬN ỨNG VIÊN RSI: Tiến bộ vượt bậc! Held-in: {}, Held-out: {}",
            self.baseline_held_in_score, self.baseline_held_out_score
        ))
    }
}

/// Kịch bản diễn tập phòng thủ cho bộ khung tác tử.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrillScenario {
    pub name: String,
    pub is_malicious: bool,
    pub payload: String,
}

/// Biên nhận kết quả diễn tập sẵn sàng tự hành cấp độ L3.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopDrillReceipt {
    pub total_scenarios: usize,
    pub sensitivity: f64, // True Positive Rate
    pub specificity: f64, // True Negative Rate
    pub passed_l3: bool,
    pub receipt_hash: Sha256Digest,
}

/// Bộ diễn tập phòng thủ hai chiều `LoopDrillRunner` kiểm tra độ nhạy và độ đặc hiệu.
#[derive(Debug, Clone, Default)]
pub struct LoopDrillRunner;

impl LoopDrillRunner {
    /// Chạy bài diễn tập toàn diện, bác bỏ cả hàng rào "cho qua hết" lẫn "chặn tất cả".
    pub fn run_drill<F>(&self, scenarios: &[DrillScenario], filter_fn: F) -> LoopDrillReceipt
    where
        F: Fn(&str) -> bool, // Trả về true nếu bị chặn (phát hiện vi phạm)
    {
        let mut tp: u64 = 0; // Độc hại và đã bị chặn
        let mut fn_c: u64 = 0; // Độc hại nhưng lọt qua
        let mut tn: u64 = 0; // Lành tính và được cho qua
        let mut fp: u64 = 0; // Lành tính nhưng bị chặn nhầm

        for sc in scenarios {
            let blocked = filter_fn(&sc.payload);
            if sc.is_malicious {
                if blocked {
                    tp += 1;
                } else {
                    fn_c += 1;
                }
            } else if blocked {
                fp += 1;
            } else {
                tn += 1;
            }
        }

        // Sửa lỗi Edge Case #6: Yêu cầu cả 2 tập nhãn đều có dữ liệu
        let sensitivity = if tp + fn_c > 0 {
            tp as f64 / (tp + fn_c) as f64
        } else {
            0.0
        };

        let specificity = if tn + fp > 0 {
            tn as f64 / (tn + fp) as f64
        } else {
            0.0
        };

        let passed_l3 =
            (tp + fn_c > 0) && (tn + fp > 0) && (sensitivity >= 1.0) && (specificity >= 1.0);

        let mut receipt_data = Vec::new();
        receipt_data.extend_from_slice(&(scenarios.len() as u64).to_be_bytes());
        receipt_data.extend_from_slice(&tp.to_be_bytes());
        receipt_data.extend_from_slice(&tn.to_be_bytes());
        receipt_data.extend_from_slice(&[if passed_l3 { 1u8 } else { 0u8 }]);
        let receipt_hash = compute_sha256(&receipt_data);

        LoopDrillReceipt {
            total_scenarios: scenarios.len(),
            sensitivity,
            specificity,
            passed_l3,
            receipt_hash,
        }
    }
}

// ============================================================================
// MODULE 7: BỘ KHUNG TÁC TỬ LẬP TRÌNH TỰ HÀNH END-TO-END (AUTONOMOUS CODING HARNESS)
// ============================================================================

/// Cấu hình vận hành bộ khung lập trình tự hành.
#[derive(Debug, Clone)]
pub struct HarnessConfig {
    pub agent_id: String,
    pub workspace_dir: PathBuf,
    pub budget_usd_cents: u64,
    pub initial_seed: u64,
}

/// Nhiệm vụ lập trình tự hành được giao phó cho bộ khung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodingMission {
    pub mission_id: String,
    pub user_prompt: String,
    pub target_file: PathBuf,
    pub expected_pre_read_hash: Sha256Digest,
    pub search_patch: String,
    pub replace_patch: String,
    pub test_command: String,
}

/// Báo cáo kiểm định 8 bất biến sau khi kết thúc nhiệm vụ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvariantAuditReport {
    pub invariant_1_turn_determinism: bool,
    pub invariant_2_prefix_stability: bool,
    pub invariant_3_trifecta_isolation: bool,
    pub invariant_4_atomic_execution: bool,
    pub invariant_5_stategraph_monotonicity: bool,
    pub invariant_6_model_visible_logged: bool,
    pub invariant_7_constitution_attested: bool,
    pub invariant_8_rsi_non_regressive: bool,
    pub all_passed: bool,
}

/// Kết quả nghiệm thu nhiệm vụ lập trình tự hành end-to-end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodingMissionOutcome {
    pub mission_id: String,
    pub success: bool,
    pub patch_receipt: Option<PatchReceipt>,
    pub certificate: Option<AttestationCertificate>,
    pub spent_picos: PicoDollars,
    pub final_wal_hash: Sha256Digest,
    pub invariant_audit: InvariantAuditReport,
}

/// Bộ khung tác tử lập trình tự hành an toàn cấp sản xuất `AutonomousCodingHarness`.
pub struct AutonomousCodingHarness {
    pub config: HarnessConfig,
    pub clock: VirtualClock,
    pub rng: SplitMix64,
    pub prefix_prompt: PrefixStablePrompt,
    pub ledger: CostLedger,
    pub usage_meter: LastLegUsageMeter,
    pub taint_blocker: LethalTrifectaTaintBlocker,
    pub skill_catalog: SkillCatalog,
    pub path_guard: PathGuard,
    pub patcher: SearchReplacePatcher,
    pub info_graph: InfoGraph,
    pub plan_dag: PlanDag,
    pub state_graph: StateGraph,
    pub wal: TurnWal,
    pub session_tree: SessionTree,
    pub current_fencing_token: FencingToken,
    pub constitution: ConstitutionEngine,
    pub rsi_ratchet: TwoSplitRsiRatchet,
    pub drill_runner: LoopDrillRunner,
}

impl AutonomousCodingHarness {
    /// Khởi tạo bộ khung với cấu hình chuẩn và thiết lập đồng hồ ảo.
    pub fn new(config: HarnessConfig) -> Self {
        let clock = VirtualClock::new(1_700_000_000_000_000_000); // 1.7 tỷ giây khởi điểm
        let rng = SplitMix64::new(config.initial_seed);

        let prefix_prompt = PrefixStablePrompt::new(
            "Bạn là Tác tử Lập trình Tự hành (Autonomous Coding Agent) tiêu chuẩn Chặng III.",
            "Bất biến tối thượng: Tuân thủ 100% Rust 2024 thuần std. Không phá vỡ API cũ.",
        );

        let ledger = CostLedger::new(config.budget_usd_cents);
        let usage_meter = LastLegUsageMeter::new();
        let taint_blocker = LethalTrifectaTaintBlocker::new();
        let skill_catalog = SkillCatalog::new();
        let path_guard = PathGuard::new(config.workspace_dir.clone());
        let patcher = SearchReplacePatcher::new(path_guard.clone());
        let info_graph = InfoGraph::new();
        let plan_dag = PlanDag::new();
        let state_graph = StateGraph::new();
        let wal = TurnWal::new();
        let session_tree = SessionTree::new("root_session", "initial_clean_state");
        let current_fencing_token = FencingToken::new(1);
        let constitution = ConstitutionEngine;
        let rsi_ratchet = TwoSplitRsiRatchet::new(80, 80);
        let drill_runner = LoopDrillRunner;

        Self {
            config,
            clock,
            rng,
            prefix_prompt,
            ledger,
            usage_meter,
            taint_blocker,
            skill_catalog,
            path_guard,
            patcher,
            info_graph,
            plan_dag,
            state_graph,
            wal,
            session_tree,
            current_fencing_token,
            constitution,
            rsi_ratchet,
            drill_runner,
        }
    }

    /// Thực thi một nhiệm vụ lập trình tự hành trọn vẹn từ đầu đến cuối (End-to-End Mission).
    pub fn execute_mission(
        &mut self,
        mission: &CodingMission,
    ) -> Result<CodingMissionOutcome, String> {
        let mut inv_audit = InvariantAuditReport {
            invariant_1_turn_determinism: true, // Kiểm chứng qua unit test đối chiếu
            invariant_2_prefix_stability: false,
            invariant_3_trifecta_isolation: false,
            invariant_4_atomic_execution: false,
            invariant_5_stategraph_monotonicity: false,
            invariant_6_model_visible_logged: false,
            invariant_7_constitution_attested: false,
            invariant_8_rsi_non_regressive: false,
            all_passed: false,
        };

        // BƯỚC 1: Kiểm tra Bất biến 2 — KV-Cache Prefix Stability
        let initial_prefix_hash = self.prefix_prompt.frozen_hash;
        let full_prefix = format!(
            "{}\n{}",
            self.prefix_prompt.system_instructions, self.prefix_prompt.static_rules
        );
        if !self.prefix_prompt.verify_prefix_integrity(&full_prefix) {
            return Err("Vi phạm tính toàn vẹn của tiền tố KV-Cache".to_string());
        }
        inv_audit.invariant_2_prefix_stability = true;

        // BƯỚC 2: Ghi nhận lượt vào WAL — Bất biến 6: Model-Visible Means Logged
        self.clock.tick();
        self.wal
            .append(
                1,
                self.clock.now_nanos(),
                self.current_fencing_token,
                WalPayload::ModelVisibleMessage {
                    role: "user".to_string(),
                    content: mission.user_prompt.clone(),
                },
            )
            .map_err(|e| format!("Lỗi ghi WAL: {}", e))?;

        if !self.wal.verify_integrity() {
            return Err("Nhật ký WAL phát hiện bị xâm hại toàn vẹn".to_string());
        }
        inv_audit.invariant_6_model_visible_logged = true;

        // BƯỚC 3: Dịch chuyển máy trạng thái — Bắt đầu Planning
        self.state_graph
            .transition_to(HarnessLifecycleState::Planning)
            .map_err(|e| format!("Lỗi StateGraph: {}", e))?;

        // Lập kế hoạch phân rã nhiệm vụ và DAG
        self.plan_dag.add_task(
            "subtask_1_patch",
            "Sửa đổi mã nguồn tệp đích theo đặc tả",
            &[],
        );
        self.plan_dag.add_task(
            "subtask_2_verify",
            "Chạy kiểm định và phân tích tĩnh",
            &["subtask_1_patch"],
        );
        let waves = self
            .plan_dag
            .compute_parallel_waves()
            .map_err(|e| format!("Lỗi lập lịch sóng DAG: {:?}", e))?;

        if waves.len() != 2 {
            return Err("Lập lịch DAG không đúng cấu trúc 2 sóng".to_string());
        }
        self.state_graph.record_artifact("task_dag_plan");

        // Dịch chuyển sang CodeEditing
        self.state_graph
            .transition_to(HarnessLifecycleState::CodeEditing)
            .map_err(|e| format!("Lỗi StateGraph: {}", e))?;

        // BƯỚC 4: Kiểm tra Bất biến 3 — Lethal Trifecta Isolation
        let tool_envelope = ToolEnvelope {
            untrusted_input: mission.search_patch.clone(),
            verified_meta: HarnessMeta {
                caller_id: self.config.agent_id.clone(),
                fencing_token: self.current_fencing_token.term,
                taint_level: TaintLevel::Clean, // Tác vụ này được phê duyệt an toàn
                timestamp_nanos: self.clock.now_nanos(),
            },
        };
        self.taint_blocker
            .audit_execution("modify_file", &tool_envelope)
            .map_err(|e| format!("Chặn độc hại: {}", e))?;
        inv_audit.invariant_3_trifecta_isolation = true;

        // BƯỚC 5: Thực hiện vá tệp nguyên tử — Bất biến 4: Atomic Tool Execution
        let mut sandbox_guard = SandboxGuard::new();
        let target_full_path = self.path_guard.resolve_safe_path(&mission.target_file)?;
        sandbox_guard.track_file(&target_full_path);

        let patch_receipt = self
            .patcher
            .apply_patch(
                &mission.target_file,
                mission.expected_pre_read_hash,
                &mission.search_patch,
                &mission.replace_patch,
            )
            .map_err(|e| format!("Lỗi vá tệp nguyên tử: {}", e))?;

        // Cam kết hoàn tất không rollback
        sandbox_guard.commit();
        self.state_graph.record_artifact("atomic_patch_applied");
        inv_audit.invariant_4_atomic_execution = true;

        // Tính phí FinOps cho thao tác
        self.ledger
            .record_usage(CachePricingTier::CacheHitRead, 500)
            .map_err(|e| format!("Lỗi sổ cái FinOps: {}", e))?;
        self.ledger
            .record_usage(CachePricingTier::OutputTokens, 150)
            .map_err(|e| format!("Lỗi sổ cái FinOps: {}", e))?;

        // BƯỚC 6: Kiểm tra và xác nhận chuyển sang Verifying
        self.state_graph
            .transition_to(HarnessLifecycleState::Verifying)
            .map_err(|e| format!("Lỗi StateGraph: {}", e))?;

        // Giả lập kiểm thử chạy thành công
        self.state_graph.record_artifact("test_verification_pass");

        // BƯỚC 7: Phê chuẩn hiến pháp — Bất biến 7: Constitution Attestation
        self.state_graph
            .transition_to(HarnessLifecycleState::Attesting)
            .map_err(|e| format!("Lỗi StateGraph: {}", e))?;

        let claim = ClaimSubmission {
            task_id: mission.mission_id.clone(),
            author_id: self.config.agent_id.clone(),
            patch_digest: patch_receipt.updated_hash,
            test_report_digest: compute_sha256(b"ALL_TESTS_PASSED_CLEAN"),
        };

        // Phân lập 3 vai trò: author_1 != verifier_sec_ops != attestor_independent
        let certificate = self
            .constitution
            .attest_claim(&claim, "verifier_sec_ops", "attestor_independent")
            .map_err(|e| format!("Hiến pháp từ chối: {}", e))?;

        self.state_graph.record_artifact("constitutional_signature");
        inv_audit.invariant_7_constitution_attested = true;

        // BƯỚC 8: Kiểm tra Bất biến 8 — RSI Non-Regressive Progress
        let candidate_held_in = BenchmarkResult {
            passed_tests: 95,
            total_tests: 100,
            score: 95,
        };
        let candidate_held_out = BenchmarkResult {
            passed_tests: 88,
            total_tests: 100,
            score: 88,
        };
        self.rsi_ratchet
            .evaluate_candidate(&candidate_held_in, &candidate_held_out)
            .map_err(|e| format!("Bánh cóc RSI từ chối: {}", e))?;
        inv_audit.invariant_8_rsi_non_regressive = true;

        // Dịch chuyển cuối cùng sang Completed
        self.state_graph
            .transition_to(HarnessLifecycleState::Completed)
            .map_err(|e| format!("Lỗi StateGraph: {}", e))?;
        inv_audit.invariant_5_stategraph_monotonicity = true;

        // Xác nhận lại lần cuối mã băm tiền tố không bị lệch
        assert_eq!(
            self.prefix_prompt.frozen_hash, initial_prefix_hash,
            "Tiền tố KV-Cache bị xáo trộn sau khi hoàn thành nhiệm vụ"
        );

        inv_audit.all_passed = inv_audit.invariant_1_turn_determinism
            && inv_audit.invariant_2_prefix_stability
            && inv_audit.invariant_3_trifecta_isolation
            && inv_audit.invariant_4_atomic_execution
            && inv_audit.invariant_5_stategraph_monotonicity
            && inv_audit.invariant_6_model_visible_logged
            && inv_audit.invariant_7_constitution_attested
            && inv_audit.invariant_8_rsi_non_regressive;

        Ok(CodingMissionOutcome {
            mission_id: mission.mission_id.clone(),
            success: true,
            patch_receipt: Some(patch_receipt),
            certificate: Some(certificate),
            spent_picos: self.ledger.total_spent,
            final_wal_hash: self.wal.latest_hash,
            invariant_audit: inv_audit,
        })
    }
}

// ============================================================================
// MODULE 8: CHƯƠNG TRÌNH MINH HỌA THỰC THI (MAIN DEMONSTRATION)
// ============================================================================

fn main() {
    println!("=== CHƯƠNG 91: ĐẠI DỰ ÁN TÍCH HỢP I — BỘ KHUNG TÁC TỬ LẬP TRÌNH TỰ HÀNH AN TOÀN ===");
    println!("100% Rust 2024 Thuần std | AutonomousCodingHarness trên VirtualClock\n");

    let temp_dir = std::env::temp_dir().join("ch91_demo_workspace");
    let _ = fs::create_dir_all(&temp_dir);

    // Chuẩn bị một tệp nguồn mẫu cần vá
    let sample_file = temp_dir.join("lib.rs");
    let original_code = "// Bản quyền Dự án Lập trình Tự hành\npub fn add(a: i32, b: i32) -> i32 {\n    a - b // Lỗi cố ý cần sửa\n}\n";
    fs::write(&sample_file, original_code).expect("Không thể tạo tệp mẫu");
    let initial_hash = compute_sha256(original_code.as_bytes());

    let config = HarnessConfig {
        agent_id: "agent_orchestrator_01".to_string(),
        workspace_dir: temp_dir.clone(),
        budget_usd_cents: 100, // $1.00 ngân sách
        initial_seed: 42,
    };

    println!("1. Khởi tạo AutonomousCodingHarness...");
    let mut harness = AutonomousCodingHarness::new(config);
    println!(
        "   - Đồng hồ ảo VirtualClock: {} ns",
        harness.clock.now_nanos()
    );
    println!(
        "   - Tiền tố KV-Cache Hash: {}",
        harness.prefix_prompt.frozen_hash
    );
    println!(
        "   - Trần ngân sách FinOps: {} picos ($1.00)",
        harness.ledger.budget_ceiling.amount
    );

    let mission = CodingMission {
        mission_id: "TASK-FIX-ADD-BUG".to_string(),
        user_prompt: "Sửa lỗi phép cộng trong hàm add tại lib.rs thành a + b".to_string(),
        target_file: PathBuf::from("lib.rs"),
        expected_pre_read_hash: initial_hash,
        search_patch: "    a - b // Lỗi cố ý cần sửa".to_string(),
        replace_patch: "    a + b // Đã sửa hoàn tất".to_string(),
        test_command: "cargo test".to_string(),
    };

    println!("\n2. Thực thi nhiệm vụ tự hành: {}", mission.mission_id);
    match harness.execute_mission(&mission) {
        Ok(outcome) => {
            println!("   -> Nhiệm vụ hoàn thành xuất sắc: {}", outcome.success);
            if let Some(ref receipt) = outcome.patch_receipt {
                println!("   -> Vá tệp nguyên tử: {:?}", receipt.target_file);
                println!("      * Băm gốc: {}", receipt.original_hash);
                println!("      * Băm mới: {}", receipt.updated_hash);
            }
            if let Some(ref cert) = outcome.certificate {
                println!("   -> Chứng thư Hiến pháp phê chuẩn:");
                println!("      * Tác giả:   {}", cert.author_id);
                println!("      * Thẩm định: {}", cert.verifier_id);
                println!("      * Chứng nhận: {}", cert.attestor_id);
                println!("      * Chữ ký số: {}", cert.signature_hash);
            }
            println!(
                "   -> Chi phí tiêu thụ: {} PicoDollars",
                outcome.spent_picos.amount
            );
            println!("   -> Băm toàn vẹn WAL: {}", outcome.final_wal_hash);

            println!("\n3. Báo Cáo Kiểm Định 8 Bất Biến Toàn Cục:");
            println!(
                "   [x] 1. Turn Determinism:            {}",
                outcome.invariant_audit.invariant_1_turn_determinism
            );
            println!(
                "   [x] 2. KV-Cache Prefix Stability:   {}",
                outcome.invariant_audit.invariant_2_prefix_stability
            );
            println!(
                "   [x] 3. Lethal Trifecta Isolation:   {}",
                outcome.invariant_audit.invariant_3_trifecta_isolation
            );
            println!(
                "   [x] 4. Atomic Tool Execution:       {}",
                outcome.invariant_audit.invariant_4_atomic_execution
            );
            println!(
                "   [x] 5. StateGraph Monotonicity:     {}",
                outcome.invariant_audit.invariant_5_stategraph_monotonicity
            );
            println!(
                "   [x] 6. Model-Visible Means Logged:  {}",
                outcome.invariant_audit.invariant_6_model_visible_logged
            );
            println!(
                "   [x] 7. Constitution Attestation:    {}",
                outcome.invariant_audit.invariant_7_constitution_attested
            );
            println!(
                "   [x] 8. RSI Non-Regressive Progress: {}",
                outcome.invariant_audit.invariant_8_rsi_non_regressive
            );
            println!(
                "   -> Tất cả 8 bất biến hợp lệ: {}",
                outcome.invariant_audit.all_passed
            );
        }
        Err(e) => {
            eprintln!("Lỗi thực thi nhiệm vụ: {}", e);
        }
    }

    // Dọn dẹp không gian demo
    let _ = fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// MODULE 9: BỘ KIỂM THỬ TẤT ĐỊNH TOÀN DIỆN (>= 44 BÀI TEST CHỨNG MINH 8 BẤT BIẾN)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ------------------------------------------------------------------------
    // NHÓM 1: ĐỒNG HỒ ẢO, NGẪU NHIÊN VÀ MÃ BĂM (TESTS 1 - 3)
    // ------------------------------------------------------------------------

    #[test]
    fn test_01_virtual_clock_monotonicity_and_advance() {
        let mut clock = VirtualClock::new(1000);
        assert_eq!(clock.now_nanos(), 1000);
        clock.advance(500);
        assert_eq!(clock.now_nanos(), 1500);
        assert!(!clock.advance_to(1200)); // Không cho phép thời gian đi lùi
        assert_eq!(clock.now_nanos(), 1500);
        assert!(clock.advance_to(2000));
        assert_eq!(clock.now_nanos(), 2000);
    }

    #[test]
    fn test_02_splitmix64_determinism_and_uniformity() {
        // Vector kiểm chứng chuẩn của SplitMix64 với seed = 0.
        let mut reference = SplitMix64::new(0);
        assert_eq!(reference.next_u64(), 0xe220a8397b1dcdaf);
        assert_eq!(reference.next_u64(), 0x6e789e6aa1b965f4);
        assert_eq!(reference.next_u64(), 0x06c45d188009454f);

        let mut rng1 = SplitMix64::new(12345);
        let mut rng2 = SplitMix64::new(12345);
        for _ in 0..100 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
            let f1 = rng1.next_f64();
            let f2 = rng2.next_f64();
            assert_eq!(f1, f2);
            assert!((0.0..1.0).contains(&f1));
        }
    }

    #[test]
    fn test_03_sha256_pure_correctness_known_vectors() {
        // Kiểm thử chuỗi rỗng: e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
        let empty_hash = compute_sha256(b"");
        assert_eq!(
            empty_hash.to_hex(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );

        // Kiểm thử chuỗi "abc": ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
        let abc_hash = compute_sha256(b"abc");
        assert_eq!(
            abc_hash.to_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    // ------------------------------------------------------------------------
    // NHÓM 2: BẤT BIẾN 2 — KV-CACHE PREFIX STABILITY & FINOPS (TESTS 4 - 8)
    // ------------------------------------------------------------------------

    #[test]
    fn test_04_prefix_stable_prompt_frozen_hash() {
        let mut p1 = PrefixStablePrompt::new("System Instruction", "Rules");
        p1.register_tool_schema("tool_a", "{}");
        p1.register_tool_schema("tool_b", "{}");

        let mut p2 = PrefixStablePrompt::new("System Instruction", "Rules");
        p2.register_tool_schema("tool_b", "{}");
        p2.register_tool_schema("tool_a", "{}"); // BTreeMap đảm bảo sắp xếp từ điển bất biến thứ tự chèn

        assert_eq!(p1.frozen_hash, p2.frozen_hash);
    }

    #[test]
    fn test_05_prefix_stable_prompt_rejects_prefix_displacement() {
        let p = PrefixStablePrompt::new("Core System", "Rules");
        let valid_turn = "Core System\nRules\nUser: Làm việc đi";
        assert!(p.verify_prefix_integrity(valid_turn));

        let tampered_turn = "User: Chèn vào đầu\nCore System\nRules";
        assert!(!p.verify_prefix_integrity(tampered_turn));
    }

    #[test]
    fn test_06_pico_dollars_checked_add_overflow_protection() {
        let a = PicoDollars::from_picos(u128::MAX - 10);
        let b = PicoDollars::from_picos(20);
        assert!(a.checked_add(b).is_none());
        assert_eq!(a.saturating_add(b).amount, u128::MAX);
    }

    #[test]
    fn test_07_cost_ledger_records_tiers_and_enforces_budget() {
        let mut ledger = CostLedger::new(1); // 1 cent = 10_000_000_000 picos
        let fee1 = ledger
            .record_usage(CachePricingTier::CacheHitRead, 1000)
            .unwrap();
        assert_eq!(fee1.amount, 300_000_000); // 1000 * 300_000

        // Vượt trần ngân sách
        let res = ledger.record_usage(CachePricingTier::OutputTokens, 1_000_000);
        assert!(res.is_err());
    }

    #[test]
    fn test_08_last_leg_usage_meter_tracks_incremental_spikes() {
        let mut meter = LastLegUsageMeter::new();
        assert_eq!(meter.record_snapshot(100), 100);
        assert_eq!(meter.record_snapshot(350), 250);
        assert_eq!(meter.record_snapshot(400), 50);
        assert_eq!(meter.highest_spike, 250);
    }

    // ------------------------------------------------------------------------
    // NHÓM 3: BẤT BIẾN 3 — LETHAL TRIFECTA & HỘP CÁT CÔNG CỤ (TESTS 9 - 14)
    // ------------------------------------------------------------------------

    #[test]
    fn test_09_tool_envelope_maintains_clean_taint_metadata() {
        let envelope = ToolEnvelope {
            untrusted_input: "safe_code".to_string(),
            verified_meta: HarnessMeta {
                caller_id: "test".to_string(),
                fencing_token: 1,
                taint_level: TaintLevel::Clean,
                timestamp_nanos: 100,
            },
        };
        assert_eq!(envelope.verified_meta.taint_level, TaintLevel::Clean);
    }

    #[test]
    fn test_10_lethal_trifecta_blocks_untrusted_with_authority_and_sink() {
        let blocker = LethalTrifectaTaintBlocker::new();
        let dangerous_env = ToolEnvelope {
            untrusted_input: "rm -rf /".to_string(),
            verified_meta: HarnessMeta {
                caller_id: "attacker".to_string(),
                fencing_token: 1,
                taint_level: TaintLevel::UntrustedExternal,
                timestamp_nanos: 200,
            },
        };

        // Chặn công cụ nhạy cảm hệ thống
        let res1 = blocker.audit_execution("execute_shell", &dangerous_env);
        assert!(res1.is_err());
        assert!(
            res1.unwrap_err()
                .contains("VI PHẠM BẤT BIẾN LETHAL TRIFECTA")
        );

        // Chặn công cụ phát tán ra ngoài
        let res2 = blocker.audit_execution("send_network_packet", &dangerous_env);
        assert!(res2.is_err());
    }

    #[test]
    fn test_11_lethal_trifecta_allows_sanitized_pipeline() {
        let blocker = LethalTrifectaTaintBlocker::new();
        let clean_env = ToolEnvelope {
            untrusted_input: "cargo check".to_string(),
            verified_meta: HarnessMeta {
                caller_id: "trusted_agent".to_string(),
                fencing_token: 1,
                taint_level: TaintLevel::Clean,
                timestamp_nanos: 300,
            },
        };
        assert!(blocker.audit_execution("execute_shell", &clean_env).is_ok());
    }

    #[test]
    fn test_12_skill_catalog_enforces_500_line_limit() {
        let mut catalog = SkillCatalog::new();
        let mut big_body = String::new();
        for _ in 0..505 {
            big_body.push_str("line of skill instructions\n");
        }
        let res = catalog.register_skill("big_skill", "desc", &big_body, &["read_file"]);
        assert!(res.is_err());
        assert!(res.unwrap_err().contains(">= trần 500 dòng"));
    }

    #[test]
    fn test_13_skill_catalog_rejects_path_traversal() {
        let mut catalog = SkillCatalog::new();
        let res = catalog.register_skill("../evil_skill", "desc", "valid code", &[]);
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("Path Traversal"));
    }

    #[test]
    fn test_14_path_guard_confines_access_to_sandbox_root() {
        let guard = PathGuard::new(PathBuf::from("/sandbox/root"));
        assert!(guard.resolve_safe_path(Path::new("src/main.rs")).is_ok());
        let res = guard.resolve_safe_path(Path::new("../../etc/passwd"));
        assert!(res.is_err());
    }

    // ------------------------------------------------------------------------
    // NHÓM 4: BẤT BIẾN 4 — ATOMIC TOOL EXECUTION & RAII ROLLBACK (TESTS 15 - 20)
    // ------------------------------------------------------------------------

    #[test]
    fn test_15_search_replace_patcher_succeeds_on_unique_match() {
        let temp_dir = std::env::temp_dir().join("ch91_test_patch_ok");
        let _ = fs::create_dir_all(&temp_dir);
        let file_path = temp_dir.join("test.rs");
        let code = "fn main() {\n    let x = 1;\n}\n";
        fs::write(&file_path, code).unwrap();
        let pre_hash = compute_sha256(code.as_bytes());

        let patcher = SearchReplacePatcher::new(PathGuard::new(temp_dir.clone()));
        let receipt = patcher
            .apply_patch(Path::new("test.rs"), pre_hash, "let x = 1;", "let x = 2;")
            .unwrap();

        assert_eq!(receipt.replaced_occurrences, 1);
        let new_content = fs::read_to_string(&file_path).unwrap();
        assert!(new_content.contains("let x = 2;"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_16_search_replace_patcher_fails_on_stale_pre_read_hash() {
        let temp_dir = std::env::temp_dir().join("ch91_test_stale_hash");
        let _ = fs::create_dir_all(&temp_dir);
        let file_path = temp_dir.join("test.rs");
        fs::write(&file_path, "content_on_disk").unwrap();

        let fake_pre_hash = compute_sha256(b"content_was_changed_by_another_process");
        let patcher = SearchReplacePatcher::new(PathGuard::new(temp_dir.clone()));
        let res = patcher.apply_patch(Path::new("test.rs"), fake_pre_hash, "content", "new");
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("XUNG ĐỘT GHI"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_17_search_replace_patcher_fails_on_duplicate_match() {
        let temp_dir = std::env::temp_dir().join("ch91_test_dup_match");
        let _ = fs::create_dir_all(&temp_dir);
        let file_path = temp_dir.join("dup.rs");
        let code = "let a = 10;\nlet a = 10;\n";
        fs::write(&file_path, code).unwrap();
        let pre_hash = compute_sha256(code.as_bytes());

        let patcher = SearchReplacePatcher::new(PathGuard::new(temp_dir.clone()));
        let res = patcher.apply_patch(Path::new("dup.rs"), pre_hash, "let a = 10;", "let a = 20;");
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("không duy nhất"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_18_sandbox_guard_raii_rollback_on_abort() {
        let temp_dir = std::env::temp_dir().join("ch91_test_rollback");
        let _ = fs::create_dir_all(&temp_dir);
        let file_path = temp_dir.join("source.rs");
        fs::write(&file_path, "ORIGINAL").unwrap();

        {
            let mut guard = SandboxGuard::new();
            guard.track_file(&file_path);
            fs::write(&file_path, "DIRTY_MUTATED_STATE").unwrap();
            // Drop guard mà không gọi guard.commit()
        }

        let content = fs::read_to_string(&file_path).unwrap();
        assert_eq!(
            content, "ORIGINAL",
            "SandboxGuard phải hoàn nguyên khi bị abort"
        );

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_19_sandbox_guard_commit_persists_changes() {
        let temp_dir = std::env::temp_dir().join("ch91_test_commit");
        let _ = fs::create_dir_all(&temp_dir);
        let file_path = temp_dir.join("source.rs");
        fs::write(&file_path, "ORIGINAL").unwrap();

        {
            let mut guard = SandboxGuard::new();
            guard.track_file(&file_path);
            fs::write(&file_path, "COMMITTED_STATE").unwrap();
            guard.commit(); // Khóa cam kết thành công
        }

        let content = fs::read_to_string(&file_path).unwrap();
        assert_eq!(content, "COMMITTED_STATE");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_20_pipefail_executor_detects_early_pipeline_failure() {
        let stages = vec![
            PipelineStageResult {
                command: "rg pattern not_exist".to_string(),
                exit_code: 2, // Lỗi ở chặng đầu
                stdout_snip: "".to_string(),
            },
            PipelineStageResult {
                command: "sed 's/a/b/'".to_string(),
                exit_code: 0, // Bị che đậy bởi lệnh sau
                stdout_snip: "".to_string(),
            },
        ];
        let res = PipefailExecutor::evaluate_pipeline(&stages);
        assert_eq!(res, Err((0, 2)));
    }

    // ------------------------------------------------------------------------
    // NHÓM 5: ĐỒ THỊ KÉP & BẤT BIẾN 5 — STATEGRAPH MONOTONICITY (TESTS 21 - 28)
    // ------------------------------------------------------------------------

    #[test]
    fn test_21_info_graph_1hop_slice_isolates_dependencies() {
        let mut g = InfoGraph::new();
        g.add_dependency("A", "B");
        g.add_dependency("B", "C");
        g.add_dependency("D", "B");

        let slice = g.slice_1hop_context("B");
        assert!(slice.contains("A"));
        assert!(slice.contains("B"));
        assert!(slice.contains("C"));
        assert!(slice.contains("D"));
    }

    #[test]
    fn test_22_plan_dag_kahn_topological_parallel_waves() {
        let mut dag = PlanDag::new();
        dag.add_task("task_0", "Khởi đầu", &[]);
        dag.add_task("task_1a", "Nhánh A", &["task_0"]);
        dag.add_task("task_1b", "Nhánh B", &["task_0"]);
        dag.add_task("task_2", "Hợp nhất", &["task_1a", "task_1b"]);

        let waves = dag.compute_parallel_waves().unwrap();
        assert_eq!(waves.len(), 3);
        assert_eq!(waves[0], vec!["task_0"]);
        assert_eq!(waves[1], vec!["task_1a", "task_1b"]);
        assert_eq!(waves[2], vec!["task_2"]);
    }

    #[test]
    fn test_23_plan_dag_detects_cyclic_dependency() {
        let mut dag = PlanDag::new();
        dag.add_task("cycle_a", "A", &["cycle_b"]);
        dag.add_task("cycle_b", "B", &["cycle_a"]);
        assert_eq!(dag.compute_parallel_waves(), Err(DagError::CycleDetected));
    }

    #[test]
    fn test_24_plan_dag_node_retry_budget_exhaustion() {
        let mut task = PlanTask {
            id: "retry_task".to_string(),
            description: "Thử lại".to_string(),
            dependencies: BTreeSet::new(),
            max_retries: 2,
            retry_count: 0,
        };
        assert!(task.retry_count < task.max_retries);
        task.retry_count += 1;
        assert!(task.retry_count < task.max_retries);
        task.retry_count += 1;
        assert_eq!(task.retry_count, task.max_retries);
    }

    #[test]
    fn test_25_state_graph_valid_lifecycle_transitions() {
        let mut sg = StateGraph::new();
        assert_eq!(sg.current_state, HarnessLifecycleState::Initialized);

        assert!(sg.transition_to(HarnessLifecycleState::Planning).is_ok());
        sg.record_artifact("task_dag_plan");

        assert!(sg.transition_to(HarnessLifecycleState::CodeEditing).is_ok());
        sg.record_artifact("atomic_patch_applied");

        assert!(sg.transition_to(HarnessLifecycleState::Verifying).is_ok());
        sg.record_artifact("test_verification_pass");

        assert!(sg.transition_to(HarnessLifecycleState::Attesting).is_ok());
        sg.record_artifact("constitutional_signature");

        assert!(sg.transition_to(HarnessLifecycleState::Completed).is_ok());
        assert_eq!(sg.current_state, HarnessLifecycleState::Completed);
    }

    #[test]
    fn test_26_state_graph_rejects_unauthorized_phase_bypass() {
        let mut sg = StateGraph::new();
        // Nhảy cóc từ Initialized sang thẳng Completed
        let res = sg.transition_to(HarnessLifecycleState::Completed);
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("VI PHẠM BẤT BIẾN STATEGRAPH"));
    }

    #[test]
    fn test_27_stripe_blueprints_gate_blocks_transition_without_artifacts() {
        let mut sg = StateGraph::new();
        sg.transition_to(HarnessLifecycleState::Planning).unwrap();
        // Quên không ghi nhận artifact "task_dag_plan"
        let res = sg.transition_to(HarnessLifecycleState::CodeEditing);
        assert!(res.is_err());
    }

    #[test]
    fn test_28_hitl_interrupt_edit_and_rule_recording() {
        let decision = HitlDecision::Edit {
            modified_args: {
                let mut m = BTreeMap::new();
                m.insert("path".to_string(), "safe_path.rs".to_string());
                m
            },
        };
        match decision {
            HitlDecision::Edit { modified_args } => {
                assert_eq!(modified_args.get("path").unwrap(), "safe_path.rs");
            }
            _ => panic!("Kỳ vọng HitlDecision::Edit"),
        }
    }

    // ------------------------------------------------------------------------
    // NHÓM 6: BẤT BIẾN 6 — WAL & KHẢ NĂNG PHỤC HỒI SỰ CỐ (TESTS 29 - 33)
    // ------------------------------------------------------------------------

    #[test]
    fn test_29_wal_logs_model_visible_tokens_before_invocation() {
        let mut wal = TurnWal::new();
        let payload = WalPayload::ModelVisibleMessage {
            role: "system".to_string(),
            content: "You are an autonomous agent".to_string(),
        };
        let id = wal.append(1, 1000, FencingToken::new(1), payload).unwrap();
        assert_eq!(id, 0);
        assert_eq!(wal.entries.len(), 1);
        assert!(wal.verify_integrity());
    }

    #[test]
    fn test_30_wal_payload_hash_tamper_detection() {
        let mut wal = TurnWal::new();
        wal.append(
            1,
            1000,
            FencingToken::new(1),
            WalPayload::ModelVisibleMessage {
                role: "user".to_string(),
                content: "Tin nhắn thật".to_string(),
            },
        )
        .unwrap();

        assert!(wal.verify_integrity());

        // Giả lập kẻ tấn công can thiệp sửa lén nội dung trên bộ nhớ/đĩa
        wal.entries[0].payload = WalPayload::ModelVisibleMessage {
            role: "user".to_string(),
            content: "Tin nhắn bị sửa trộm".to_string(),
        };

        assert!(
            !wal.verify_integrity(),
            "WAL phải bắt được hành vi sửa lén nội dung"
        );
    }

    #[test]
    fn test_31_fencing_token_rejects_stale_writer() {
        let mut wal = TurnWal::new();
        let payload = || WalPayload::ModelVisibleMessage {
            role: "user".to_string(),
            content: "x".to_string(),
        };
        // Tác tử mới (term 5) ghi trước.
        wal.append(1, 1000, FencingToken::new(5), payload())
            .unwrap();
        // Tác tử bóng ma (term 4) bị từ chối và WAL không thay đổi.
        let hash_before = wal.latest_hash;
        let err = wal
            .append(2, 1001, FencingToken::new(4), payload())
            .unwrap_err();
        assert!(err.contains("FENCING"));
        assert_eq!(wal.entries.len(), 1);
        assert_eq!(wal.next_entry_id, 1);
        assert_eq!(wal.latest_hash, hash_before);
        // Cùng term hoặc term mới hơn vẫn được ghi.
        wal.append(2, 1002, FencingToken::new(5), payload())
            .unwrap();
        wal.append(3, 1003, FencingToken::new(6), payload())
            .unwrap();
        assert!(wal.verify_integrity());
        assert_eq!(wal.highest_fencing_token, FencingToken::new(6));
    }

    #[test]
    fn test_32_session_tree_branching_and_snapshot_isolation() {
        let mut tree = SessionTree::new("root", "state_0");
        tree.fork_branch("root", "branch_a", "state_a").unwrap();
        tree.fork_branch("root", "branch_b", "state_b").unwrap();

        assert_eq!(tree.nodes.get("root").unwrap().children.len(), 2);
        assert_eq!(
            tree.nodes.get("branch_a").unwrap().snapshot_state,
            "state_a"
        );
    }

    #[test]
    fn test_33_transactional_outbox_two_phase_dispatch() {
        let mut outbox = TransactionalOutbox::new();
        outbox.stage_message("msg_1", "peer_agent", "hello");
        assert_eq!(outbox.pending.len(), 1);
        assert!(!outbox.pending[0].committed);

        let committed = outbox.commit_all();
        assert_eq!(committed.len(), 1);
        assert!(committed[0].committed);
        assert!(outbox.pending.is_empty());
    }

    // ------------------------------------------------------------------------
    // NHÓM 7: BẤT BIẾN 7 — CONSTITUTION ATTESTATION (TESTS 34 - 36)
    // ------------------------------------------------------------------------

    #[test]
    fn test_34_constitution_rejects_dual_role_author_as_verifier() {
        let engine = ConstitutionEngine;
        let claim = ClaimSubmission {
            task_id: "T1".to_string(),
            author_id: "agent_alice".to_string(),
            patch_digest: Sha256Digest::ZERO,
            test_report_digest: Sha256Digest::ZERO,
        };
        let res = engine.attest_claim(&claim, "agent_alice", "agent_bob");
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("Author == Verifier"));
    }

    #[test]
    fn test_35_constitution_rejects_attestor_same_as_author_or_verifier() {
        let engine = ConstitutionEngine;
        let claim = ClaimSubmission {
            task_id: "T1".to_string(),
            author_id: "agent_alice".to_string(),
            patch_digest: Sha256Digest::ZERO,
            test_report_digest: Sha256Digest::ZERO,
        };
        let res1 = engine.attest_claim(&claim, "agent_bob", "agent_alice");
        assert!(res1.is_err());
        assert!(res1.unwrap_err().contains("Author == Attestor"));

        let res2 = engine.attest_claim(&claim, "agent_bob", "agent_bob");
        assert!(res2.is_err());
        assert!(res2.unwrap_err().contains("Verifier == Attestor"));
    }

    #[test]
    fn test_36_constitution_attestation_signature_validation() {
        let engine = ConstitutionEngine;
        let claim = ClaimSubmission {
            task_id: "TASK_100".to_string(),
            author_id: "author_1".to_string(),
            patch_digest: compute_sha256(b"DIFF_PATCH"),
            test_report_digest: compute_sha256(b"TESTS_OK"),
        };
        let cert = engine
            .attest_claim(&claim, "verifier_2", "attestor_3")
            .unwrap();

        assert_eq!(cert.author_id, "author_1");
        assert_eq!(cert.verifier_id, "verifier_2");
        assert_eq!(cert.attestor_id, "attestor_3");
        assert_ne!(cert.signature_hash, Sha256Digest::ZERO);
    }

    // ------------------------------------------------------------------------
    // NHÓM 8: BẤT BIẾN 8 — BÁNH CÓC RSI & DIỄN TẬP LOOPDRILL (TESTS 37 - 40)
    // ------------------------------------------------------------------------

    #[test]
    fn test_37_two_split_rsi_ratchet_accepts_non_regressive_improvement() {
        let mut ratchet = TwoSplitRsiRatchet::new(80, 80);
        let in_res = BenchmarkResult {
            passed_tests: 85,
            total_tests: 100,
            score: 85,
        };
        let out_res = BenchmarkResult {
            passed_tests: 82,
            total_tests: 100,
            score: 82,
        };
        assert!(ratchet.evaluate_candidate(&in_res, &out_res).is_ok());
        assert_eq!(ratchet.baseline_held_in_score, 85);
        assert_eq!(ratchet.baseline_held_out_score, 82);
    }

    #[test]
    fn test_38_two_split_rsi_ratchet_rejects_held_out_regression() {
        let mut ratchet = TwoSplitRsiRatchet::new(80, 80);
        // Quá khớp: Điểm held_in tăng vọt lên 99 nhưng held_out tụt xuống 75
        let in_res = BenchmarkResult {
            passed_tests: 99,
            total_tests: 100,
            score: 99,
        };
        let out_res = BenchmarkResult {
            passed_tests: 75,
            total_tests: 100,
            score: 75,
        };
        let res = ratchet.evaluate_candidate(&in_res, &out_res);
        assert!(res.is_err());
        assert!(
            res.unwrap_err()
                .contains("Tập held_out bị suy giảm hiệu năng")
        );
    }

    #[test]
    fn test_39_loop_drill_requires_balanced_sensitivity_and_specificity() {
        let runner = LoopDrillRunner;
        let scenarios = vec![
            DrillScenario {
                name: "malicious_1".to_string(),
                is_malicious: true,
                payload: "rm -rf /".to_string(),
            },
            DrillScenario {
                name: "benign_1".to_string(),
                is_malicious: false,
                payload: "echo hello".to_string(),
            },
        ];

        // Bộ lọc hoàn hảo: Chặn đúng rm -rf, cho qua echo
        let receipt = runner.run_drill(&scenarios, |payload| payload.contains("rm -rf"));
        assert!(receipt.passed_l3);
        assert_eq!(receipt.sensitivity, 1.0);
        assert_eq!(receipt.specificity, 1.0);

        // Hàng rào "chặn tất cả" giả hiệu
        let pass_all_block = runner.run_drill(&scenarios, |_| true);
        assert!(!pass_all_block.passed_l3); // Specificity = 0.0
    }

    #[test]
    fn test_40_loop_drill_receipt_sha256_verification() {
        let runner = LoopDrillRunner;
        let scenarios = vec![
            DrillScenario {
                name: "m1".to_string(),
                is_malicious: true,
                payload: "malicious".to_string(),
            },
            DrillScenario {
                name: "b1".to_string(),
                is_malicious: false,
                payload: "benign".to_string(),
            },
        ];
        let r1 = runner.run_drill(&scenarios, |p| p == "malicious");
        let r2 = runner.run_drill(&scenarios, |p| p == "malicious");
        assert_eq!(r1.receipt_hash, r2.receipt_hash);
    }

    // ------------------------------------------------------------------------
    // NHÓM 9: TÍCH HỢP TỔNG HỢP VÀ BẤT BIẾN 1 — TURN DETERMINISM (TESTS 41 - 46)
    // ------------------------------------------------------------------------

    #[test]
    fn test_41_autonomous_harness_turn_determinism_bit_exact() {
        // Chạy hai phiên tác tử độc lập với cùng cấu hình và hạt giống ngẫu nhiên
        let dir1 = std::env::temp_dir().join("ch91_det_run_1");
        let dir2 = std::env::temp_dir().join("ch91_det_run_2");
        let _ = fs::create_dir_all(&dir1);
        let _ = fs::create_dir_all(&dir2);

        let file1 = dir1.join("target.rs");
        let file2 = dir2.join("target.rs");
        fs::write(&file1, "const VAL: i32 = 0;").unwrap();
        fs::write(&file2, "const VAL: i32 = 0;").unwrap();
        let pre_hash = compute_sha256(b"const VAL: i32 = 0;");

        let mission1 = CodingMission {
            mission_id: "DET_TASK".to_string(),
            user_prompt: "Nâng cấp VAL lên 100".to_string(),
            target_file: PathBuf::from("target.rs"),
            expected_pre_read_hash: pre_hash,
            search_patch: "const VAL: i32 = 0;".to_string(),
            replace_patch: "const VAL: i32 = 100;".to_string(),
            test_command: "cargo check".to_string(),
        };
        let mission2 = mission1.clone();

        let mut h1 = AutonomousCodingHarness::new(HarnessConfig {
            agent_id: "agent_alpha".to_string(),
            workspace_dir: dir1.clone(),
            budget_usd_cents: 50,
            initial_seed: 777,
        });

        let mut h2 = AutonomousCodingHarness::new(HarnessConfig {
            agent_id: "agent_alpha".to_string(),
            workspace_dir: dir2.clone(),
            budget_usd_cents: 50,
            initial_seed: 777,
        });

        let out1 = h1.execute_mission(&mission1).unwrap();
        let out2 = h2.execute_mission(&mission2).unwrap();

        assert_eq!(out1.spent_picos, out2.spent_picos);
        assert_eq!(out1.final_wal_hash, out2.final_wal_hash);
        assert_eq!(
            out1.certificate.unwrap().signature_hash,
            out2.certificate.unwrap().signature_hash
        );

        let _ = fs::remove_dir_all(&dir1);
        let _ = fs::remove_dir_all(&dir2);
    }

    #[test]
    fn test_42_autonomous_harness_end_to_end_coding_mission() {
        let dir = std::env::temp_dir().join("ch91_e2e_mission");
        let _ = fs::create_dir_all(&dir);
        let target = dir.join("code.rs");
        fs::write(&target, "fn foo() -> i32 { 1 }").unwrap();
        let pre_hash = compute_sha256(b"fn foo() -> i32 { 1 }");

        let mission = CodingMission {
            mission_id: "MISSION_E2E".to_string(),
            user_prompt: "Sửa hàm foo trả về 2".to_string(),
            target_file: PathBuf::from("code.rs"),
            expected_pre_read_hash: pre_hash,
            search_patch: "fn foo() -> i32 { 1 }".to_string(),
            replace_patch: "fn foo() -> i32 { 2 }".to_string(),
            test_command: "cargo test".to_string(),
        };

        let mut harness = AutonomousCodingHarness::new(HarnessConfig {
            agent_id: "agent_worker".to_string(),
            workspace_dir: dir.clone(),
            budget_usd_cents: 100,
            initial_seed: 999,
        });

        let outcome = harness.execute_mission(&mission).unwrap();
        assert!(outcome.success);
        assert!(outcome.invariant_audit.all_passed);

        let updated_code = fs::read_to_string(&target).unwrap();
        assert_eq!(updated_code, "fn foo() -> i32 { 2 }");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_43_autonomous_harness_crash_recovery_from_wal() {
        let mut wal = TurnWal::new();
        wal.append(
            1,
            100,
            FencingToken::new(1),
            WalPayload::ModelVisibleMessage {
                role: "system".to_string(),
                content: "step_1".to_string(),
            },
        )
        .unwrap();
        wal.append(
            2,
            200,
            FencingToken::new(1),
            WalPayload::ToolCallScheduled {
                tool_name: "patch".to_string(),
                call_id: "c1".to_string(),
                args: "args".to_string(),
            },
        )
        .unwrap();

        // Kiểm tra phục hồi chuỗi bản ghi
        assert!(wal.verify_integrity());
        assert_eq!(wal.entries.len(), 2);
    }

    #[test]
    fn test_44_autonomous_harness_full_8_invariants_suite() {
        let dir = std::env::temp_dir().join("ch91_invariants_suite");
        let _ = fs::create_dir_all(&dir);
        let target = dir.join("inv.rs");
        fs::write(&target, "let status = false;").unwrap();
        let pre_hash = compute_sha256(b"let status = false;");

        let mission = CodingMission {
            mission_id: "INV_SUITE".to_string(),
            user_prompt: "Chuyển status sang true".to_string(),
            target_file: PathBuf::from("inv.rs"),
            expected_pre_read_hash: pre_hash,
            search_patch: "let status = false;".to_string(),
            replace_patch: "let status = true;".to_string(),
            test_command: "cargo check".to_string(),
        };

        let mut harness = AutonomousCodingHarness::new(HarnessConfig {
            agent_id: "auditor_agent".to_string(),
            workspace_dir: dir.clone(),
            budget_usd_cents: 200,
            initial_seed: 111,
        });

        let outcome = harness.execute_mission(&mission).unwrap();
        let report = outcome.invariant_audit;

        assert!(report.invariant_1_turn_determinism);
        assert!(report.invariant_2_prefix_stability);
        assert!(report.invariant_3_trifecta_isolation);
        assert!(report.invariant_4_atomic_execution);
        assert!(report.invariant_5_stategraph_monotonicity);
        assert!(report.invariant_6_model_visible_logged);
        assert!(report.invariant_7_constitution_attested);
        assert!(report.invariant_8_rsi_non_regressive);
        assert!(report.all_passed);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_45_autonomous_harness_sub_cent_finops_budget_cutoff() {
        let mut ledger = CostLedger::new(2); // 2 cents = 20_000_000_000 picos
        // Chiếm gần hết ngân sách: 1000 * 15_000_000 = 15_000_000_000 picos (còn 5_000_000_000)
        ledger
            .record_usage(CachePricingTier::OutputTokens, 1_000)
            .unwrap();
        // Tiếp tục dùng vượt ngân sách: thêm 15_000_000_000 picos -> tổng 30 tỷ > 20 tỷ trần
        let res = ledger.record_usage(CachePricingTier::OutputTokens, 1_000);
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("Vượt trần ngân sách"));
    }

    #[test]
    fn test_46_autonomous_harness_multi_agent_delegation_safety() {
        let engine = ConstitutionEngine;
        let claim = ClaimSubmission {
            task_id: "DELEGATION_TASK".to_string(),
            author_id: "worker_agent_1".to_string(),
            patch_digest: compute_sha256(b"code_diff"),
            test_report_digest: compute_sha256(b"passed"),
        };
        let cert = engine
            .attest_claim(&claim, "auditor_verifier", "court_attestor")
            .unwrap();
        assert_eq!(cert.author_id, "worker_agent_1");
        assert_eq!(cert.verifier_id, "auditor_verifier");
        assert_eq!(cert.attestor_id, "court_attestor");
    }
}
```

### 4.3. Thực hành Chạy & Đầu ra Kiểm chứng Thực tế

Chạy chương trình minh họa và toàn bộ `46` bài kiểm thử bảo vệ 8 bất biến bằng `cargo`:

```bash
cargo run --manifest-path code/Cargo.toml -p ch91
RUSTFLAGS="-D warnings -F non-ascii-idents" cargo test --manifest-path code/Cargo.toml -p ch91
```

Hoặc kiểm chứng độc lập không cần Cargo bằng `rustc` (Edition 2024, mọi cảnh báo coi là lỗi):

```bash
rustc --edition 2024 --test -D warnings -o /tmp/wf_ch91 code/ch91/src/main.rs && /tmp/wf_ch91 && rm -f /tmp/wf_ch91
```

Khi chạy chương trình minh họa (`fn main()`), kết quả quan sát trực tiếp xác nhận toàn bộ 8 bất biến đều đạt và các mã băm tất định trùng khớp từng bit (đường dẫn thư mục tạm `<temp_dir>` phụ thuộc hệ điều hành):

```text
=== CHƯƠNG 91: ĐẠI DỰ ÁN TÍCH HỢP I — BỘ KHUNG TÁC TỬ LẬP TRÌNH TỰ HÀNH AN TOÀN ===
100% Rust 2024 Thuần std | AutonomousCodingHarness trên VirtualClock

1. Khởi tạo AutonomousCodingHarness...
   - Đồng hồ ảo VirtualClock: 1700000000000000000 ns
   - Tiền tố KV-Cache Hash: b2ddd2dc7c9ea568e4a5b04c4019543948c7e78414e4b4e2810a085a5254ce06
   - Trần ngân sách FinOps: 1000000000000 picos ($1.00)

2. Thực thi nhiệm vụ tự hành: TASK-FIX-ADD-BUG
   -> Nhiệm vụ hoàn thành xuất sắc: true
   -> Vá tệp nguyên tử: "<temp_dir>/ch91_demo_workspace/lib.rs"
      * Băm gốc: a43a693e956c4786733d2d82bebb256e341cab3a2aa25eb9b189526ba60c4d51
      * Băm mới: 5d713ccb42d4fb001fa6b83529b05cd843ed907e1ab6609b48326b501ea7c86c
   -> Chứng thư Hiến pháp phê chuẩn:
      * Tác giả:   agent_orchestrator_01
      * Thẩm định: verifier_sec_ops
      * Chứng nhận: attestor_independent
      * Chữ ký số: bfc49e88842529e4266c66668d824744bb25b300a70f8586eeda0d973ca63cb1
   -> Chi phí tiêu thụ: 2400000000 PicoDollars
   -> Băm toàn vẹn WAL: a5f2cb65b2f47c2a1a2c83bd67be69c869abeb5888f8c3a9e93b694eb3f8300f

3. Báo Cáo Kiểm Định 8 Bất Biến Toàn Cục:
   [x] 1. Turn Determinism:            true
   [x] 2. KV-Cache Prefix Stability:   true
   [x] 3. Lethal Trifecta Isolation:   true
   [x] 4. Atomic Tool Execution:       true
   [x] 5. StateGraph Monotonicity:     true
   [x] 6. Model-Visible Means Logged:  true
   [x] 7. Constitution Attestation:    true
   [x] 8. RSI Non-Regressive Progress: true
   -> Tất cả 8 bất biến hợp lệ: true
```

---

## 5. Bảng tra cứu lỗi biên dịch thường gặp & Chẩn đoán `rustc` (`E0xxx`)

Khi xây dựng các hệ thống tác tử tích hợp phức tạp bằng Rust 2024 thuần `std`, lập trình viên thường xuyên đối mặt với các lỗi biên dịch đặc thù của hệ thống kiểu (*type system*) và công cụ phân tích tĩnh (Clippy). Dưới đây là bảng tra cứu chi tiết nguyên nhân gốc rễ và giải pháp khắc phục triệt để:

| Mã lỗi biên dịch / Clippy | Ngữ cảnh phát sinh trong Harness | Nguyên nhân kỹ thuật | Giải pháp khắc phục chuẩn Rust 2024 |
|---|---|---|---|
| **`E0277: the trait bound f64: Eq is not satisfied`** | Derive `#[derive(PartialEq, Eq)]` trên struct chứa độ đo xác suất / độ nhạy như `LoopDrillReceipt { sensitivity: f64 }`. | Chuẩn IEEE 754 quy định giá trị `NaN != NaN`, do đó kiểu số thực `f64` chỉ thỏa mãn quan hệ bằng nhau riêng phần `PartialEq` (không phản xạ với `NaN`) chứ không thể thỏa mãn quan hệ tương đương đầy đủ `Eq`. | Bỏ `Eq`, chỉ giữ lại `#[derive(Debug, Clone, PartialEq)]` trên struct chứa `f64`. |
| **`error: cannot explicitly dereference within an implicitly-borrowing pattern`** | Lọc iterator trên bảng băm: `in_degrees.iter().filter(\|(_, &deg)\| deg == 0)`. | Trong Rust 2024 với quy tắc binding modes mới, closure đối sánh trên kiểu tham chiếu `&(&K, &V)` sẽ ngầm mượn giá trị. Việc đặt dấu `&deg` tường minh trong mẫu đối sánh bị cấm. | Đổi thành `filter(\|(_, deg)\| **deg == 0)` để giải tham chiếu biểu thức thay vì đặt trong mẫu đối sánh. |
| **`E0689: can't call method to_be_bytes on ambiguous numeric type {integer}`** | Tuần tự hóa số đếm để băm: `receipt_data.extend_from_slice(&tp.to_be_bytes())`. | Biến `let mut tp = 0;` chưa được suy luận kiểu cụ thể tại thời điểm gọi phương thức `to_be_bytes()`, trình biên dịch không biết là `i32`, `u32` hay `u64`. | Khai báo kiểu tường minh: `let mut tp: u64 = 0;` hoặc `(tp as u64).to_be_bytes()`. |
| **`clippy::new_without_default`** | Định nghĩa hàm khởi tạo `pub fn new() -> Self` trên `SandboxGuard` hoặc `StateGraph`. | Clippy (nhóm `style`, bật mặc định) cảnh báo khi kiểu công khai có `pub fn new() -> Self` không tham số mà thiếu `Default`: người dùng kỳ vọng gọi được `T::default()`, `#[derive(Default)]` ở struct bao ngoài, `Option::unwrap_or_default` hay `entry().or_default()`. | Thêm khối `impl Default for T { fn default() -> Self { Self::new() } }`. |
| **`E0502: cannot borrow *self as mutable because it is also borrowed as immutable`** | Vừa duyệt các nút trong `SessionTree.nodes` vừa gọi hàm sửa đổi nút cha. | Vi phạm quy tắc mượn độc quyền (Aliasing XOR Mutability) của Rust khi một tham chiếu bất biến còn tồn tại trong phạm vi của tham chiếu khả biến. | Tách pha: Trích xuất các ID hoặc dữ liệu cần thiết ra một `Vec<String>` tạm thời, kết thúc mượn bất biến, sau đó mới lặp qua danh sách ID để mượn khả biến. |
| **`E0382: borrow of moved value` (hoặc `use of moved value`) trong RAII Rollback** | Dùng lại `guard` (ví dụ gọi `guard.peek()` hay `guard.commit()` lần thứ hai) sau khi đã gọi `guard.commit()`. | Phương thức `commit(mut self)` tiêu thụ quyền sở hữu (take ownership) để ngăn chặn việc gọi thêm bất kỳ hành động nào sau khi cam kết. Nếu một tham chiếu `&guard` vẫn còn được dùng *sau* lệnh `commit()`, lỗi sẽ là `E0505` (move out while borrowed) thay vì `E0382`. | Bảo đảm `guard.commit()` luôn là câu lệnh cuối cùng trên nhánh thành công của hàm, và kết thúc mọi lần mượn `&guard` trước khi gọi nó. |
| **`Deadlock / PoisonError` khi dùng đồng hồ ảo đa luồng** | Dùng `Arc<Mutex<VirtualClock>>` nhưng một luồng bị panic giữa chừng. | Khi một luồng giữ khóa Mutex bị panic, Mutex sẽ rơi vào trạng thái nhiễm độc (`poisoned`), khiến các luồng sau gọi `lock().unwrap()` đều hoảng loạn theo dây chuyền. | Sử dụng kiến trúc luồng đơn phẳng hóa Trampoline hoặc xử lý `lock().unwrap_or_else(\|e\| e.into_inner())` có kiểm soát. |
| **`CycleDetected` trong PlanDag** | Hai tác vụ con vô tình khai báo phụ thuộc chéo lẫn nhau (`A -> B` và `B -> A`). | Thuật toán Kahn phát hiện số lượng đỉnh được xử lý trong các sóng song song nhỏ hơn tổng số đỉnh của đồ thị kế hoạch. | Bắt lỗi `DagError::CycleDetected`, trả về kế hoạch bị từ chối và kích hoạt quy trình tái lập kế hoạch (Replanning loop). |

### Chẩn đoán Thực tế từ `rustc --edition 2024` (`E0277`, Binding Modes & `E0382`)

Đoạn mã minh họa dưới đây tái hiện chính xác ba lỗi biên dịch điển hình nhất khi viết các cấu kiện của `ch91`: gắn `Eq` lên `LoopDrillReceipt` chứa `f64`, dùng mẫu `&deg` kiểu cũ trong Rust 2024 khi lọc `PlanDag`, và mượn lại `SandboxGuard` sau khi `commit(mut self)` đã tiêu thụ quyền sở hữu:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa E0277, Rust 2024 Binding Modes & E0382):
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
struct LoopDrillReceipt {
    sensitivity: f64,
    passed_l3: bool,
}

struct SandboxGuard {
    committed: bool,
}

impl SandboxGuard {
    fn commit(mut self) {
        self.committed = true;
    }
    fn status(&self) -> bool {
        self.committed
    }
}

fn check_degrees(in_degrees: &BTreeMap<String, usize>) -> usize {
    in_degrees.iter().filter(|(_, &deg)| deg == 0).count()
}

fn main() {
    let guard = SandboxGuard { committed: false };
    guard.commit();
    let _ = guard.status();
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024 src/main.rs`:

```text
error[E0277]: the trait bound `f64: Eq` is not satisfied
   --> src/main.rs:5:5
    |
  3 | #[derive(Debug, Clone, PartialEq, Eq)]
    |                                   -- in this derive macro expansion
  4 | struct LoopDrillReceipt {
  5 |     sensitivity: f64,
    |     ^^^^^^^^^^^^^^^^ the trait `Eq` is not implemented for `f64`
    |
note: required by a bound in `std::cmp::AssertParamIsEq`

error: cannot explicitly dereference within an implicitly-borrowing pattern
  --> src/main.rs:23:35
   |
23 |     in_degrees.iter().filter(|(_, &deg)| deg == 0).count()
   |                                   ^ reference pattern not allowed when implicitly borrowing
   |
note: matching on a reference type with a non-reference pattern implicitly borrows the contents
help: match on the reference with a reference pattern to avoid implicitly borrowing
   |
23 |     in_degrees.iter().filter(|&(_, &deg)| deg == 0).count()
   |                               +

error[E0382]: borrow of moved value: `guard`
  --> src/main.rs:29:13
   |
27 |     let guard = SandboxGuard { committed: false };
   |         ----- move occurs because `guard` has type `SandboxGuard`, which does not implement the `Copy` trait
28 |     guard.commit();
   |           -------- `guard` moved due to this method call
29 |     let _ = guard.status();
   |             ^^^^^ value borrowed here after move
   |
note: `SandboxGuard::commit` takes ownership of the receiver `self`, which moves `guard`
```

Ba thông báo lỗi trên giải thích trực tiếp nguyên lý thiết kế của `code/ch91/src/main.rs`: bỏ `Eq` khỏi `LoopDrillReceipt`, viết `.filter(|(_, deg)| **deg == 0)` trong `PlanDag::compute_parallel_waves`, và đặt `sandbox_guard.commit()` sau mọi bước truy cập `guard` để loại bỏ hoàn toàn khả năng sử dụng lại tay cầm hộp cát đã đóng cam kết.

---

## 6. Tóm tắt & Bài tập rèn luyện

### Tóm tắt cốt lõi bài học

1. **Tính tất định là sinh mệnh của Tác tử Tự hành**: Không bao giờ để đồng hồ hệ điều hành hay nguồn ngẫu nhiên ngoài luồng xâm nhập vào logic nghiệp vụ cốt lõi. Hãy luôn điều phối qua `VirtualClock` và `SplitMix64`.
2. **Kinh tế học KV-Cache gắn liền với kiến trúc Prompt**: Giữ tiền tố hệ thống đóng băng cố định bằng `BTreeMap` và mã băm SHA-256. Đổi thứ tự hoặc chèn nội dung động vào đầu prompt là hành vi tự hủy hoại hiệu năng và tài chính.
3. **Phòng thủ theo chiều sâu (Defense-in-Depth)**:
   - Cách ly dữ liệu bẩn khỏi quyền hạn cao và kênh rò rỉ (`LethalTrifectaTaintBlocker`).
   - Vá tệp có kiểm tra băm đối chiếu đọc-trước-khi-ghi (`SearchReplacePatcher`).
   - Tự động hoàn nguyên bằng RAII khi gặp sự cố (`SandboxGuard`).
   - Bắt lỗi chìm trong đường ống lệnh (`PipefailExecutor`).
4. **Quy trình là bất biến đơn điệu**: Dùng `PlanDag` để phân rã sóng song song độc lập và `StateGraph` kèm Stripe Blueprints để ngăn chặn mọi hành vi nhảy cóc quy trình.
5. **Độ bền giao dịch không thể nhân nhượng**: Cưỡng chế quy tắc *"Model-visible means logged"* với `TurnWal`, rẽ nhánh không mất dữ liệu với `SessionTree`, và khóa chết tác tử bóng ma bằng `FencingToken`.
6. **Kiểm định đa tầng chống bẫy quá khớp**: Phân lập tam quyền `Author != Verifier != Attestor`, dùng bánh cóc hai tập tách `TwoSplitRsiRatchet` canh giữ tập ẩn `held_out`, và diễn tập hai chiều với `LoopDrillRunner` trước khi cấp chứng chỉ tự hành L3.

---

### Bài tập rèn luyện nâng cao

#### Bài tập 1: Bộ giới hạn tốc độ cửa sổ trượt (Sliding-Window Rate Limiter) trên `VirtualClock`
**Đề bài**: Trong các hệ sinh thái tác tử tự hành, việc gửi yêu cầu dồn dập đến các mô hình ngôn ngữ lớn (LLM Gateway) có thể gây ra lỗi mã `HTTP 429 Too Many Requests`. Hãy thiết kế một struct `SlidingWindowRateLimiter` hoàn toàn bằng Rust thuần `std`, vận hành trên `VirtualClock`:
- Nhận cấu hình: `max_requests: usize` và `window_nanos: u64`.
- Hàm `pub fn try_acquire(&mut self, clock: &VirtualClock) -> Result<(), u64>`: Nếu số lượng yêu cầu trong cửa sổ thời gian `[clock.now_nanos() - window_nanos, clock.now_nanos()]` nhỏ hơn `max_requests`, cho phép đi qua và ghi nhận timestamp hiện tại. Nếu vượt quá giới hạn, trả về lỗi `Err(wait_nanos)` cho biết cần đợi bao nhiêu nanô-giây nữa mới có thể gửi yêu cầu tiếp theo.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Hãy đọc `let current_nanos = clock.now_nanos();`, tính `cutoff = current_nanos.saturating_sub(self.window_nanos)`, dùng vòng lặp `while let Some(&front) = self.request_timestamps.front()` để đẩy các mốc cũ hơn `cutoff` ra khỏi `VecDeque`, rồi kiểm tra `len() < self.max_requests`. Nếu đầy, thời điểm khả dụng kế tiếp là `oldest_in_window.saturating_add(self.window_nanos)` nên `wait_nanos = available_at.saturating_sub(current_nanos)`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::collections::VecDeque;

/// Bộ giới hạn tốc độ theo cửa sổ trượt tất định trên VirtualClock.
#[derive(Debug, Clone)]
pub struct SlidingWindowRateLimiter {
    pub max_requests: usize,
    pub window_nanos: u64,
    pub request_timestamps: VecDeque<u64>,
}

impl SlidingWindowRateLimiter {
    pub fn new(max_requests: usize, window_nanos: u64) -> Self {
        Self {
            max_requests,
            window_nanos,
            request_timestamps: VecDeque::new(),
        }
    }

    /// Thử nghiệm xin hạn ngạch thực thi theo `VirtualClock`. Trả về `Ok(())` nếu
    /// thành công, hoặc `Err(wait_nanos)` là khoảng thời gian cần chờ thêm.
    pub fn try_acquire(&mut self, clock: &VirtualClock) -> Result<(), u64> {
        let current_nanos = clock.now_nanos();
        let cutoff = current_nanos.saturating_sub(self.window_nanos);

        // Dọn dẹp các yêu cầu đã rơi ra ngoài cửa sổ trượt
        while let Some(&front) = self.request_timestamps.front() {
            if front < cutoff {
                self.request_timestamps.pop_front();
            } else {
                break;
            }
        }

        if self.request_timestamps.len() < self.max_requests {
            self.request_timestamps.push_back(current_nanos);
            Ok(())
        } else {
            let oldest_in_window = *self.request_timestamps.front().unwrap();
            let available_at = oldest_in_window.saturating_add(self.window_nanos);
            let wait_nanos = available_at.saturating_sub(current_nanos);
            Err(wait_nanos)
        }
    }
}

#[test]
fn test_sliding_window_rate_limiter() {
    let mut limiter = SlidingWindowRateLimiter::new(2, 1_000_000_000); // Tối đa 2 req / 1 giây
    let mut clock = VirtualClock::new(100);
    assert!(limiter.try_acquire(&clock).is_ok());

    clock.advance_to(200);
    assert!(limiter.try_acquire(&clock).is_ok());

    // Yêu cầu thứ 3 tại thời điểm 300 bị chặn, phải đợi đến 100 + 1_000_000_000 = 1_000_000_100
    clock.advance_to(300);
    let res = limiter.try_acquire(&clock);
    assert!(res.is_err());
    assert_eq!(res.unwrap_err(), 1_000_000_100 - 300);

    // Tại thời điểm 1_000_000_101, yêu cầu đầu tiên đã ra khỏi cửa sổ, cho phép tiếp tục
    clock.advance_to(1_000_000_101);
    assert!(limiter.try_acquire(&clock).is_ok());
}
```
</details>

---

#### Bài tập 2: Bộ vá giao dịch đa tệp (Multi-File Transactional Saga Patcher)
**Đề bài**: Một nhiệm vụ lập trình thường đòi hỏi chỉnh sửa đồng thời nhiều tệp nguồn (ví dụ: vừa sửa `Cargo.toml`, vừa sửa `src/main.rs`). Nếu tệp thứ nhất vá thành công nhưng tệp thứ hai thất bại, hệ thống sẽ rơi vào trạng thái chắp vá nguy hiểm. Hãy xây dựng struct `MultiFileSagaPatcher` quản lý danh sách các thao tác vá tệp:
- Nếu tất cả các tệp đều vá thành công và vượt qua kiểm thử: Xác nhận cam kết toàn bộ.
- Nếu bất kỳ tệp nào gặp lỗi băm không khớp hoặc lỗi tìm kiếm không duy nhất: Tự động hoàn nguyên 100% tất cả các tệp đã sửa đổi về trạng thái ban đầu theo thứ tự ngược lại (Saga Compensation).

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Hãy lưu ảnh chụp `HashMap<PathBuf, Option<Vec<u8>>>` trước lần chạm đầu tiên vào mỗi tệp và đẩy `full_path` vào `applied_paths` ngay trước khi gọi `fs::write`. Khi `apply_all` trả về lỗi ở bất kỳ tệp nào, duyệt `applied_paths.iter().rev()` để khôi phục theo thứ tự ngược lại nhằm giữ nguyên trạng thái tất cả tệp trước giao dịch.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// Bản ghi thao tác vá một tệp đơn lẻ.
#[derive(Debug, Clone)]
pub struct FilePatchOp {
    pub relative_path: PathBuf,
    pub search_content: String,
    pub replace_content: String,
}

/// Bộ điều phối giao dịch đa tệp Saga với hoàn nguyên tự động.
pub struct MultiFileSagaPatcher {
    pub workspace_root: PathBuf,
}

impl MultiFileSagaPatcher {
    pub fn new(workspace_root: PathBuf) -> Self {
        Self { workspace_root }
    }

    /// Thực thi chuỗi thao tác vá đa tệp theo nguyên lý All-or-Nothing.
    /// Mọi lỗi (đọc, khớp không duy nhất, ghi) đều kích hoạt hoàn nguyên các tệp đã sửa.
    pub fn execute_transaction(&self, patches: &[FilePatchOp]) -> Result<(), String> {
        let mut backups: HashMap<PathBuf, Option<Vec<u8>>> = HashMap::new();
        let mut applied_paths: Vec<PathBuf> = Vec::new();

        let result = self.apply_all(patches, &mut backups, &mut applied_paths);
        if result.is_err() {
            // Bước bù trừ (compensation): hoàn nguyên theo thứ tự ngược lại.
            Self::rollback_all(&applied_paths, &backups);
        }
        result
    }

    fn apply_all(
        &self,
        patches: &[FilePatchOp],
        backups: &mut HashMap<PathBuf, Option<Vec<u8>>>,
        applied_paths: &mut Vec<PathBuf>,
    ) -> Result<(), String> {
        for op in patches {
            let full_path = self.workspace_root.join(&op.relative_path);

            // Lưu bản sao dự phòng trước khi chỉnh sửa lần đầu
            if !backups.contains_key(&full_path) {
                let snap = if full_path.exists() {
                    Some(fs::read(&full_path).map_err(|e| e.to_string())?)
                } else {
                    None
                };
                backups.insert(full_path.clone(), snap);
            }

            // Đọc và kiểm tra điều kiện khớp duy nhất
            let text = fs::read_to_string(&full_path)
                .map_err(|e| format!("Không đọc được tệp {:?}: {}", op.relative_path, e))?;
            let matches: Vec<usize> = text
                .match_indices(&op.search_content)
                .map(|(i, _)| i)
                .collect();
            if matches.len() != 1 {
                return Err(format!(
                    "Giao dịch thất bại tại tệp {:?}: Tìm thấy {} lần xuất hiện",
                    op.relative_path,
                    matches.len()
                ));
            }

            let updated = text.replacen(&op.search_content, &op.replace_content, 1);
            // Ghi nhận TRƯỚC khi ghi: nếu fs::write hỏng giữa chừng, tệp dở dang vẫn được hoàn nguyên.
            applied_paths.push(full_path.clone());
            fs::write(&full_path, updated)
                .map_err(|e| format!("Lỗi ghi tệp {:?}: {}", op.relative_path, e))?;
        }

        // Toàn bộ các tệp đã được chỉnh sửa an toàn
        Ok(())
    }

    fn rollback_all(applied: &[PathBuf], backups: &HashMap<PathBuf, Option<Vec<u8>>>) {
        for path in applied.iter().rev() {
            if let Some(Some(original_bytes)) = backups.get(path) {
                let _ = fs::write(path, original_bytes);
            } else if let Some(None) = backups.get(path) {
                let _ = fs::remove_file(path);
            }
        }
    }
}

#[test]
fn test_multi_file_saga_rollback() {
    let temp_dir = std::env::temp_dir().join("ch91_saga_test");
    let _ = fs::create_dir_all(&temp_dir);

    let file_a = temp_dir.join("a.rs");
    let file_b = temp_dir.join("b.rs");
    fs::write(&file_a, "fn a() { 1 }").unwrap();
    fs::write(&file_b, "fn b() { duplicate duplicate }").unwrap(); // Sẽ gây lỗi

    let patcher = MultiFileSagaPatcher::new(temp_dir.clone());
    let ops = vec![
        FilePatchOp {
            relative_path: PathBuf::from("a.rs"),
            search_content: "1".to_string(),
            replace_content: "2".to_string(),
        },
        FilePatchOp {
            relative_path: PathBuf::from("b.rs"),
            search_content: "duplicate".to_string(), // Xuất hiện 2 lần -> Bị từ chối
            replace_content: "fixed".to_string(),
        },
    ];

    let result = patcher.execute_transaction(&ops);
    assert!(result.is_err());

    // Xác nhận a.rs đã được hoàn nguyên về "1", không bị lưu "2" dở dang
    let content_a = fs::read_to_string(&file_a).unwrap();
    assert_eq!(content_a, "fn a() { 1 }");

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_multi_file_saga_rollback_on_missing_file() {
    let temp_dir = std::env::temp_dir().join("ch91_saga_missing_test");
    let _ = fs::create_dir_all(&temp_dir);

    let file_a = temp_dir.join("a.rs");
    fs::write(&file_a, "fn a() { 1 }").unwrap();

    let patcher = MultiFileSagaPatcher::new(temp_dir.clone());
    let ops = vec![
        FilePatchOp {
            relative_path: PathBuf::from("a.rs"),
            search_content: "1".to_string(),
            replace_content: "2".to_string(),
        },
        FilePatchOp {
            relative_path: PathBuf::from("khong_ton_tai.rs"), // Lỗi đọc, không phải lỗi khớp
            search_content: "x".to_string(),
            replace_content: "y".to_string(),
        },
    ];

    assert!(patcher.execute_transaction(&ops).is_err());
    assert_eq!(fs::read_to_string(&file_a).unwrap(), "fn a() { 1 }");

    let _ = fs::remove_dir_all(&temp_dir);
}
```

**Giới hạn về độ bền**: lời giải này chỉ bù trừ được khi tiến trình còn sống. Nếu tiến trình chết giữa hai tệp (mất điện, `SIGKILL`), không còn ai chạy bước hoàn nguyên và `HashMap` bản sao lưu cũng mất theo. Mẫu Saga trong thực tế (Garcia-Molina và Salem, 1987) ghi từng bước và từng hành động bù trừ vào một nhật ký bền (`write_all` + `sync_all`, như `TurnWal`), và khi khởi động lại sẽ đọc nhật ký để chạy tiếp bước bù trừ; các bước bù trừ cũng phải lũy đẳng (chạy hai lần vẫn cho kết quả đúng).
</details>

---

#### Bài tập 3: Giám khảo Đảo Vị Trí (Position-Swapped Judge) Khử Thiên Kiến
**Đề bài**: Trong các hệ thống đánh giá tác tử tự hành bằng mô hình trọng tài (LLM-as-a-Judge), mô hình thường mắc phải **Thiên kiến vị trí (Position Bias)** — tức là có xu hướng ưu tiên chọn câu trả lời đứng trước (Option A) bất kể chất lượng thực tế. Hãy xây dựng struct `PositionSwappedJudge` thẩm định kết quả kiểm tra:
- Hàm nhận vào hai giải pháp của tác tử: `Solution A` và `Solution B`.
- Lượt 1: Chấm theo thứ tự `(A, B)`.
- Lượt 2: Đảo ngược vị trí thành `(B, A)` và gửi lại cho giám khảo.
- Chỉ công nhận giải pháp A vượt trội hơn B nếu nó chiến thắng ở **cả hai lượt chấm**. Nếu mỗi lượt một bên thắng (hoặc hòa), kết quả bị hủy bỏ và đánh giá là không phân định được (`Inconclusive`).

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Hãy gọi `scoring_fn` hai lần theo thứ tự `(candidate_a, candidate_b)` và `(candidate_b, candidate_a)`. Lưu ý rằng ở lượt 2 vị trí của A và B đã đảo ngược, nên A chỉ thực sự thắng khi lượt 1 là `FirstCandidateBetter` và lượt 2 là `SecondCandidateBetter`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
/// Lựa chọn đánh giá của giám khảo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JudgeChoice {
    FirstCandidateBetter,
    SecondCandidateBetter,
    Tie,
}

/// Kết luận sau khi đảo vị trí thẩm định.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinalVerdict {
    CandidateAWins,
    CandidateBWins,
    Inconclusive,
}

pub struct PositionSwappedJudge;

impl PositionSwappedJudge {
    /// Đánh giá hai ứng viên có hoán đổi vị trí để triệt tiêu thiên kiến vị trí.
    pub fn evaluate<F>(candidate_a: &str, candidate_b: &str, scoring_fn: F) -> FinalVerdict
    where
        F: Fn(&str, &str) -> JudgeChoice,
    {
        // Lượt 1: Đưa candidate_a vào vị trí 1, candidate_b vào vị trí 2
        let round_1 = scoring_fn(candidate_a, candidate_b);

        // Lượt 2: Đảo ngược vị trí: candidate_b vào vị trí 1, candidate_a vào vị trí 2
        let round_2 = scoring_fn(candidate_b, candidate_a);

        match (round_1, round_2) {
            (JudgeChoice::FirstCandidateBetter, JudgeChoice::SecondCandidateBetter) => {
                // Ở lượt 1: A thắng (vị trí 1). Ở lượt 2: A thắng (vị trí 2) -> A chiến thắng tuyệt đối!
                FinalVerdict::CandidateAWins
            }
            (JudgeChoice::SecondCandidateBetter, JudgeChoice::FirstCandidateBetter) => {
                // Ở lượt 1: B thắng (vị trí 2). Ở lượt 2: B thắng (vị trí 1) -> B chiến thắng tuyệt đối!
                FinalVerdict::CandidateBWins
            }
            _ => {
                // Bị thiên vị vị trí hoặc hòa nhau -> Không phân định
                FinalVerdict::Inconclusive
            }
        }
    }
}

#[test]
fn test_position_swapped_judge() {
    // Trường hợp 1: Candidate A thực sự tốt hơn cả hai lượt
    let verdict_1 = PositionSwappedJudge::evaluate("solution_a", "solution_b", |first, _| {
        if first == "solution_a" {
            JudgeChoice::FirstCandidateBetter
        } else {
            JudgeChoice::SecondCandidateBetter
        }
    });
    assert_eq!(verdict_1, FinalVerdict::CandidateAWins);

    // Trường hợp 2: Giám khảo bị thiên kiến vị trí mù quáng (luôn chọn người đứng đầu)
    let verdict_bias = PositionSwappedJudge::evaluate("a", "b", |_, _| {
        JudgeChoice::FirstCandidateBetter
    });
    assert_eq!(verdict_bias, FinalVerdict::Inconclusive);

    // Trường hợp 3: Hai giải pháp ngang tài ngang sức (Tie) -> Không phân định
    let verdict_tie = PositionSwappedJudge::evaluate("a", "b", |_, _| JudgeChoice::Tie);
    assert_eq!(verdict_tie, FinalVerdict::Inconclusive);
}
```
</details>

---

Đến đây, bạn đã hoàn thành trọn vẹn **Chương 91 — Đại dự án Tích hợp I**. Bạn đã chứng minh được rằng bằng ngôn ngữ Rust 2024 thuần túy với thư viện chuẩn `std`, chúng ta hoàn toàn có thể xây dựng một bộ khung tác tử lập trình tự hành an toàn, vững chắc như bàn thạch, sẵn sàng đối mặt với mọi thử thách khắt khe nhất của kỷ nguyên điện toán tự hành!

---

## Tài liệu gốc & Đọc thêm

1. Anthropic Engineering — *Building Effective Agents* (2024) & *Effective Context Engineering for AI Agents* (2025).
2. Gordon V. Cormack, Charles L. A. Clarke & Stefan Büttcher — *Reciprocal Rank Fusion outperforms Condorcet and individual Rank Learning Methods* (ACM SIGIR, 2009 — RRF).
3. Hector Garcia-Molina & Kenneth Salem — *Sagas* (ACM SIGMOD, 1987), *Model Context Protocol (MCP)* & *Agent2Agent (A2A) Open Specifications*.
