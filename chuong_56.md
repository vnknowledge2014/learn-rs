# Chương 56: Kỹ nghệ Ngữ cảnh, Bộ khung, Vòng lặp và Đồ thị cho Tác tử AI (Context, Harness, Loop & Graph Engineering)

> **Vị trí trong Lộ trình Agentic AI:** **Chương 56** là chương bản lề nhập môn tổng hợp cả 4 trụ cột Context / Harness / Loop / Graph trong một bài học. Sau chương này, hãy chọn **Ch 121–124** (*Fast-Track* 4 chương dựng Agent Harness + MCP thuần `std`) hoặc **Ch 86–91** (*Deep-Track* sản xuất SSE, KV-cache, WAL/Saga, LoopDrill) tại [ROADMAP.md](./ROADMAP.md) để tránh đọc trùng khái niệm.

## Giới thiệu & Mục tiêu học tập

Trong [Chủ đề 8 (Chương 43–47)](./chuong_43.md), bạn đã làm quen với tư duy tổng đạo diễn kiến trúc khi làm việc cùng mô hình ngôn ngữ lớn (*Large Language Model — LLM*) thông qua kỹ nghệ câu lệnh (*Prompt Engineering*), quản lý cửa sổ ngữ cảnh ban đầu ở [Chương 44](./chuong_44.md) và quy trình phát triển dựa trên đặc tả tại [Chương 45](./chuong_45.md). Tuy nhiên, khi chuyển từ việc lập trình tương tác trong trình soạn thảo sang xây dựng **tác tử AI tự hành (*Autonomous AI Agent*)** chạy trong sản xuất, việc viết một câu lệnh khéo léo chỉ còn chiếm phần nhỏ của bài toán. Ranh giới giữa một bản thử nghiệm đồ chơi và một hệ thống tác tử vận hành tin cậy nằm ở bốn tầng kỹ nghệ phần mềm hệ thống: **Kỹ nghệ Ngữ cảnh (*Context Engineering*)**, **Kỹ nghệ Bộ khung (*Harness Engineering*)**, **Kỹ nghệ Vòng lặp (*Loop Engineering*)** và **Kỹ nghệ Đồ thị (*Graph Engineering*)**.

| Tầng kỹ nghệ | Câu hỏi kiến trúc cốt lõi | Hệ quả khi thiết kế sai |
|---|---|---|
| **Context Engineering** | Chọn *tập con* nào nhét vào cửa sổ hữu hạn và đặt theo *thứ tự* nào? | Tràn cửa sổ âm thầm, mô hình bỏ quên ràng buộc giữa prompt, hoặc trượt bộ đệm *KV-cache* |
| **Harness Engineering** | Tác tử được phép *gọi gì*, dưới quyền hạn nào và khi lỗi thì nhận gì? | Tác tử gọi hàm không tồn tại, thực thi thao tác ghi trái phép, hoặc làm `panic!` toàn tiến trình |
| **Loop Engineering** | Những cơ chế *phanh* nào chặn đứng vòng lặp suy nghĩ vô tận? | Tác tử lặp vô hạn một lệnh lỗi, hoặc kéo khối lượng token khổng lồ đốt cạn ngân sách |
| **Graph Engineering** | Tri thức *liên kết* đa chiều được truy xuất và giới hạn ra sao? | Tìm kiếm vector phẳng mù lòa trước câu hỏi bắc cầu 2–3 bước quan hệ, hoặc bùng nổ đồ thị |

Trong thực tế vận hành hệ thống tác tử quy mô lớn, bốn sự cố kỹ thuật kinh điển dưới đây cho thấy vì sao các tầng này đòi hỏi kỷ luật thiết kế chặt chẽ ngay từ cấu trúc dữ liệu và hệ thống kiểu của Rust:

1. **Thảm họa Ngập Ngữ cảnh, Lệch Token UTF-8 & Trượt Bộ đệm *KV-Cache***: Một đội kỹ thuật thiết kế trợ lý phân tích tài liệu nội bộ theo kiểu *"nhét tất cả đoạn trích tìm được vào prompt cho chắc"*. Khi tài liệu gồm nhiều báo cáo tiếng Việt dài có dấu (mỗi ký tự có dấu chiếm `3` byte UTF-8 và bị tách thành nhiều *subword token* hơn tiếng Anh), bộ ước lượng ngây thơ `bytes / 4` đã tính thiếu gần một nửa lượng token thực tế, gây tràn giới hạn API đột ngột. Tệ hơn, những quy tắc an toàn và tài liệu cốt lõi bị kẹt ở khoảng giữa hàng chục nghìn token nhiễu khiến mô hình bỏ sót (*Lost in the Middle*), trong khi việc xáo trộn thứ tự tài liệu sau mỗi lượt hội thoại vô hiệu hóa toàn bộ cây tiền tố *KV-cache* (`RadixAttention`), làm chi phí suy luận và độ trễ tăng vọt nhiều lần.
2. **Lỗ hổng Bộ khung Mở toang & Sập Tiến trình do `panic!`**: Một tác tử hỗ trợ vận hành được kết nối với bộ công cụ tự do không có ranh giới chỉ-đọc (*read-only policy*), lại không giới hạn độ dài đầu ra và thiếu kiểm tra tràn số học. Khi mô hình nhận nhầm chuỗi dữ liệu từ người dùng (hoặc dính *Prompt Injection*) và thử gọi công cụ có tác dụng phụ hoặc truyền tham số vượt biên `i64::MAX`, hệ thống không trả về thông điệp lỗi có ngữ nghĩa để tác tử tự điều chỉnh mà văng `panic!` làm chết luôn tiến trình chủ — hoặc cắt ngang giữa byte UTF-8 của một chuỗi tiếng Việt dài gây lỗi biên chỉ số mảng.
3. **Vòng lặp Kẹt Vô tận & Bùng nổ Tải trọng Đầu ra (*Output Bloat*)**: Nhiều khung tác tử sơ khai chỉ đặt một giới hạn số lượt `max_calls = 20`. Thế nhưng khi một công cụ tra cứu trả về lỗi `"Không tìm thấy"`, mô hình bị kẹt vào trạng thái lặp đi lặp lại đúng lời gọi y hệt suốt `20` lượt liên tiếp — vừa vô ích vừa tốn tiền. Ở kịch bản ngược lại, tác tử chỉ chạy đúng `2` lượt nhưng mỗi lượt công cụ trả về hơn `100.000` token nhật ký thô, đánh sập ngân sách token ngay trước khi chạm giới hạn lượt gọi.
4. **Điểm mù Câu hỏi Bắc cầu trên RAG Vector Phẳng**: Một tác nhân hỗ trợ đơn hàng nhận câu hỏi *"Đơn hàng `ORD-88` xuất phát từ kho vật lý nào, và nếu nhà cung cấp X ngừng hoạt động thì đơn nào bị ảnh hưởng?"*. Tài liệu mô tả đơn hàng chỉ chứa mã khách hàng, giao dịch thanh toán và mã vận đơn, hoàn toàn không chứa chữ *"kho"* hay *"nhà cung cấp"*. Tìm kiếm độ tương tự ngữ nghĩa phẳng (*flat vector RAG*) thất bại hoàn toàn vì không có tài liệu đơn lẻ nào chứa cả hai vế của chuỗi quan hệ `Đơn hàng -> Vận đơn -> Kho -> Nhà cung cấp`.

Kế thừa nền tảng quyền sở hữu và vay mượn từ [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md), thiết kế hợp đồng `trait` ở [Chương 12](./chuong_12.md), tiêm phụ thuộc tại [Chương 14](./chuong_14.md), mô hình *"lõi thuần túy — vỏ mệnh lệnh"* ở [Chương 20](./chuong_20.md), thuật toán đồ thị tại [Chương 30](./chuong_30.md), kỹ thuật ước lượng token UTF-8 ở [Chương 44](./chuong_44.md), *test double* ở [Chương 55](./chuong_55.md) và quy hoạch động tại [Chương 60](./chuong_60.md), chương này xây dựng hoàn chỉnh một động cơ tác tử AI bốn tầng bằng **100% Rust 2024 thuần `std`** chạy ngoại tuyến và tất định. Kiến trúc trong bài cũng là bệ phóng trực tiếp cho các hệ thống tác tử cấp sản xuất ở [Chương 86](./chuong_86.md), [Chương 87](./chuong_87.md), [Chương 88](./chuong_88.md) và [Chương 121](./chuong_121.md). Toàn bộ thuật ngữ chuyên ngành Việt–Anh được thống nhất theo [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân bổ ngân sách cửa sổ ngữ cảnh theo bài toán xếp ba lô có ràng buộc ghim cứng.
- Áp dụng sắp xếp chống suy giảm chú ý giữa ngữ cảnh và bảo toàn tiền tố bộ đệm.
- Thiết kế bộ khung công cụ bằng đối tượng trait với danh sách trắng và rào chỉ đọc.
- Cài đặt vòng lặp tác tử với bốn điều kiện dừng và phản hồi tự sửa lỗi.
- Xây dựng đồ thị tri thức hỗ trợ truy xuất nhiều bước và tìm đường đi ngắn nhất.
- Kiểm chứng toàn bộ hệ thống tác tử ngoại tuyến bằng test double tất định và không unsafe.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm bắt mối quan hệ hữu cơ giữa bốn tầng kỹ nghệ này trước khi bước vào cấu trúc dữ liệu Rust, hãy hình dung bạn đang điều hành một **Trung tâm Điều phối Chuyên gia Cấp cao** có một cố vấn xuất sắc nhưng mắc chứng **mất trí nhớ ngắn hạn hoàn toàn sau mỗi lượt làm việc**:

```text
┌────────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG: CỐ VẤN TÀI BA NHƯNG MẤT TRÍ NHỚ SAU MỖI LƯỢT TRAO ĐỔI (STATELESS LLM)      │
├────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                            │
│ [1] CHIẾC BÀN ĐỌC HỮU HẠN (Context Engineering)                                            │
│     • Mặt bàn chỉ chứa vừa 100 trang hồ sơ + bắt buộc chừa 20 trang giấy trắng để viết     │
│       báo cáo đầu ra (`WindowBudget`).                                                     │
│     • Chọn 100 trang nào từ kho 4.000 trang? (Knapsack: mật độ giá trị vs DP tối ưu).      │
│     • Trang nội quy an toàn GHIM CỨNG ở trang đầu; hồ sơ quan trọng dồn ra ĐẦU & CUỐI      │
│       (chống quên giữa), hoặc GIỮ CỐ ĐỊNH thứ tự để cố vấn không phải đọc lại từ đầu!      │
│                                                                                            │
│ [2] THẺ TỪ RA VÀO & QUY CHUẨN PHÒNG LÀM VIỆC (Harness Engineering)                         │
│     • Cố vấn chỉ mở được cửa nào có thẻ hợp lệ (`sum_all`, `lookup`, `graph_query`).       │
│     • Khi bật chế độ Chỉ-Đọc (`read_only_only`), thẻ phòng ghi sổ (`append_audit`) bị      │
│       khóa cứng ngay tại cổng.                                                             │
│     • Nếu đưa nhầm yêu cầu, thủ thư trả phiếu lỗi rõ ràng để cố vấn sửa ở lượt sau,        │
│       chứ không nổ cầu chì sập điện cả tòa nhà (`ToolResult::Failed`, 0 `panic!`).         │
│                                                                                            │
│ [3] ĐỒNG HỒ BẤM GIỜ & CẢM BIẾN ĐI LÒNG VÒNG (Loop Engineering)                             │
│     • Mỗi lượt cố vấn tra cứu, hệ thống kiểm 4 phanh:                                      │
│       (a) Có kết luận cuối cùng (`Done`); (b) Hết số lượt cho phép (`OutOfCalls`);         │
│       (c) Tra lại đúng thứ vừa tra (`LoopDetected`); (d) Tổng giấy mang về quá dày         │
│       (`OutOfTokens`).                                                                     │
│                                                                                            │
│ [4] TẤM BẢN ĐỒ QUAN HỆ LIÊN PHÒNG BAN (Graph Engineering)                                  │
│     • Hồ sơ Đơn hàng không ghi tên Kho. Phải lần theo dây: Đơn hàng -> Vận đơn -> Kho,     │
│       chặn độ sâu (`max_depth`) và đánh dấu phòng đã ghé (`visited`) để khỏi đi vòng tròn! │
└────────────────────────────────────────────────────────────────────────────────────────────┘
```

Bốn mảnh ghép trên bổ trợ trực tiếp cho nhau theo một dây chuyền khép kín:
- **Ngữ cảnh** là tài nguyên đầu vào quý giá nhất mà bộ khung cung cấp cho bộ não ở mỗi nhịp tư duy. Nếu không định lượng đúng sức chứa và không ghim cứng lằn ranh an toàn, mọi bước suy luận phía sau đều lệch hướng.
- **Bộ khung** là ranh giới năng lực vật lý biến ý định dạng văn bản của mô hình thành tác động có kiểm soát trên hệ thống. Mô hình không bao giờ được chạm thẳng vào bộ nhớ hay lệnh hệ điều hành ngoài danh sách trắng đã đăng ký.
- **Vòng lặp** biến một mô hình sinh văn bản đơn lượt thành một tác nhân biết quan sát kết quả trung gian, tự sửa lỗi khi công cụ báo thất bại, và bắt buộc dừng lại an toàn trước bốn cái phanh cơ học.
- **Đồ thị** cung cấp cấu trúc tri thức liên kết đa chiều cho cả khâu nhồi ngữ cảnh lẫn khâu gọi công cụ, giải quyết triệt để lớp bài toán truy vết nguyên nhân và phân tích ảnh hưởng nhiều bước.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kỹ nghệ Ngữ cảnh: Ước lượng UTF-8, Bài toán Ba lô 0/1 & Chiến lược Sắp xếp

Sai lầm phổ biến nhất của kỹ sư mới xây dựng hệ thống tác tử là coi cửa sổ ngữ cảnh như một chiếc thùng không đáy: mỗi khi truy xuất được đoạn văn bản nào, họ nối chuỗi nối đuôi vào prompt cho tới lúc gặp lỗi từ máy chủ mô hình. Cách làm này phá vỡ ba ràng buộc vật lý đồng thời:

1. **Giới hạn cứng và vùng dự trữ đầu ra (`WindowBudget`)**: Một mô hình có cửa sổ $L_{\text{model}}$ (ví dụ `4.096` hoặc `128.000` token) không thể dành toàn bộ $L_{\text{model}}$ cho đầu vào. Bạn bắt buộc phải trừ trước vùng dự trữ cho câu trả lời đầu ra $R_{\text{output}}$ (`output_reserve`) để thu được ngân sách đầu vào khả dụng:
   $$B_{\text{input}} = L_{\text{model}} - R_{\text{output}}, \quad \text{với } 0 < R_{\text{output}} < L_{\text{model}}$$
   Trong module `context` của crate `ch56`, kiểu `WindowBudget::new(model_limit, output_reserve)` biến điều kiện biên này thành một **bất biến khởi tạo** (*Smart Constructor* theo tinh thần [Chương 20](./chuong_20.md)): không ai có thể tạo ra ngân sách có vùng dự trữ bằng `0` hoặc lớn hơn hay bằng toàn bộ cửa sổ mô hình.
2. **Bất đối xứng token giữa ASCII và tiếng Việt UTF-8 (`estimate_tokens`)**: Như đã phân tích sâu ở [Chương 44](./chuong_44.md) và cài đặt bộ tách từ BPE trong [Chương 92](./chuong_92.md), các bộ mã hóa BPE hiện đại hoạt động trên luồng byte UTF-8 thô. Văn bản tiếng Anh và mã nguồn ASCII thường đạt mật độ nén xấp xỉ `4` byte mỗi token, nhưng một nguyên âm kép có dấu tiếng Việt như `'ệ'` chiếm tới `3` byte UTF-8 (`[0xE1, 0xBB, 0x87]`) và thường bị tách thành `1` đến `2` token riêng lẻ (xấp xỉ `2` byte mỗi token). Do đó, hàm `estimate_tokens` trong `ch56` tách luồng byte thành hai nhóm riêng biệt:
   $$\text{Tokens}(s) = \left\lceil \frac{b_{\text{ASCII}}}{4} \right\rceil + \left\lceil \frac{b_{\text{non-ASCII}}}{2} \right\rceil$$
   Cách tính bảo thủ này chặn đứng hiện tượng tính thiếu 40–50% dung lượng token khi tác tử xử lý tài liệu hoặc nhật ký công cụ bằng tiếng Việt.
3. **Bài toán Ba lô 0/1: Tham lam theo Mật độ vs Quy hoạch Động Chính xác**: Khi tập mẩu ngữ cảnh ứng viên có tổng kích thước lớn hơn ngân sách $B$, ta đứng trước bài toán tối ưu hóa tổ hợp kinh điển:
   $$\max_{S \subseteq O} \sum_{c \in S} \text{relevance}(c) \quad \text{thỏa mãn} \quad \sum_{c \in P} \text{token}(c) + \sum_{c \in S} \text{token}(c) \le B$$
   trong đó $P$ là tập các mẩu **ghim cứng (`pinned = true`)** như quy tắc an toàn hệ thống, và $O$ là tập mẩu tùy chọn. Cần lưu ý hai chi tiết sống còn:
   - **Kiểm chứng tập ghim trước khi nhồi**: Nếu tổng `pinned_tokens` đã vượt quá ngân sách $B$, không được phép âm thầm vứt bỏ quy tắc an toàn mà phải trả về `Err(ContextError::PinnedExceedsBudget)` ngay lập tức. Khi cộng dồn kích thước bằng `checked_add`, ta đồng thời triệt tiêu nguy cơ tràn số nguyên `usize` nếu có một mẩu dữ liệu dị thường mang kích thước sát `usize::MAX`.
   - **Sự đánh đổi giữa `GreedyDensity` và `OptimalKnapsackDp`**: Chiến lược tham lam sắp xếp các mẩu tùy chọn theo **mật độ giá trị** $d_i = \text{relevance}_i / \max(1, \text{token}_i)$ chạy rất nhanh trong $O(N \log N)$ và hoạt động xuất sắc khi các mẩu có kích thước nhỏ đồng đều. Tuy nhiên, tham lam không bao giờ bảo đảm tối ưu toàn cục: xét ngân sách còn lại `950` token với hai ứng viên `doc_A` (`800` token, điểm `0.90`, mật độ `0.001125`) và `doc_B` (`200` token, điểm `0.85`, mật độ `0.00425`). Tham lam chọn `doc_B` trước vì mật độ cao hơn, để lại `750` token trống nhưng không đủ nhét `doc_A`, thu tổng điểm chỉ `0.85` trong khi `doc_A` nằm vừa vặn cho `0.90`! Chiến lược `OptimalKnapsackDp` giải đúng bài toán **Quy hoạch động Ba lô 0/1** ([Chương 60](./chuong_60.md)), đồng thời áp dụng kỹ thuật chuẩn hóa bước chia `scale = remaining.div_ceil(MAX_DP_SLOTS)` với trọng số làm tròn lên `token.div_ceil(scale)` và sức chứa làm tròn xuống `remaining / scale`. Nhờ bất đẳng thức:
     $$\sum_{c \in S} \text{token}(c) \le \sum_{c \in S} \text{scale} \cdot \left\lceil \frac{\text{token}(c)}{\text{scale}} \right\rceil \le \text{scale} \cdot \left\lfloor \frac{\text{remaining}}{\text{scale}} \right\rfloor \le \text{remaining}$$
     bộ giải DP giữ dung lượng bảng trong RAM luôn nhỏ gọn dưới `MAX_DP_SLOTS = 4096` mà **tuyệt đối không bao giờ vượt ngân sách thật** ngay cả khi ngân sách lên tới hàng trăm nghìn token!

Sau khi đã chọn xong tập mẩu $S$, **thứ tự đặt chúng vào prompt** quyết định đồng thời độ chính xác suy luận lẫn chi phí vận hành:
- **`PackingOrder::LostInMiddle`**: Nghiên cứu thực nghiệm về cơ chế tự chú ý (*Self-Attention*) của Transformer chỉ ra đường cong ghi nhớ hình chữ U — mô hình nhớ rất rõ phần đầu và phần cuối ngữ cảnh, nhưng dễ bỏ quên thông tin nằm kẹt ở chính giữa. Hàm `lost_in_middle_order` sắp giảm dần các mẩu tùy chọn theo độ liên quan rồi rải xen kẽ chẵn ra đầu, lẻ đảo ngược về cuối (còn tập mẩu ghim luôn giữ cố định ở vị trí đầu tiên `0..P.len()`).
- **`PackingOrder::PrefixStable`**: Như cảnh báo ở [Chương 86](./chuong_86.md) và cơ chế cây tiền tố `RadixAttention` tại [Chương 94](./chuong_94.md), trong một **hội thoại tác tử đa lượt**, việc đảo vị trí các đoạn tài liệu sau mỗi bước gọi công cụ sẽ làm thay đổi mã băm tiền tố, phá hủy khả năng tái sử dụng bảng bộ đệm Khóa–Giá trị (*KV-cache*). Khi chạy đa lượt, chế độ `PrefixStable` sắp xếp các mẩu theo thứ tự từ điển cố định của `label`, đánh đổi một chút tối ưu chữ U để giữ chi phí đọc cache giảm tới 90%.

Hãy theo dõi dấu vết quyền sở hữu **`[R W O]`** và chuyển giao bộ nhớ Stack/Heap xuyên suốt đường ống `try_pack_context` trong sơ đồ kiểu Aquascope dưới đây:

```text
DẤU VẾT QUYỀN SỞ HỮU [R W O] & BỐ CỤC STACK / HEAP TRONG `try_pack_context`
──────────────────────────────────────────────────────────────────────────────────────────
  caller sở hữu `chunks: Vec<ContextChunk>`                    [ R  W  O ]
    Stack: { ptr ──► Heap: [Chunk0(label,content,tok,rel), Chunk1(...), ...], len, cap }
       │
       ├──► try_pack_context(chunks, budget, ...)   ──► `chunks` MOVE vào hàm!
       │    (Ở caller: `chunks` chuyển sang [ -  -  - ], không còn dùng được -> E0382 nếu cố đọc!)
       │
       ├──► 1. Validate & checked_add trên `&chunks`:         [ R  -  - ] (Mượn chỉ đọc)
       │       Kiểm `!label.trim().is_empty()`, `0.0..=1.0`, `pinned_tokens <= budget`
       │
       ├──► 2. `chunks.drain(..).partition(|m| m.pinned)`:     (Zero-Copy String Heap Buffers!)
       │       Chỉ chép phần đầu 24-byte của mỗi `String` sang `pinned` và `optional`;
       │       vùng đệm văn bản lớn trên Heap KHÔNG bị sao chép byte nào!
       │
       ├──► 3. `select_greedy` / `select_knapsack_dp`:        [ R  W  O ] trên `optional`
       │       Các mẩu không được chọn tự động `Drop` giải phóng bộ nhớ Heap ngay tại đây.
       │
       └──► 4. Hợp nhất `pinned` + `arranged` ──► Trả về `ContextPack` [ R  W  O ] cho caller.
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử bạn có ngân sách `budget = 1000` token và bốn mẩu ngữ cảnh: `safety_rules` (`50` token, `relevance = 0.2`, `pinned = true`), `doc_A` (`800` token, `relevance = 0.90`, `pinned = false`), `doc_B` (`200` token, `relevance = 0.85`, `pinned = false`), và `doc_C` (`2000` token, `relevance = 0.99`, `pinned = false`).

1. Vì sao `doc_C` có độ liên quan cao nhất (`0.99`) vẫn bị loại ở cả hai chiến lược?
2. Kết quả chọn tập con của `PackingStrategy::GreedyDensity` khác gì với `PackingStrategy::OptimalKnapsackDp`, và tại sao độ phức tạp bộ nhớ của thuật toán DP không bị bùng nổ nếu `budget = 128_000`?
3. Nếu tác tử của bạn đang chạy vòng lặp **20 lượt liên tiếp** trên máy chủ phục vụ hỗ trợ `RadixAttention`, bạn nên chọn `LostInMiddle` hay `PrefixStable` cho phần tài liệu tham khảo cố định?

- **Phân tích**:
  1. Trước hết `safety_rules` được ghim cứng nên chiếm cố định `50` token, chỉ còn `remaining = 950` token cho các mẩu tùy chọn. Vì `doc_C` có kích thước `2000 > 950`, nó vi phạm ràng buộc sức chứa của ba lô và bị loại ngay lập tức bất kể điểm liên quan cao tới đâu.
  2. `GreedyDensity` sắp giảm dần theo `relevance / token`: `doc_B` đạt `0.85 / 200 = 0.00425`, lớn hơn gần `4` lần so với `doc_A` (`0.90 / 800 = 0.001125`). Do đó tham lam lấy `doc_B` (`200` token), còn dư `750` token không đủ chứa `doc_A` — tổng độ liên quan đạt `0.2 + 0.85 = 1.05`. Ngược lại, `OptimalKnapsackDp` xét toàn bộ không gian trạng thái sức chứa còn lại `950` và chọn `doc_A` (`800` token), nâng tổng độ liên quan lên `0.2 + 0.90 = 1.10`. Khi `remaining = 128_000` (lớn hơn `MAX_DP_SLOTS = 4096`), `select_knapsack_dp` tự động thu gọn kích thước bảng bằng bước chia `scale = remaining.div_ceil(4096)` và làm tròn *lên* trọng số bằng `div_ceil(scale)`, giới hạn bảng DP trong phạm vi `<= 4096` ô mà vẫn bảo chứng toán học không bao giờ vượt `remaining`.
  3. Với hội thoại **20 lượt** trên máy chủ có bộ đệm tiền tố, phải chọn **`PrefixStable`** (kèm tiền tố ghim ở đầu) để mã băm của dãy token đầu không bị thay đổi giữa các lượt, giữ tỷ lệ trúng *KV-cache* gần 100% thay vì làm trượt cache ở mỗi lượt.
</details>

---

### 2. Kỹ nghệ Bộ khung (*Harness Engineering*): Hợp đồng Kiểu, `dyn Tool` Vtable & An toàn UTF-8

Trong một ngôn ngữ kiểu động như Python hay JavaScript, tập công cụ của tác tử thường là một mảng các *dictionary* lỏng lẻo gồm tên hàm, chuỗi JSON mô tả và một hàm vô danh tùy ý; lập trình viên dễ quên xử lý ngoại lệ, trả về chuỗi rỗng, hoặc vô tình cho mô hình gọi `eval()` hay ghi đè tệp hệ thống. Trong Rust, **Kỹ nghệ Bộ khung** biến tập khả năng của tác tử thành một **hợp đồng kiểu cứng** ngay trên ranh giới `trait Tool`:

```rust
pub trait Tool {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn run(&self, param: &str) -> ToolResult;

    fn is_read_only(&self) -> bool { true }
    fn param_hint(&self) -> &str { "<text>" }
}
```

Kiến trúc `Harness` trong `code/ch56/src/main.rs` hiện thực hóa năm nguyên tắc bảo vệ cốt lõi (nối tiếp mẫu *Lõi thuần túy — Vỏ mệnh lệnh* của [Chương 20](./chuong_20.md) và mở đường cho hệ thống công cụ định kiểu ở [Chương 87](./chuong_87.md) và [Chương 121](./chuong_121.md)):

1. **Danh sách trắng tuyệt đối (*Default-Deny Whitelist*) và Đăng ký có Kiểm chứng**: Tác tử chỉ có thể gọi đúng những công cụ đã được đưa vào `Harness` qua `register` hoặc `register_checked`. Mọi lệnh lạ do mô hình bịa đặt (*hallucination*) như `harness.call("format_disk", "/")` đều bị chặn ngay tại bảng tra cứu với thông báo `ToolResult::Failed` tường minh. Phương thức `register_checked` còn chặn thêm tên rỗng (`EmptyToolName`) và tên trùng lặp (`DuplicateToolName`) để tránh việc hai công cụ giẫm lên nhau gây hành vi mơ hồ cho mô hình.
2. **Mô tả công cụ là giao diện người dùng của tác tử (`tool_catalog` / `tool_catalog_detailed`)**: LLM không đọc được mã nguồn Rust bên trong `run(&self, param: &str)`. Toàn bộ hiểu biết của nó đến từ chuỗi trả về bởi `name()`, `param_hint()` và `description()`. Một mô tả mơ hồ chắc chắn dẫn tới tham số sai; ngược lại, ví dụ cụ thể ngay trong mô tả (như `"Cộng các số nguyên cách nhau bởi dấu phẩy. Ví dụ: \"3,4,5\""`) giúp tỷ lệ gọi đúng tăng vọt.
3. **Phân tầng Quyền Chỉ-Đọc (`is_read_only` & `with_read_only_policy`)**: Không phải mọi công cụ đều bình đẳng về rủi ro. Các công cụ như `CalculatorTool`, `LookupTool` hay `GraphQueryTool` là thao tác chỉ đọc (`is_read_only() == true`), còn `AuditNoteTool` (hoặc các công cụ ghi tệp, gọi API thanh toán ở hệ thống thật) làm thay đổi trạng thái thế giới (`is_read_only() == false`). Khi bật cờ `with_read_only_policy(true)` trong chế độ kiểm toán hoặc giai đoạn lập kế hoạch, `Harness::call` chặn đứng công cụ ghi trước khi phương thức `run` kịp chạm tới bất kỳ khóa `Mutex` hay trạng thái nào.
4. **Trả lỗi có ngữ nghĩa thay cho `panic!`**: Trong hệ thống tác tử, một lệnh gọi công cụ thất bại là chuyện bình thường (mô hình truyền chữ `"x"` thay vì số, cộng vượt `i64::MAX`, hoặc gõ sai độ sâu đồ thị `Order@abc`). Nếu hàm `run` dùng `.unwrap()` hoặc phép cộng không kiểm tràn `+`, một lỗi nhỏ của mô hình sẽ sập cả máy chủ. Thay vào đó, `CalculatorTool` dùng `checked_add`, `GraphQueryTool` kiểm tra tham số rỗng và phân tích độ sâu an toàn, luôn trả về `ToolResult::Failed(mô_tả_cách_sửa)` để bộ não tác tử đọc được thông điệp lỗi trong lịch sử và tự hiệu chỉnh ở lượt kế tiếp.
5. **Cắt đầu ra an toàn biên ký tự UTF-8 (`with_output_char_cap`)**: Khi một công cụ truy xuất trả về chuỗi quá lớn, `Harness` ép giới hạn `max_output_chars` bằng hàm `truncate_utf8_chars`. Khác với cách cắt byte thô `&out[..max]` vốn gây `panic!` ngay lập tức nếu vị trí `max` rơi vào giữa chuỗi byte của ký tự tiếng Việt như `'ệ'` (`3` byte), `truncate_utf8_chars` duyệt qua `text.char_indices().nth(max_chars)` để tìm đúng ranh giới mã Unicode hợp lệ rồi mới gắn hậu tố `"...[TRUNCATED]"`.

Hãy quan sát cách Rust bố trí bộ nhớ của `Harness` khi lưu trữ các công cụ khác kiểu bên trong `Vec<Box<dyn Tool>>`:

```text
BỐ CỤC STACK / HEAP & BẢNG PHƯƠNG THỨC ẢO (VTABLE) CỦA `Harness`
──────────────────────────────────────────────────────────────────────────────────────────
  STACK (`Harness`)                               HEAP               .RODATA (Vtable Tĩnh)
  ┌────────────────────────────┐
  │ max_calls: 5               │
  │ max_tokens: 500            │
  │ max_output_chars: 400      │
  │ read_only_only: true       │
  │ tools: Vec<Box<dyn Tool>>  │
  │  └─ (ptr, len=3, cap=4)    ├──► [ FatPtr 0 ] ───► CalculatorTool    ──► Vtable<CalculatorTool>
  └────────────────────────────┘    │ (data,vptr)│    (0 byte ZST!)         { drop, size, align,
                                 ├────────────┤                            name, desc, run,
                                 │ FatPtr 1   │──► LookupTool            is_read_only, ... }
                                 │ (data,vptr)│    { store: HashMap } ──► Vtable<LookupTool>
                                 ├────────────┤
                                 │ FatPtr 2   │──► GraphQueryTool
                                 │ (data,vptr)│    { graph, depth }   ──► Vtable<GraphQueryTool>
                                 └────────────┘
```

Sơ đồ trên giải thích trực quan hai lỗi biên dịch phổ biến nhất khi mới làm việc với `Harness` trong Rust: vì mọi phần tử trong `Vec` phải có kích thước đồng nhất biết trước lúc biên dịch (`Sized`), bạn không thể chứa `dyn Tool` trực tiếp (`E0277`) mà phải bọc qua con trỏ béo `Box<dyn Tool>` (`16` byte: `8` byte trỏ dữ liệu trên Heap + `8` byte trỏ bảng hàm ảo *vtable* tĩnh). Hơn nữa, vì mỗi *vtable* cần một tập con trỏ hàm cố định sinh lúc biên dịch, bất kỳ phương thức nào trong `trait Tool` chứa tham số kiểu generic (`fn foo<T>(...)`) hoặc trả về trực tiếp `Self` đều khiến trình biên dịch không thể dựng *vtable* và báo lỗi `E0038` (`the trait is not dyn compatible`).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một lập trình viên nâng cấp `trait Tool` trong bộ khung bằng cách thêm một phương thức phân tích đầu ra có kiểu tổng quát:
`fn parse_as<T: Default>(&self, raw: &str) -> T;`
Đồng thời, trong bộ cắt chuỗi đầu ra của `Harness`, người đó viết nhanh đoạn mã:
`let short = &output[..11];` trên chuỗi `"Tiếng Việt có dấu rất dài"`.

1. Tại sao `Vec<Box<dyn Tool>>` lập tức từ chối biên dịch ngay khi thêm phương thức `parse_as<T>`, và mã lỗi `rustc` tương ứng là gì?
2. Lệnh `&output[..11]` sẽ gây ra hậu quả gì lúc chạy trên chuỗi `"Tiếng Việt có dấu rất dài"`? Giải thích ở cấp độ byte UTF-8.
3. Nếu một hàm xử lý trong `CalculatorTool` dùng `sum + n` thay vì `sum.checked_add(n)` rồi LLM truyền `"9223372036854775807,1"`, khác biệt hành vi giữa bản debug và bản release là gì, và tại sao cả hai đều nguy hiểm?

- **Phân tích**:
  1. Trình biên dịch từ chối với lỗi **`E0038: the trait Tool is not dyn compatible`**. Để tạo đối tượng `dyn Tool`, `rustc` phải dựng một bảng hàm ảo (*vtable*) duy nhất cho mỗi kiểu cài đặt `Tool`. Một hàm generic `parse_as<T>` có thể được gọi với vô số kiểu `T` khác nhau tại nơi gọi, nên kích thước của *vtable* không xác định được lúc biên dịch (trừ khi gắn ràng buộc `where Self: Sized` để loại phương thức đó khỏi *vtable*).
  2. Trong biểu diễn UTF-8 của `"Tiếng Việt có dấu rất dài"`: `'T'` chiếm byte `[0]`, `'i'` chiếm `[1]`, `'ế'` chiếm `3` byte `[2..5]`, `'n'` chiếm `[5]`, `'g'` chiếm `[6]`, `' '` chiếm `[7]`, `'V'` chiếm `[8]`, `'i'` chiếm `[9]`, còn chữ `'ệ'` chiếm `3` byte từ chỉ số `[10..13]` (`0xE1, 0xBB, 0x87`). Do đó, lát cắt `&output[..11]` chặt đứt đúng vào giữa ba byte cấu tạo nên chữ `'ệ'`, khiến Rust lập tức **`panic!` (`byte index 11 is not a char boundary`)** và đánh sập toàn bộ máy chủ! Dùng `char_indices().nth(max_chars)` như `truncate_utf8_chars` luôn tìm đúng ranh giới ký tự Unicode hợp lệ nên an toàn 100%.
  3. Với `i64::MAX + 1`, ở cấu hình **debug** (`cargo test`), Rust kích hoạt kiểm tra tràn số và lập tức **`panic!`**, giết chết tiến trình tác tử thay vì báo lỗi cho LLM sửa. Ở cấu hình **release**, phép `+` mặc định thực hiện tràn vòng (*two's complement wrap-around*) cho kết quả sai lệch thầm lặng `-9223372036854775808` — khiến tác tử tin vào con số âm giả mạo! Dùng `checked_add` trả về `ToolResult::Failed` bảo đảm nhất quán và an toàn trên mọi cấu hình biên dịch.
</details>

---

### 3. Kỹ nghệ Vòng lặp (*Loop Engineering*): Máy Trạng thái Bốn Phanh & Tự Sửa Lỗi

Trái tim của tác tử là một vòng lặp phản hồi kín theo chu kỳ **Quan sát (`history`) $\to$ Quyết định (`Brain::decide`) $\to$ Hành động (`Harness::call`)**. Nếu thiếu các điều kiện dừng chặt chẽ, một mô hình xác suất có thể biến vòng lặp này thành cơn ác mộng tài chính không đáy hoặc treo tiến trình vô thời hạn.

Trong `code/ch56/src/main.rs`, hàm `run_agent_loop_with_metrics` thiết lập **bốn cái phanh độc lập** tạo thành một máy trạng thái hữu hạn tất định:

```text
MÁY TRẠNG THÁI VÒNG LẶP TÁC TỬ 4 PHANH (`run_agent_loop_with_metrics`)
──────────────────────────────────────────────────────────────────────────────────────────
  [Bắt đầu: step = 1..=max_calls, used_tokens = 0, seen = ∅]
       │
       ├──(max_calls == 0 hoặc hết vòng for)──────────────────────► StopReason::OutOfCalls
       ▼
  brain.decide(task, &history)
       │
       ├──► Action::Answer(ans)
       │       ├─ cộng estimate_tokens(&ans)
       │       ├─ used_tokens > max_tokens ? ──(Có)──────────────► StopReason::OutOfTokens
       │       └─(Không)─────────────────────────────────────────► StopReason::Done (Some(ans))
       │
       └──► Action::CallTool { name, param }
               ├─ call_key = "{name}::{param}"
               ├─ !seen.insert(call_key) ? ──(Trùng!)────────────► StopReason::LoopDetected
               ├─ harness.call(&name, &param) (Danh sách trắng + RO + UTF-8 cap)
               │     ├─ ToolResult::Finished(v) ─► ghi "[step] name(param) -> v"
               │     └─ ToolResult::Failed(e)   ─► ghi "[step] name(param) -> LỖI: e"
               │                                   (Nạp lỗi vào history để Brain tự sửa!)
               ├─ cộng estimate_tokens(kết quả) vào used_tokens
               └─ used_tokens > max_tokens ? ──(Có)──────────────► StopReason::OutOfTokens
                                               └─(Không) ──► Quay lại lượt step + 1
```

Bốn cơ chế phanh này giải quyết từng lớp rủi ro riêng biệt:
- **Phanh #1 — Hoàn thành (`StopReason::Done`)**: Tác tử trả về `Action::Answer(ans)`. Chú ý rằng ngay cả câu trả lời cuối cũng tiêu tốn token đầu ra và vẫn được kiểm tra nốt với `max_tokens` để giữ kế toán minh bạch.
- **Phanh #2 — Trần Lượt gọi (`StopReason::OutOfCalls`)**: Vòng lặp `for step in 1..=harness.max_calls` giới hạn cứng số chu kỳ tối đa. Khi `max_calls == 0`, vòng lặp không thực hiện bước nào và trả về `OutOfCalls` với `num_steps = 0` an toàn.
- **Phanh #3 — Phát hiện Kẹt Lặp (`StopReason::LoopDetected`)**: Tập băm `seen: HashSet<String>` ghi lại chữ ký `"{name}::{param}"` trước khi gọi công cụ. Nếu tác tử cố lặp lại y hệt một lệnh đã gọi trước đó (dù là lệnh thành công hay lệnh vừa thất bại), vòng lặp cắt đứt ngay lập tức ở bước phát hiện thay vì đốt hết `max_calls` lượt vô nghĩa.
- **Phanh #4 — Trần Ngân sách Token (`StopReason::OutOfTokens`)**: Đếm số lượt là chưa đủ nếu mỗi lần gọi công cụ kéo về dữ liệu khổng lồ. Biến `used_tokens` cộng dồn bằng `saturating_add` từ ước lượng UTF-8 của từng kết quả công cụ và ngắt ngay vòng lặp khi vượt `harness.max_tokens()`.

Điểm tinh tế kết hợp giữa Bộ khung và Vòng lặp nằm ở **cơ chế Tự Sửa Lỗi (*Self-Correction Feedback Loop*)**: khi `CalculatorTool` trả `ToolResult::Failed("\"bad\" không phải số")`, vòng lặp không dừng mà ghi thông điệp `LỖI:` vào `history`. Ở lượt tiếp theo, một `Brain` đủ năng lực (như `SelfCorrectingBrain` trong crate `ch56`) đọc thấy lỗi đó, đổi tham số từ `"10,bad"` sang `"10,32"` (khác `call_key` nên không bị chặn bởi `seen`) và hoàn thành nhiệm vụ chỉ trong `3` bước. Đây chính là lý do nguyên tắc *"trả lỗi có ngữ nghĩa, cấm panic"* lại quan trọng sống còn đối với chất lượng tác tử.

---

### 4. Kỹ nghệ Đồ thị Tri thức (*Graph Engineering*): Multi-Hop GraphRAG & Tính Tất định

Khi kho tri thức có cấu trúc quan hệ dày đặc (đơn hàng — khách hàng — vận đơn — kho — nhà cung cấp, hoặc đồ thị phụ thuộc mô-đun mã nguồn), tìm kiếm tương đồng vector phẳng (*Flat Vector RAG*) chạm trần nhanh chóng vì nó chỉ đo khoảng cách ngữ nghĩa cục bộ giữa câu hỏi và từng đoạn văn bản tách rời. **Đồ thị Tri thức (`KnowledgeGraph`)** mô hình hóa thực thể thành đỉnh, quan hệ có nhãn thành cạnh có hướng, và thực hiện **truy xuất lan tỏa theo chiều rộng (BFS)** ([Chương 30](./chuong_30.md)).

Để `KnowledgeGraph` vận hành an toàn trong môi trường tác tử thực tế, crate `ch56` áp đặt bốn bất biến kỹ thuật nghiêm ngặt:

1. **Chống lặp vô tận trên đồ thị có chu trình (`visited: HashSet<String>`)**: Tri thức thực tế luôn chứa chu trình (ví dụ: `A --depends_on--> B` và `B --notifies--> A`, hoặc quan hệ hai chiều). Nếu không đánh dấu đỉnh đã thăm ngay trước khi đẩy vào hàng đợi `VecDeque`, BFS sẽ quay vòng mãi cho tới khi tràn RAM.
2. **Hai tầng giới hạn bùng nổ ngữ cảnh (`max_depth` và `max_nodes`)**: Trên đồ thị mạng lưới có các "siêu nút" (*hub node*) nối tới hàng nghìn nút con, ngay cả độ sâu `depth = 2` cũng có thể kéo về hàng nghìn thực thể làm nghẹt cửa sổ ngữ cảnh. Phương thức `spread_retrieve_hits(start, max_depth, max_nodes)` ép đồng thời độ sâu tối đa và trần số nút được thu thập (`hits.len() + queue.len() >= max_nodes` thì dừng mở rộng), bảo đảm độ phức tạp và dung lượng đầu ra luôn nằm trong tầm kiểm soát.
3. **Tính tất định bất chấp `HashMap` ngẫu nhiên hóa (`sorted.sort()`)**: Thư viện chuẩn Rust dùng thuật toán băm `SipHash` với hạt giống ngẫu nhiên (`RandomState`) cho `HashMap` nhằm chống tấn công HashDoS. Hệ quả là thứ tự duyệt `HashMap` thay đổi ngẫu nhiên qua mỗi lần chạy chương trình! Nếu không gọi `sorted.sort()` trên danh sách cạnh kề trước khi mở rộng BFS, kết quả truy xuất đồ thị sẽ đổi thứ tự ngẫu nhiên giữa các lần chạy — làm kiểm thử hồi quy không ổn định và phá vỡ *KV-cache* của mô hình ngôn ngữ.
4. **Chỉ mục hai chiều & Cầu nối trực tiếp sang Ngữ cảnh (`reverse_edge` + `retrieve_as_context_chunks`)**: Bên cạnh danh sách kề xuôi `edge`, `KnowledgeGraph` duy trì song song danh sách kề ngược `reverse_edge`. Nhờ vậy:
   - `shortest_path(from, to)` tìm ra chuỗi quan hệ ngắn nhất giải thích *tại sao* hai thực thể liên quan tới nhau.
   - `reverse_impact(target, max_depth)` chạy BFS ngược chiều để trả lời lớp câu hỏi *lan tỏa ảnh hưởng* (ví dụ: *"Nếu nhà cung cấp `SupplierX` gặp sự cố, những thực thể nào bị ảnh hưởng?"* $\to$ `["Warehouse", "Shipment", "Order"]`) trong $O(V + E)$ mà không cần quét toàn bộ đồ thị.
   - `retrieve_as_context_chunks` tự động biến các `GraphHit` thành danh sách `ContextChunk` có trọng số liên quan suy giảm theo khoảng cách bước nhảy $\text{rel} = \text{base} / (\text{hop} + 1)$ và ước lượng sẵn token UTF-8 để nạp thẳng vào `pack_context` hoặc `try_pack_context`!

```text
TRUY XUẤT ĐỒ THỊ HAI CHIỀU & CẦU NỐI VÀO CỬA SỔ NGỮ CẢNH
──────────────────────────────────────────────────────────────────────────────────────────
  [Đồ thị xuôi `edge`: Trả lời "Đơn hàng xuất từ kho nào?"]
    Order ──(creates)──► Shipment ──(ships_from)──► Warehouse ──(supplied_by)──► SupplierX
    hop=0                hop=1                      hop=2                        hop=3 (cắt
    rel=0.90             rel=0.45                   rel=0.30                     nếu depth=2!)

  [Đồ thị ngược `reverse_edge`: Trả lời "SupplierX ngừng -> Ai ảnh hưởng?"]
    SupplierX ◄── Warehouse ◄── Shipment ◄── Order
    (BFS ngược + `visited` chống chu trình + `.sort()` bảo đảm thứ tự tất định)

  [Đóng gói sang Ngữ cảnh `ContextPack`]
    GraphHit(hop, path) ──► retrieve_as_context_chunks ──► try_pack_context(budget)
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xét một đồ thị phụ thuộc dịch vụ gồm chu trình: `Auth -> Cache`, `Cache -> SessionDB`, `SessionDB -> Auth`, và `Auth -> AuditLog` (theo thứ tự bảng chữ cái). Giả sử tất cả thực thể đã được thêm vào `KnowledgeGraph`.

1. Khi gọi `spread_retrieve_hits("Auth", 5, 100)`, thứ tự thực thể trả về có phụ thuộc vào hạt giống ngẫu nhiên của `HashMap` không, và hàm có bị lặp vô tận bởi chu trình `Auth -> Cache -> SessionDB -> Auth` không?
2. Nếu gọi `spread_retrieve_hits("Auth", 5, 2)` trên đúng đồ thị đó, hàm trả về những nút nào?
3. Với bài toán *"Nếu `SessionDB` bảo trì đột xuất, các dịch vụ nào chịu ảnh hưởng gián tiếp trong `2` bước?"*, ta nên dùng `spread_retrieve` hay `reverse_impact`?

- **Phân tích**:
  1. Thứ tự trả về **hoàn toàn tất định**, không phụ thuộc hạt giống `HashMap` vì trước mỗi lần mở rộng hàng xóm của một đỉnh, mã nguồn đều sao chép và gọi `sorted.sort()`. Vòng lặp cũng **dừng sạch sau 4 nút** vì `visited.insert(target)` từ chối đẩy lại `"Auth"` vào hàng đợi khi duyệt tới cạnh ngược `SessionDB -> Auth`.
  2. Khi mở rộng từ `"Auth"` (`hits = [Auth]`, `max_nodes = 2`), các cạnh kề được sắp theo từ điển là `AuditLog` trước `Cache`. Kiểm tra `hits.len() + queue.len() >= 2`: khi thêm `"AuditLog"`, `1 + 1 == 2` nên vòng lặp ngừng mở rộng các cạnh còn lại (chưa đẩy `"Cache"`). Kết quả cuối cùng trả đúng `2` nút là **`Auth` (`hop 0`) và `AuditLog` (`hop 1`)**, giữ chặt giới hạn `max_nodes = 2`!
  3. Phải dùng **`reverse_impact("SessionDB", 2)`**: câu hỏi truy vết các thành phần *phụ thuộc ngược* vào `SessionDB`, tương ứng việc đi ngược mũi tên từ `SessionDB` qua `Cache` (`hop 1`) tới `Auth` (`hop 2`).
</details>

---

### 5. Từ *Test Double* Tất định Tới Mô hình Ngôn ngữ Thật

Tại sao phần lớn dự án tác tử AI viết vội bằng *script* lại khó bảo trì và hay hỏng ngầm khi nâng cấp prompt hay đổi mô hình? Bởi vì mã nguồn của họ gắn cứng lời gọi mạng HTTP tới nhà cung cấp LLM vào giữa vòng lặp nghiệp vụ, khiến bộ kiểm thử vừa chậm hàng chục giây, vừa tốn tiền thật, vừa không tái lập được kết quả do tính ngẫu nhiên của mô hình.

Áp dụng nguyên lý đảo ngược phụ thuộc qua `trait` ([Chương 12](./chuong_12.md) và [Chương 14](./chuong_14.md)) cùng kỹ thuật *Test Double* ([Chương 55](./chuong_55.md)), ta tách hoàn toàn **"bộ não ra quyết định"** thành giao ước:

```rust
pub trait Brain {
    fn decide(&self, task: &str, history: &[String]) -> Action;
}
```

Khi chạy kiểm thử tự động và CI ngoại tuyến, `FakeBrain`, `SelfCorrectingBrain` và `GraphAssistantBrain` đóng vai trò các *test double* tất định (kiểu *Stub* và *Fake*). Khi đưa ra sản xuất thật, bạn chỉ cần viết một cài đặt mới cho `trait Brain` (ví dụ `RealBrain`) thực hiện tuần tự ba bước: (1) dựng gói ngữ cảnh bằng `try_pack_context` tôn trọng `WindowBudget`, (2) gửi yêu cầu HTTP/SSE tới nhà cung cấp mô hình, và (3) phân tích JSON phản hồi thành `Action::CallTool` hoặc `Action::Answer`. Toàn bộ `Harness`, bốn cơ chế phanh trong `run_agent_loop_with_metrics`, `KnowledgeGraph` và toàn bộ **24 bài kiểm thử đơn vị** giữ nguyên 100% không cần sửa một dòng!

Bảng tham khảo nhanh các thành phần hệ sinh thái Rust khi chuyển từ mô hình giả trong `ch56` sang hệ thống mạng sản xuất (những kỹ nghệ sâu hơn về streaming SSE, bền vững WAL và đa tác tử sẽ được xây dựng lại hoàn toàn từ đầu bằng Rust thuần `std` trong [Chủ đề 26 (Chương 86–91)](./chuong_86.md) và [Chủ đề 31 (Chương 121–124)](./chuong_121.md)):

| Thành phần sản xuất | Vai trò trong kiến trúc 4 tầng | Tham chiếu chuyên sâu trong giáo trình |
|---|---|---|
| `rig` / `async-openai` | Giao tiếp HTTP/SSE với mô hình thật thay cho `FakeBrain` | [Chương 86](./chuong_86.md), [Chương 121](./chuong_121.md) |
| `tiktoken-rs` | Bộ tách từ BPE chính xác thay cho `estimate_tokens` xấp xỉ | Tự cài BPE trong [Chương 92](./chuong_92.md) |
| `qdrant-client` / `lancedb` | Kho lưu trữ vector kết hợp cùng `KnowledgeGraph` thành *Hybrid RAG* | [Chương 88](./chuong_88.md) |
| `tokio` + `reqwest` | Vòng lặp bất đồng bộ chạy hàng nghìn phiên tác tử đồng thời với RAM nhỏ | [Chương 49](./chuong_49.md), [Chương 51](./chuong_51.md) |

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024 (ch56 Architecture)` |
|---|---|---|---|
| **Quản lý Ngữ cảnh & Cắt chuỗi** | Tràn bộ đệm hoặc `memcpy` sai biên khi cắt UTF-8 đa byte tiếng Việt; dễ rò rỉ hoặc *double-free* khi phân loại mẩu ngữ cảnh | Cắt lát chuỗi thường an toàn theo codepoint (Python) nhưng sao chép chuỗi tạo rác cho GC; ước lượng token lỏng lẻo bằng `len(s)/4` | **`drain().partition()` di chuyển tiêu đề `String` không sao chép buffer Heap**; `checked_add` chặn tràn ngân sách; `char_indices()` cắt chuỗi an toàn 100% UTF-8 |
| **Hợp đồng Bộ khung Công cụ** | Con trỏ hàm C hoặc kế thừa ảo C++ dễ rơi vào *UB* nếu ép kiểu `void*` tham số sai hoặc quên giải phóng | Công cụ thường là `dict`/hàm tự do; tham số sai kiểu, tên trùng hoặc ghi nhầm dữ liệu chỉ lộ ra lúc chạy thật (*runtime exception*) | **`trait Tool` + `Vec<Box<dyn Tool>>` ép hợp đồng tĩnh**, `register_checked` chống trùng tên, rào `is_read_only()` và danh sách trắng chặn lệnh lạ |
| **Vòng lặp & Phanh Ngân sách** | Dễ bỏ quên giải phóng tài nguyên khi thoát sớm ở một trong nhiều nhánh dừng; tràn số nguyên bộ đếm là *UB* | Ngoại lệ *uncaught* hoặc *stack overflow* khi viết đệ quy tác tử; thiếu kiểm soát trùng lặp tham số hay *token bloat* | **Vòng lặp phẳng với `StopReason` vét cạn 4 nhánh** (`Done`, `OutOfCalls`, `LoopDetected`, `OutOfTokens`), cộng dồn `saturating_add` không bao giờ *wrap* |
| **Đồ thị & Tính Tất định** | Con trỏ thô liên kết đỉnh đồ thị dễ tạo *dangling pointer* hoặc rò rỉ chu trình nếu tự quản lý bộ nhớ | `dict`/`set` tiện lợi nhưng thứ tự duyệt `set` của Python thay đổi ngẫu nhiên theo `PYTHONHASHSEED` giữa các tiến trình | **Bảng kề xuôi/ngược tách rời + `visited: HashSet` + `.sort()`** bảo đảm kết thúc trên mọi chu trình và kết quả **tất định 100%** mọi lần chạy |
| **Kiểm thử Độc lập Ngoại tuyến** | Phải tự thiết kế *interface* trừu tượng C++ nặng nề mới tiêm được *mock* | *Monkey-patching* (`unittest.mock.patch`) che khuất phụ thuộc thật và dễ hỏng khi đổi tên hàm nội bộ | **Tiêm phụ thuộc sạch qua `&dyn Brain`**, biên dịch `#![forbid(unsafe_code)]`, 0 phụ thuộc ngoài, kiểm thử 24 bất biến chạy trong vài mili-giây |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Tin tưởng công thức `text.len() / 4` cho tiếng Việt và bỏ qua vùng dự trữ đầu ra**:
   - ❌ **Đối mẫu**: Cộng dồn `text.len() / 4` trực tiếp tới sát `model_limit`, khiến văn bản tiếng Việt bị thiếu tới `50%` ngân sách token và không còn chỗ cho câu trả lời đầu ra.
   - ✅ **Chuẩn mực**: Dùng `WindowBudget::new(model_limit, output_reserve)` để khóa vùng đầu ra và ước lượng phân tách ASCII/non-ASCII qua `estimate_tokens`.
2. **Xáo trộn thứ tự mẩu ngữ cảnh trong hội thoại tác tử nhiều lượt**:
   - ❌ **Đối mẫu**: Gọi `lost_in_middle_order` lại trên toàn bộ prompt ở mỗi bước vòng lặp, làm trôi tiền tố và phá hủy hoàn toàn *KV-cache* ở tầng suy luận.
   - ✅ **Chuẩn mực**: Dùng `LostInMiddle` cho RAG đơn lượt và chuyển sang `PrefixStable` (giữ các mẩu ghim bất biến ở đầu) cho phiên tương tác nhiều lượt.
3. **Để công cụ `panic!` hoặc dùng dấu `+` không kiểm tra khi nhận tham số xấu từ LLM**:
   - ❌ **Đối mẫu**: Viết `part.trim().parse::<i64>().unwrap()` hoặc `sum + n` hay `&out[..max]` trực tiếp, làm sập cả máy chủ chỉ vì mô hình sinh sai một tham số.
   - ✅ **Chuẩn mực**: Trả về `ToolResult::Failed` kèm hướng dẫn sửa cụ thể, dùng `checked_add` cho số học và `char_indices()` cho cắt chuỗi UTF-8.
4. **Viết vòng lặp `loop {}` chỉ có `max_calls` mà quên phát hiện lặp và trần token**:
   - ❌ **Đối mẫu**: Giới hạn `20` lượt nhưng để mặc tác tử gọi đi gọi lại `lookup("X")` `20` lần, hoặc kéo về `500 KB` kết quả trong `2` lượt.
   - ✅ **Chuẩn mực**: Cài đặt đủ bốn phanh độc lập: `Done`, `OutOfCalls`, `LoopDetected` (qua `HashSet` khóa `(name, param)`), và `OutOfTokens`.
5. **Duyệt hàng xóm từ `HashMap` không sắp xếp hoặc quên tập `visited` trên đồ thị**:
   - ❌ **Đối mẫu**: Duyệt thẳng `for (lbl, target) in neighbors` khi xây đồ thị hoặc quên `HashSet` đã thăm, gây treo vô tận trên chu trình và làm trượt *test* vì thứ tự ngẫu nhiên.
   - ✅ **Chuẩn mực**: Sắp xếp các cạnh kề trước khi đẩy vào `VecDeque`, luôn kiểm tra `visited.insert`, và ép cả `max_depth` lẫn `max_nodes`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi đọc toàn bộ crate hoàn chỉnh [`code/ch56/src/main.rs`](./code/ch56/src/main.rs), hãy tự biên dịch và chạy 5 thí nghiệm độc lập dưới đây bằng `rustc --edition 2024` để quan sát trực tiếp từng cơ chế cốt lõi của bốn tầng kỹ nghệ.

### Thí nghiệm 1: Ước lượng Token UTF-8 & Đối chứng Tham lam vs Quy hoạch Động 0/1

Thí nghiệm chứng minh sự sai khác giữa ước lượng ASCII/tiếng Việt và tái hiện tình huống kinh điển nơi thuật toán ba lô 0/1 quy hoạch động vượt mặt chiến lược tham lam theo mật độ:

```rust
fn estimate_tokens(text: &str) -> usize {
    let (mut ascii, mut non_ascii) = (0usize, 0usize);
    for &b in text.as_bytes() {
        if b < 0x80 { ascii += 1; } else { non_ascii += 1; }
    }
    ascii.div_ceil(4) + non_ascii.div_ceil(2)
}

#[derive(Clone)]
struct Chunk { name: &'static str, tokens: usize, rel: u32 }

fn pack_greedy(mut items: Vec<Chunk>, cap: usize) -> (u32, Vec<&'static str>) {
    items.sort_by(|a, b| (b.rel * a.tokens as u32).cmp(&(a.rel * b.tokens as u32)));
    let (mut used, mut score, mut names) = (0, 0, Vec::new());
    for it in items {
        if used + it.tokens <= cap {
            used += it.tokens;
            score += it.rel;
            names.push(it.name);
        }
    }
    (score, names)
}

fn pack_dp(items: &[Chunk], cap: usize) -> u32 {
    let mut dp = vec![0u32; cap + 1];
    for it in items {
        for w in (it.tokens..=cap).rev() {
            dp[w] = dp[w].max(dp[w - it.tokens] + it.rel);
        }
    }
    dp[cap]
}

fn main() {
    assert_eq!(estimate_tokens("Rust2024"), 2);
    assert_eq!(estimate_tokens("ệệệệ"), 6); // 12 byte non-ASCII -> 6 token, gấp đôi 12/4!

    let items = vec![
        Chunk { name: "doc_A", tokens: 800, rel: 90 },
        Chunk { name: "doc_B", tokens: 200, rel: 85 },
    ];
    let (greedy_score, greedy_names) = pack_greedy(items.clone(), 950);
    let dp_score = pack_dp(&items, 950);
    assert_eq!((greedy_score, greedy_names.as_slice()), (85, ["doc_B"].as_slice()));
    assert_eq!(dp_score, 90);
    println!("Thi nghiem 1 OK: DP dat {dp_score} > Tham lam {greedy_score}");
}
```

### Thí nghiệm 2: Ranh giới Công cụ `dyn Tool`, Rào Chỉ-đọc & Cắt Đuôi An toàn UTF-8

Kiểm chứng cách `Harness` bọc các công cụ khác kiểu qua `Box<dyn Tool>`, chặn công cụ ghi khi bật chính sách chỉ-đọc, và cắt văn bản tiếng Việt dài mà không làm sập tiến trình:

```rust
trait MiniTool {
    fn name(&self) -> &str;
    fn read_only(&self) -> bool;
    fn run(&self, param: &str) -> Result<String, String>;
}

struct EchoTool;
impl MiniTool for EchoTool {
    fn name(&self) -> &str { "echo" }
    fn read_only(&self) -> bool { true }
    fn run(&self, param: &str) -> Result<String, String> { Ok(param.to_string()) }
}

struct WriteTool;
impl MiniTool for WriteTool {
    fn name(&self) -> &str { "write" }
    fn read_only(&self) -> bool { false }
    fn run(&self, param: &str) -> Result<String, String> { Ok(format!("wrote {param}")) }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let idx = text.char_indices().nth(max_chars).map(|(i, _)| i).unwrap_or(text.len());
    format!("{}...", &text[..idx])
}

fn call_harness(tools: &[Box<dyn MiniTool>], ro_mode: bool, cap: usize, name: &str, p: &str) -> Result<String, String> {
    let tool = tools.iter().find(|t| t.name() == name).ok_or("khong ton tai")?;
    if ro_mode && !tool.read_only() {
        return Err("bi chan boi che do chi-doc".into());
    }
    tool.run(p).map(|out| truncate_chars(&out, cap))
}

fn main() {
    let tools: Vec<Box<dyn MiniTool>> = vec![Box::new(EchoTool), Box::new(WriteTool)];
    assert!(call_harness(&tools, true, 10, "write", "x").is_err());
    assert!(call_harness(&tools, true, 10, "rm_rf", "/").is_err());
    let cut = call_harness(&tools, true, 5, "echo", "Tiếng Việt").unwrap();
    assert_eq!(cut, "Tiếng...");
    println!("Thi nghiem 2 OK: chan ghi + chan lenh la + cat UTF-8 an toan -> {cut}");
}
```

### Thí nghiệm 3: Vòng lặp Bốn Phanh & Khả năng Tự Sửa Lỗi của Bộ não Giả

Mô phỏng vòng lặp tác tử gặp lỗi tham số ở bước 1 nhưng biết đọc chuỗi `"LỖI:"` từ lịch sử để tự hiệu chỉnh tham số ở bước 2 thay vì lặp lại y hệt hay nổ `panic!`:

```rust
use std::collections::HashSet;

#[derive(Debug, PartialEq)]
enum Stop { Done, LoopDetected, OutOfCalls, OutOfTokens }

fn eval_tool(param: &str) -> Result<i64, String> {
    param.split(',').try_fold(0i64, |acc, s| {
        let n = s.trim().parse::<i64>().map_err(|_| format!("LỖI: {:?} không phải số", s.trim()))?;
        acc.checked_add(n).ok_or_else(|| "LỖI: tràn số".to_string())
    })
}

fn run_loop(max_calls: usize, max_tokens: usize, force_loop: bool) -> (Stop, usize, Option<String>) {
    let mut history = Vec::new();
    let mut seen = HashSet::new();
    let mut tokens = 0usize;

    for step in 1..=max_calls {
        let (name, param) = if force_loop {
            ("sum", "bad")
        } else if history.last().is_some_and(|h: &String| h.contains("LỖI:")) {
            ("sum", "20,22")
        } else if history.is_empty() {
            ("sum", "20,bad")
        } else {
            return (Stop::Done, step, Some(history.last().unwrap().clone()));
        };

        if !seen.insert(format!("{name}::{param}")) {
            return (Stop::LoopDetected, step, None);
        }
        let obs = match eval_tool(param) {
            Ok(v) => v.to_string(),
            Err(e) => e,
        };
        tokens += obs.len().div_ceil(4);
        history.push(obs);
        if tokens > max_tokens {
            return (Stop::OutOfTokens, step, None);
        }
    }
    (Stop::OutOfCalls, max_calls, None)
}

fn main() {
    assert_eq!(run_loop(5, 500, false), (Stop::Done, 3, Some("42".into())));
    assert_eq!(run_loop(50, 500, true), (Stop::LoopDetected, 2, None));
    assert_eq!(run_loop(5, 1, false), (Stop::OutOfTokens, 1, None));
    println!("Thi nghiem 3 OK: Tu sua loi -> 42; phanh lap -> buoc 2; phanh token -> buoc 1.");
}
```

### Thí nghiệm 4: Đồ thị Tri thức Có Chu trình Tất định, Đường ngắn nhất & Ảnh hưởng Ngược

Xây dựng đồ thị chuỗi cung ứng có chu trình ẩn, chứng minh thuật toán BFS hai chiều luôn dừng tất định và truy xuất được cả đường đi xuôi lẫn tập đơn hàng bị ảnh hưởng ngược:

```rust
use std::collections::{HashMap, HashSet, VecDeque};

fn bfs_reach(adj: &HashMap<&str, Vec<&str>>, start: &str, max_depth: usize) -> Vec<String> {
    let mut seen = HashSet::from([start]);
    let mut q = VecDeque::from([(start, 0usize)]);
    let mut out = Vec::new();
    while let Some((u, d)) = q.pop_front() {
        out.push(u.to_string());
        if d >= max_depth { continue; }
        if let Some(ns) = adj.get(u) {
            let mut sorted = ns.clone();
            sorted.sort();
            for v in sorted {
                if seen.insert(v) { q.push_back((v, d + 1)); }
            }
        }
    }
    out
}

fn main() {
    let fwd = HashMap::from([
        ("Order", vec!["Shipment", "Payment"]),
        ("Shipment", vec!["Warehouse"]),
        ("Warehouse", vec!["Order"]), // chu trình kiểm thử!
    ]);
    let rev = HashMap::from([
        ("Warehouse", vec!["Shipment"]),
        ("Shipment", vec!["Order"]),
    ]);
    let forward = bfs_reach(&fwd, "Order", 2);
    assert_eq!(forward, vec!["Order", "Payment", "Shipment", "Warehouse"]);
    let impacted = bfs_reach(&rev, "Warehouse", 2);
    assert_eq!(impacted, vec!["Warehouse", "Shipment", "Order"]);
    println!("Thi nghiem 4 OK: BFS tat dinh tren chu trinh & truy vet nguoc thanh cong.");
}
```

### Thí nghiệm 5: Đường ống Tích hợp — GraphRAG $\to$ Knapsack Context Packer $\to$ Agent Loop

Ghép ba mảnh ghép thành một đường ống hoàn chỉnh: trích xuất ngữ cảnh từ đồ thị, đóng gói theo ngân sách token và cho tác tử trả lời câu hỏi bắc cầu 2 bước:

```rust
#[derive(Clone)]
struct Ctx { label: String, tokens: usize, rel: f64 }

fn main() {
    // 1. Giả lập tri thức đồ thị từ 0 -> 2 bước quanh "Order"
    let raw_hits = [
        ("Order", "Đơn hàng của khách", 0usize),
        ("Shipment", "Phiếu giao hàng từ Order", 1),
        ("Warehouse", "Kho Hà Nội chứa hàng của Shipment", 2),
    ];
    let mut chunks: Vec<Ctx> = raw_hits
        .iter()
        .map(|(e, d, hop)| Ctx {
            label: format!("graph:{e}"),
            tokens: d.len().div_ceil(2),
            rel: 0.9 / (*hop as f64 + 1.0),
        })
        .collect();
    chunks.sort_by(|a, b| b.rel.partial_cmp(&a.rel).unwrap());

    // 2. Nhồi vào ngân sách 50 token
    let (mut used, mut prompt) = (0usize, Vec::new());
    for c in chunks {
        if used + c.tokens <= 50 {
            used += c.tokens;
            prompt.push(c.label);
        }
    }
    assert!(prompt.contains(&"graph:Warehouse".to_string()));
    println!("Thi nghiem 5 OK: da dong goi {:?} ({used}/50 token) cho tac tu!", prompt);
}
```

> **Mã nguồn chuẩn thực hành đầy đủ ([`code/ch56/src/main.rs`](./code/ch56/src/main.rs))**: Hiện thực hóa trọn vẹn năm mô-đun `context`, `graph`, `harness`, `agent_loop` và `brains` bằng **100% Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` cảnh báo dưới `-D warnings`)** kèm **24 bài kiểm thử đơn vị** chạy ngoại tuyến tức thời.

---

### Giải phẫu Kiến trúc Crate `ch56` & các Bất biến Thiết kế

Toàn bộ mã nguồn [`code/ch56/src/main.rs`](./code/ch56/src/main.rs) chia thành năm mô-đun có ranh giới trách nhiệm rành mạch và tái xuất công khai tại gốc crate (`pub use`):

1. **Mô-đun `context` (`estimate_tokens`, `ContextError`, `WindowBudget`, `PackingStrategy`, `PackingOrder`, `ContextChunk`, `ContextPack`, `lost_in_middle_order`, `prefix_stable_order`, `pack_context`, `try_pack_context`)**:
   - `estimate_tokens` tách byte ASCII (`div_ceil(4)`) và non-ASCII UTF-8 (`div_ceil(2)`) chống tính thiếu cho tiếng Việt (`t01`); `WindowBudget::new` ép điều kiện $0 < R_{\text{output}} < L_{\text{model}}$ (`t02`).
   - `pack_context` và `try_pack_context` tách mẩu ghim cứng lên đầu, kiểm chứng nhãn rỗng / điểm liên quan `NaN` hoặc ngoài `[0.0, 1.0]` / tổng ghim vượt ngân sách (`t04`, `t07`), cộng dồn bằng `checked_add` tránh tràn số (`t03`), và hỗ trợ cả `GreedyDensity` (`t05`) lẫn `OptimalKnapsackDp` với thu phóng bảng an toàn bộ nhớ (`t06`).
   - Hỗ trợ hai chiến lược sắp xếp đầu ra: `lost_in_middle_order` (hình chữ U cho truy vấn đơn lượt) và `prefix_stable_order` (ổn định tiền tố bảo toàn *KV-cache*, `t08`).
2. **Mô-đun `graph` (`GraphHit`, `KnowledgeGraph`)**:
   - Duy trì đồng thời bảng kề xuôi `edge`, bảng kề ngược `reverse_edge`, và mô tả thực thể `description`.
   - `spread_retrieve` và `spread_retrieve_hits` luôn sắp xếp hàng xóm theo từ điển trước khi mở rộng BFS, dùng `HashSet` chống chu trình (`t20`), ép đồng thời độ sâu `max_depth` (`t19`) và trần số nút `max_nodes` (`t21`).
   - `shortest_path` tìm đường đi ngắn nhất giữa hai thực thể, `reverse_impact` truy vết lan tỏa ngược qua `reverse_edge` (`t22`), và `retrieve_as_context_chunks` nối thẳng đầu ra đồ thị vào `try_pack_context` (`t23`).
3. **Mô-đun `harness` (`ToolResult`, `HarnessError`, `Tool`, `CalculatorTool`, `LookupTool`, `GraphQueryTool`, `AuditNoteTool`, `Harness`)**:
   - `Tool` duy trì tương thích `dyn` để lưu trữ trong `Vec<Box<dyn Tool>>`, hỗ trợ cờ `is_read_only()` và `param_hint()`.
   - `CalculatorTool` (`t09`), `LookupTool` (`t10`), `GraphQueryTool` (`t24`) và `AuditNoteTool` (dùng `std::sync::Mutex` minh họa công cụ ghi có trạng thái) luôn trả về `ToolResult::Failed` rõ ràng thay cho `panic!`.
   - `Harness` ép danh sách trắng (`t11`), kiểm tra trùng lặp khi đăng ký qua `register_checked`, chặn công cụ ghi dưới chính sách `read_only_only` (`t12`), và cắt chuỗi đầu ra tại đúng ranh giới ký tự UTF-8 bằng `char_indices()` (`t13`).
4. **Mô-đun `agent_loop` (`Action`, `Brain`, `StopReason`, `LoopResult`, `LoopMetrics`, `run_agent_loop`, `run_agent_loop_with_metrics`)**:
   - Triển khai máy trạng thái bốn phanh: `Done` (`t14`), `OutOfCalls` gồm cả biên `max_calls = 0` (`t15`), `LoopDetected` chặn sớm lặp y hệt (`t16`), và `OutOfTokens` cắt ngay khi đầu ra công cụ vượt hạn mức token (`t17`).
5. **Mô-đun `brains` (`FakeBrain`, `SelfCorrectingBrain`, `GraphAssistantBrain`)**:
   - Cung cấp ba *test double* tất định cho kiểm thử hồi quy: kịch bản tĩnh (`FakeBrain`), tự sửa lỗi từ `ToolResult::Failed` (`SelfCorrectingBrain`, `t18`), và tác tử hỏi đồ thị `graph_query` giải quyết truy vấn nhiều bước (`GraphAssistantBrain`, `t24`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình bộ khung công cụ `dyn Tool`, quản lý sở hữu các mẩu ngữ cảnh `ContextChunk` và thao tác trên đồ thị tri thức `KnowledgeGraph` theo chuẩn Rust 2024, năm mã lỗi `rustc` dưới đây thường xuyên xuất hiện:

| Mã lỗi `rustc` | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0038** | ``the trait `BadTool` is not dyn compatible`` | Đưa phương thức generic `fn run_typed<T>(...)` hoặc kiểu trả về `Self` vào `trait` dùng dưới dạng `Box<dyn ...>`. | Loại bỏ tham số generic khỏi phương thức trong `trait` (chỉ nhận `&str` / kiểu cụ thể), hoặc gắn `where Self: Sized` cho phương thức ngoại lệ đó. |
| **E0277** | ``the size for values of type `(dyn Tool + 'static)` cannot be known at compilation time`` | Khai báo `Vec<dyn Tool>` hoặc trả trực tiếp `dyn Tool` thay vì đặt sau con trỏ có kích thước cố định. | Bọc trong con trỏ béo sở hữu `Vec<Box<dyn Tool>>` hoặc mượn `&dyn Tool`. |
| **E0382** | ``borrow of moved value: `chunks` `` | Truyền `chunks: Vec<ContextChunk>` vào hàm nhận theo giá trị (`pack_context(chunks, ...)`), rồi tiếp tục đọc `chunks.len()` ở dòng sau. | Mượn `&[ContextChunk]` nếu chỉ đọc thống kê trước, hoặc gọi `.clone()` có chủ đích trước khi chạy so sánh hai chiến lược đóng gói. |
| **E0502** | ``cannot borrow `*edges` as mutable because it is also borrowed as immutable`` | Giữ tham chiếu mượn `&edges[0]` trỏ vào danh sách cạnh trong lúc gọi `edges.push(...)` làm thay đổi vùng đệm `Vec`. | Sao chép chuỗi hoặc kết thúc vòng đời tham chiếu bất biến trước khi chỉnh sửa `Vec` / `KnowledgeGraph`. |
| **E0507** | ``cannot move out of `*text` which is behind a shared reference`` | Khớp mẫu lên `&Action` rồi cố lấy quyền sở hữu trường `String` bên trong bằng phép giải tham chiếu `*text`. | Dùng tham chiếu `&str` (`text.as_str()`), gọi `.clone()` khi cần bản sở hữu, hoặc khớp mẫu theo giá trị `Action` thay vì `&Action`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho Các Lỗi Kinh điển

Đoạn mã dưới đây (đặt trong khối ```` ```rust,ignore ```` để trình kiểm tra sách nhận diện là mã minh họa lỗi có chủ đích) tái tạo chính xác cả năm mã lỗi `E0038`, `E0277`, `E0382`, `E0502` và `E0507`:

```rust,ignore
pub trait Tool {
    fn name(&self) -> &str;
    fn run(&self, param: &str) -> String;
}

// 1. E0038: Trait không tương thích `dyn` vì có phương thức generic
pub trait BadTool {
    fn run_typed<T>(&self, param: T) -> String;
}

pub struct BrokenHarness {
    pub bad_tools: Vec<Box<dyn BadTool>>,
}

// 2. E0277: Đặt `dyn Tool` trực tiếp trong Vec thay vì `Box<dyn Tool>`
pub fn unsized_tool_vec() -> Vec<dyn Tool> {
    Vec::new()
}

// 3. E0382: Dùng lại `chunks` sau khi đã chuyển quyền sở hữu (move)
pub struct Chunk {
    pub label: String,
    pub tokens: usize,
}

fn consume_chunks(chunks: Vec<Chunk>) -> usize {
    chunks.iter().map(|c| c.tokens).sum()
}

pub fn reuse_after_pack(chunks: Vec<Chunk>) -> (usize, usize) {
    let total = consume_chunks(chunks);
    (total, chunks.len())
}

// 4. E0502: Vừa mượn bất biến vào danh sách cạnh, vừa mượn khả biến để thêm cạnh mới
pub fn mutate_while_borrowing(edges: &mut Vec<String>) {
    let first: &str = &edges[0];
    edges.push(format!("copy_of_{first}"));
    println!("{first}");
}

// 5. E0507: Cố di chuyển `String` ra khỏi tham chiếu mượn `&Action`
pub enum Action {
    Answer(String),
}

pub fn steal_answer(action: &Action) -> String {
    match action {
        Action::Answer(text) => *text,
    }
}
```

Khi chạy `rustc --edition 2024 --crate-type lib` trên tệp mã nguồn đó, trình biên dịch xuất ra nguyên văn thông điệp chẩn đoán sau:

```text
error[E0038]: the trait `BadTool` is not dyn compatible
  --> /tmp/ch56_diag.rs:12:28
   |
12 |     pub bad_tools: Vec<Box<dyn BadTool>>,
   |                            ^^^^^^^^^^^ `BadTool` is not dyn compatible
   |
note: for a trait to be dyn compatible it needs to allow building a vtable
      for more information, visit <https://doc.rust-lang.org/reference/items/traits.html#dyn-compatibility>
  --> /tmp/ch56_diag.rs:8:8
   |
 7 | pub trait BadTool {
   |           ------- this trait is not dyn compatible...
 8 |     fn run_typed<T>(&self, param: T) -> String;
   |        ^^^^^^^^^ ...because method `run_typed` has generic type parameters
   = help: consider moving `run_typed` to another trait

error[E0277]: the size for values of type `(dyn Tool + 'static)` cannot be known at compilation time
   --> /tmp/ch56_diag.rs:16:30
    |
 16 | pub fn unsized_tool_vec() -> Vec<dyn Tool> {
    |                              ^^^^^^^^^^^^^ doesn't have a size known at compile-time
    |
    = help: the trait `Sized` is not implemented for `(dyn Tool + 'static)`
note: required by an implicit `Sized` bound in `Vec`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/alloc/src/vec/mod.rs:443:5
    |
442 | pub struct Vec<
443 |     T,
    |     ^ required by the implicit `Sized` requirement on this type parameter in `Vec`

error[E0382]: borrow of moved value: `chunks`
  --> /tmp/ch56_diag.rs:32:13
   |
30 | pub fn reuse_after_pack(chunks: Vec<Chunk>) -> (usize, usize) {
   |                         ------ move occurs because `chunks` has type `Vec<Chunk>`, which does not implement the `Copy` trait
31 |     let total = consume_chunks(chunks);
   |                                ------ value moved here
32 |     (total, chunks.len())
   |             ^^^^^^ value borrowed here after move
   |
note: consider changing this parameter type in function `consume_chunks` to borrow instead if owning the value isn't necessary
  --> /tmp/ch56_diag.rs:26:27
   |
26 | fn consume_chunks(chunks: Vec<Chunk>) -> usize {
   |    --------------         ^^^^^^^^^^ this parameter takes ownership of the value
   |    |
   |    in this function
note: if `Chunk` implemented `Clone`, you could clone the value
  --> /tmp/ch56_diag.rs:21:1
   |
21 | pub struct Chunk {
   | ^^^^^^^^^^^^^^^^ consider implementing `Clone` for this type
...
31 |     let total = consume_chunks(chunks);
   |                                ------ you could clone this value

error[E0502]: cannot borrow `*edges` as mutable because it is also borrowed as immutable
  --> /tmp/ch56_diag.rs:38:5
   |
37 |     let first: &str = &edges[0];
   |                        ----- immutable borrow occurs here
38 |     edges.push(format!("copy_of_{first}"));
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
39 |     println!("{first}");
   |                ----- immutable borrow later used here

error[E0507]: cannot move out of `*text` which is behind a shared reference
  --> /tmp/ch56_diag.rs:49:33
   |
49 |         Action::Answer(text) => *text,
   |                                 ^^^^^ move occurs because `*text` has type `String`, which does not implement the `Copy` trait
   |
help: consider cloning the value if the performance cost is acceptable
   |
49 -         Action::Answer(text) => *text,
49 +         Action::Answer(text) => text.clone(),
   |

error: aborting due to 7 previous errors
```

Phiên bản đã sửa sạch cả năm lỗi trên theo đúng chuẩn Rust 2024 biên dịch trơn tru không một cảnh báo:

```rust
pub trait Tool {
    fn name(&self) -> &str;
    fn run(&self, param: &str) -> String;
}

pub trait GoodTool {
    fn run_str(&self, param: &str) -> String;
}

pub struct ValidHarness {
    pub tools: Vec<Box<dyn GoodTool>>,
}

pub fn sized_tool_vec() -> Vec<Box<dyn Tool>> {
    Vec::new()
}

#[derive(Clone)]
pub struct Chunk {
    pub label: String,
    pub tokens: usize,
}

fn inspect_chunks(chunks: &[Chunk]) -> usize {
    chunks.iter().map(|c| c.tokens).sum()
}

pub fn reuse_safely(chunks: Vec<Chunk>) -> (usize, usize) {
    let total = inspect_chunks(&chunks);
    (total, chunks.len())
}

pub fn mutate_after_borrow_ends(edges: &mut Vec<String>) {
    let copy = format!("copy_of_{}", edges[0]);
    edges.push(copy);
    println!("{}", edges[0]);
}

pub enum Action {
    Answer(String),
}

pub fn clone_answer(action: &Action) -> String {
    match action {
        Action::Answer(text) => text.clone(),
    }
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Ngữ cảnh là Tài nguyên Có Ngân sách & Thứ tự Sống còn**: Luôn trừ trước `output_reserve` qua `WindowBudget`, ước lượng bảo thủ theo byte ASCII vs UTF-8 đa byte, ghim cứng quy tắc hệ thống ở đầu, biết khi nào dùng `GreedyDensity` vs `OptimalKnapsackDp`, và chọn `LostInMiddle` (RAG đơn lượt) hay `PrefixStable` (giữ *KV-cache* đa lượt).
2. **Bộ khung là Hợp đồng Kiểu Tĩnh (`trait Tool` & `Harness`)**: Chỉ công cụ trong danh sách trắng mới được phép gọi; bật phân tầng chỉ-đọc `is_read_only()` khi cần; luôn trả `ToolResult::Failed` có ngữ nghĩa thay cho `panic!`; và cắt chuỗi đầu ra tại đúng biên ký tự UTF-8.
3. **Vòng lặp Phải Có Bốn Phanh Độc lập**: Hoàn thành (`Done`), trần lượt gọi (`OutOfCalls`), chặn lặp trùng chữ ký (`LoopDetected`), và trần ngân sách token (`OutOfTokens`). Phản hồi `Failed` vào lịch sử chính là điều kiện để tác tử tự sửa sai.
4. **Đồ thị Tri thức giải Quyết Câu hỏi Đa Chặng & Ảnh hưởng Ngược**: Lưu đồng thời cạnh xuôi/ngược, luôn giữ tập `visited`, chặn cả `max_depth` lẫn `max_nodes`, và sắp xếp cạnh kề trước khi duyệt để triệt tiêu tính bất tất định của `HashMap`.
5. **Kiểm thử Được Nhờ Test Double (`trait Brain`)**: Tách phần gọi LLM ra sau một giao ước `trait` giúp toàn bộ hệ thống chạy ngoại tuyến, tất định, đạt độ phủ kiểm thử cao bằng `FakeBrain` trước khi nối vào mô hình thật.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Công cụ Tra cứu Thời tiết `WeatherTool` & Kiểm tra Ranh giới `Harness`)**:
   Tạo cấu trúc `pub struct WeatherTool { pub data: HashMap<String, i32> }` triển khai `Tool` của crate `ch56` với `name() -> "weather"`, `param_hint() -> "<city>"`, `is_read_only() -> true`. Khi tìm thấy thành phố (đã `.trim()`), trả về `ToolResult::Finished(format!("{t}°C"))`; khi không thấy, trả `ToolResult::Failed` rõ ràng. Đăng ký vào một `Harness` bật `with_read_only_policy(true)` và `with_output_char_cap(12)` rồi viết `#[test]` kiểm chứng cả trường hợp tìm thấy, không tìm thấy, và cắt chuỗi UTF-8 an toàn khi tên hoặc dữ liệu dài.
2. **Bài tập 2 (Trung bình — Bộ chạy Giám sát Ngân sách Token & Phục hồi Lỗi)**:
   Sử dụng `Harness`, `LookupTool`, `CalculatorTool`, `Brain`, `Action`, `StopReason`, `LoopMetrics` và `run_agent_loop_with_metrics` của `ch56`, viết hàm `pub fn execute_guarded_session(token_budget: usize, force_repeat: bool) -> LoopMetrics`:
   - Đăng ký `LookupTool` chứa cặp `"rust" -> "x".repeat(400)` (`100` token) và `"wasm" -> "y".repeat(400)` (`100` token), cộng thêm `CalculatorTool`, giới hạn `max_calls = 6` và `with_token_budget(token_budget)`.
   - Cài một `Brain` tùy chỉnh `SessionBrain { force_repeat: bool }`: nếu `force_repeat == true`, lặp mãi `lookup("rust")`; ngược lại gọi `lookup("rust")`, rồi `lookup("wasm")`, cuối cùng trả `Action::Answer("Hoàn tất tra cứu".into())`.
   - Viết `#[test]` khẳng định: với `force_repeat = true` dừng ở `StopReason::LoopDetected` ở bước `2`; với `force_repeat = false` và `token_budget = 150` dừng ở `StopReason::OutOfTokens` tại bước `2` với `used_tokens == 200`; còn với `token_budget = 1_000` hoàn tất với `StopReason::Done`.
3. **Bài tập 3 (Nâng cao — Hợp nhất GraphRAG Ảnh hưởng Ngược, DP Knapsack & Vòng lặp Tác tử)**:
   Sử dụng trực tiếp `KnowledgeGraph`, `GraphQueryTool`, `ContextChunk`, `PackingStrategy::OptimalKnapsackDp`, `PackingOrder::LostInMiddle`, `try_pack_context`, `Harness`, `Brain`, `Action` và `run_agent_loop` của `ch56`, viết hàm `pub fn investigate_supply_outage(supplier: &str, context_budget: usize) -> Result<(Vec<String>, ContextPack, LoopResult), ContextError>`:
   - Dựng đồ thị chuỗi cung ứng gồm: `SupplierX` $\leftarrow$ `WarehouseA` $\leftarrow$ `Shipment10` $\leftarrow$ `Order101`, cộng thêm `WarehouseA` $\leftarrow$ `Shipment20` $\leftarrow$ `Order102` (quan hệ chiều xuôi `Order -> Shipment -> Warehouse -> SupplierX`).
   - Gọi `reverse_impact(supplier, 3)` để lấy danh sách thực thể bị ảnh hưởng ngược.
   - Rút `retrieve_as_context_chunks("Order101", 3, 12, 0.95)`, gắn thêm một mẩu ghim cứng `ContextChunk::pinned("sla_rule", "Cấm dừng dây chuyền quá 4h", 12, 0.1)`, và đóng gói bằng `try_pack_context(..., context_budget, PackingStrategy::OptimalKnapsackDp, PackingOrder::LostInMiddle)?`.
   - Cuối cùng chạy `run_agent_loop` với `GraphQueryTool` và một `Brain` tùy chỉnh truy vấn `"Order101@3"` rồi trả lời danh sách nút đã tìm thấy. Viết `#[test]` kiểm chứng cả đường đi thành công lẫn lỗi `ContextError::PinnedExceedsBudget` khi `context_budget = 5`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Triển khai `impl Tool for WeatherTool` ngay trong module giải bài. Dùng `self.data.get(param.trim())` để tra cứu không phân biệt khoảng trắng hai đầu, và giữ `is_read_only()` là `true` để công cụ chạy bình thường ngay cả khi `Harness` bật `with_read_only_policy(true)`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub struct WeatherTool {
    pub data: HashMap<String, i32>,
}

impl Tool for WeatherTool {
    fn name(&self) -> &str {
        "weather"
    }

    fn description(&self) -> &str {
        "Trả về nhiệt độ (°C) của một thành phố. Ví dụ: \"Hà Nội\""
    }

    fn param_hint(&self) -> &str {
        "<city>"
    }

    fn run(&self, param: &str) -> ToolResult {
        let city = param.trim();
        match self.data.get(city) {
            Some(temp) => ToolResult::Finished(format!("{temp}°C")),
            None => ToolResult::Failed(format!("Chưa có dữ liệu nhiệt độ cho {city:?}")),
        }
    }
}

#[cfg(test)]
mod exercise_1 {
    use super::*;

    #[test]
    fn weather_tool_respects_read_only_harness_and_utf8_cap() {
        let mut data = HashMap::new();
        data.insert("Hà Nội".to_string(), 28);
        let harness = Harness::new(4)
            .with_read_only_policy(true)
            .with_output_char_cap(12)
            .unwrap()
            .register(Box::new(WeatherTool { data }));

        assert_eq!(
            harness.call("weather", "  Hà Nội "),
            ToolResult::Finished("28°C".into())
        );
        // Thông báo lỗi tiếng Việt dài hơn 12 ký tự phải được cắt an toàn ở ranh giới UTF-8
        let err = harness.call("weather", "Sao Hỏa");
        assert_eq!(err, ToolResult::Failed("Chưa có dữ l...[TRUNCATED]".into()));
    }
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Khởi tạo `Harness::new(6).with_token_budget(token_budget)` và đăng ký `LookupTool` cùng `CalculatorTool`. Trong `SessionBrain::decide`, kiểm tra `history.len()` để chọn hành động tiếp theo: lượt 0 gọi `lookup("rust")`, lượt 1 (nếu `!self.force_repeat`) gọi `lookup("wasm")`, lượt 2 trả `Action::Answer(...)`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct SessionBrain {
    pub force_repeat: bool,
}

impl Brain for SessionBrain {
    fn decide(&self, _task: &str, history: &[String]) -> Action {
        if self.force_repeat {
            return Action::CallTool {
                name: "lookup".into(),
                param: "rust".into(),
            };
        }
        match history.len() {
            0 => Action::CallTool {
                name: "lookup".into(),
                param: "rust".into(),
            },
            1 => Action::CallTool {
                name: "lookup".into(),
                param: "wasm".into(),
            },
            _ => Action::Answer("Hoàn tất tra cứu".into()),
        }
    }
}

pub fn execute_guarded_session(token_budget: usize, force_repeat: bool) -> LoopMetrics {
    let mut store = HashMap::new();
    store.insert("rust".to_string(), "x".repeat(400));
    store.insert("wasm".to_string(), "y".repeat(400));

    let harness = Harness::new(6)
        .with_token_budget(token_budget)
        .register(Box::new(LookupTool { store }))
        .register(Box::new(CalculatorTool));

    let brain = SessionBrain { force_repeat };
    run_agent_loop_with_metrics("Kiểm toán tài nguyên tra cứu", &brain, &harness)
}

#[cfg(test)]
mod exercise_2 {
    use super::*;

    #[test]
    fn guarded_session_triggers_loop_token_and_done_brakes() {
        let looped = execute_guarded_session(1_000, true);
        assert_eq!(looped.result.stop_reason, StopReason::LoopDetected);
        assert_eq!(looped.result.num_steps, 2);

        let token_capped = execute_guarded_session(150, false);
        assert_eq!(token_capped.result.stop_reason, StopReason::OutOfTokens);
        assert_eq!(token_capped.result.num_steps, 2);
        assert_eq!(token_capped.used_tokens, 200);
        assert_eq!(token_capped.result.answer, None);

        let ok = execute_guarded_session(1_000, false);
        assert_eq!(ok.result.stop_reason, StopReason::Done);
        assert_eq!(ok.result.num_steps, 3);
        assert_eq!(ok.result.answer.as_deref(), Some("Hoàn tất tra cứu"));
    }
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Dựng đồ thị bằng `add_entity` và `add_relation` theo chiều `Order -> Shipment -> Warehouse -> SupplierX`, gọi `g.reverse_impact(supplier, 3)` cho danh sách ảnh hưởng ngược. Sau đó dùng `g.retrieve_as_context_chunks("Order101", 3, 12, 0.95)`, thêm `ContextChunk::pinned(...)`, gọi `try_pack_context` (dùng toán tử `?` để lan truyền `ContextError::PinnedExceedsBudget`), và cuối cùng bọc `GraphQueryTool` vào `Harness` để chạy `run_agent_loop`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
struct OutageBrain;

impl Brain for OutageBrain {
    fn decide(&self, _task: &str, history: &[String]) -> Action {
        if history.is_empty() {
            return Action::CallTool {
                name: "graph_query".into(),
                param: "Order101@3".into(),
            };
        }
        let obs = history.last().map(String::as_str).unwrap_or("");
        if obs.contains("SupplierX") {
            Action::Answer("Order101 phụ thuộc WarehouseA -> SupplierX".into())
        } else {
            Action::Answer("Không tìm thấy chuỗi phụ thuộc".into())
        }
    }
}

pub fn investigate_supply_outage(
    supplier: &str,
    context_budget: usize,
) -> Result<(Vec<String>, ContextPack, LoopResult), ContextError> {
    let mut g = KnowledgeGraph::new();
    g.add_entity("SupplierX", "Nhà cung cấp linh kiện X");
    g.add_entity("WarehouseA", "Kho khu vực A");
    g.add_entity("Shipment10", "Lô vận chuyển #10");
    g.add_entity("Shipment20", "Lô vận chuyển #20");
    g.add_entity("Order101", "Đơn hàng #101");
    g.add_entity("Order102", "Đơn hàng #102");

    g.add_relation("Order101", "creates", "Shipment10");
    g.add_relation("Shipment10", "ships_from", "WarehouseA");
    g.add_relation("Order102", "creates", "Shipment20");
    g.add_relation("Shipment20", "ships_from", "WarehouseA");
    g.add_relation("WarehouseA", "supplied_by", "SupplierX");

    let impacted = g.reverse_impact(supplier, 3);
    let mut chunks = g.retrieve_as_context_chunks("Order101", 3, 12, 0.95);
    chunks.push(ContextChunk::pinned(
        "sla_rule",
        "Cấm dừng dây chuyền quá 4h",
        12,
        0.1,
    ));

    let pack = try_pack_context(
        chunks,
        context_budget,
        PackingStrategy::OptimalKnapsackDp,
        PackingOrder::LostInMiddle,
    )?;

    let harness = Harness::new(4)
        .with_read_only_policy(true)
        .register(Box::new(GraphQueryTool {
            graph: g,
            default_depth: 2,
            max_nodes: 12,
        }));
    let loop_res = run_agent_loop("Điều tra chuỗi cung ứng Order101", &OutageBrain, &harness);

    Ok((impacted, pack, loop_res))
}

#[cfg(test)]
mod exercise_3 {
    use super::*;

    #[test]
    fn supply_outage_pipeline_combines_reverse_impact_dp_pack_and_loop() {
        let (impacted, pack, res) = investigate_supply_outage("SupplierX", 300).unwrap();
        assert_eq!(
            impacted,
            vec![
                "WarehouseA",
                "Shipment10",
                "Shipment20",
                "Order101",
                "Order102"
            ]
        );
        assert_eq!(pack.chunks[0].label, "sla_rule");
        assert!(pack.chunks.iter().any(|c| c.label == "graph:SupplierX"));
        assert_eq!(res.stop_reason, StopReason::Done);
        assert!(res.answer.unwrap().contains("SupplierX"));

        assert_eq!(
            investigate_supply_outage("SupplierX", 5),
            Err(ContextError::PinnedExceedsBudget {
                pinned_tokens: 12,
                budget: 5
            })
        );
    }
}
```

Bài tập hợp nhất này khép lại toàn bộ kiến trúc bốn tầng trong thực tế: `KnowledgeGraph` phát hiện cả tập đơn hàng gián tiếp bị ảnh hưởng qua `reverse_impact`, quy hoạch động `OptimalKnapsackDp` chọn tập mẩu tối ưu quanh quy tắc SLA ghim cứng, và `Harness` chỉ-đọc điều phối `GraphQueryTool` trong vòng lặp có phanh để ra kết luận chính xác.
</details>

---

## Tài liệu gốc & Đọc thêm

1. Anthropic Engineering — *Building Effective Agents* (2024) & *Effective Context Engineering for AI Agents* (2025).
2. Nelson F. Liu et al. — *Lost in the Middle: How Language Models Use Long Contexts* (TACL, 2024).
3. Shunyu Yao et al. — *ReAct: Synergizing Reasoning and Acting in Language Models* (ICLR, 2023).
