# Chương 128: Động cơ Thực thi SQL, Bộ Tối ưu Hóa Truy vấn & Phục hồi ARIES (SQL Query Execution, CBO & ARIES Crash Recovery)

> **Phạm vi thực thi (Thuần `std` & Không `unsafe`):** Toàn bộ bộ phân tích SQL, Bộ Tối ưu Hóa theo Chi phí (CBO), hai động cơ thực thi đối sánh nhau (**Volcano Pull-Iterator** và **Vectorized 64-Row `ColumnBatch`**) cùng bộ phục hồi **ARIES 3 pha** trong [code/ch128/src/main.rs](./code/ch128/src/main.rs) chạy 100% trên Rust 2024 thuần `std` với `#![forbid(unsafe_code)]`. Trong sản xuất với dữ liệu lớn trên đĩa, hãy cân nhắc **Apache DataFusion**, **Polars**, **SQLite** hoặc **PostgreSQL**; chương này giải phẫu rành mạch cách kết hợp đại số quan hệ, mô hình hóa chi phí và độ bền nhật ký WAL chuẩn công nghiệp.

## Giới thiệu & Mục tiêu học tập

Tại [Chương 33](./chuong_33.md)–[Chương 35](./chuong_35.md), chúng ta đã tiếp cận chỉ mục B-Tree/B+ Tree, nhật ký ghi trước WAL/LSM-Tree và kiểm soát đồng thời ACID/MVCC. Tuy nhiên, một hệ quản trị cơ sở dữ liệu quan hệ thực thụ (OLAP + OLTP) đòi hỏi hai trụ cột hoàn toàn khác về chiều sâu thuật toán:

1. **Tối ưu hóa & Thực thi Truy vấn Tuyên bố (Declarative SQL Execution)**: Người dùng viết *cái họ muốn* (`SELECT ... JOIN ... WHERE ... GROUP BY`), không viết thuật toán lặp lồng nhau. Hệ thống phải tự biến đổi cây logic (**Predicate Pushdown**, **Projection Pruning**, **System R Join-Order Costing**) để tránh bùng nổ tích Đề-các trung gian, đồng thời xử lý từng lô cột **64 dòng (`ColumnBatch`)** thân thiện với bộ đệm CPU L1/L2 thay vì gọi hàm ảo `next_row()` hàng triệu lần theo kiểu Volcano truyền thống.
2. **Độ bền khi Sập nguồn giữa Quá trình Phục hồi (ARIES Crash Recovery)**: Các cài đặt WAL ngây thơ thường cho rằng hệ thống chỉ mất điện khi đang chạy giao dịch bình thường. Điều gì xảy ra nếu bảng đệm trang (Buffer Pool) áp dụng chính sách **STEAL** (ghi đè trang bẩn của giao dịch *chưa* commit ra đĩa) kết hợp **NO-FORCE** (giao dịch đã commit nhưng trang sửa *chưa kịp* flush ra đĩa), rồi máy chủ sập nguồn — và khi đang phục hồi dở thì... **mất điện thêm lần thứ hai**? Thuật toán **ARIES (Mohan et al., 1992)** giải quyết triệt để kịch bản này nhờ **Repeating History** và **Compensation Log Records (`CLR`)**.

Tổng hợp các thành phần trong [code/ch128/src/main.rs](./code/ch128/src/main.rs), được bảo chứng bằng `32` bài kiểm thử đơn vị đối chiếu chéo:

| Thành phần (`ch128`) | Trách nhiệm | Bất biến & Kiểm chứng trọng tâm |
|---|---|---|
| `parse_sql` | Phân tích `SELECT/JOIN/WHERE/GROUP BY/ORDER/LIMIT` | Hỗ trợ bí danh `AS`, nối nhiều bảng, hàm gộp `COUNT/SUM/MIN/MAX` |
| `optimize_plan` (CBO) | Đẩy lọc, tỉa cột, ước lượng & đổi thứ tự `HashJoin` | Bảng/nhánh nhỏ sau lọc tự động đưa sang phía Build (`left`) của Join |
| `execute_volcano` vs `execute_vectorized` | Bộ kéo từng dòng vs Bộ xử lý lô cột `BATCH_SIZE = 64` | Khớp 100% từng ô kết quả qua cả kế hoạch chưa tối ưu lẫn đã tối ưu |
| `aries::recover` | Phục hồi 3 pha Analysis → Redo → Undo + `CLR` | Khôi phục STEAL/NO-FORCE và bảo toàn tính lũy đẳng khi sập giữa pha Undo |

Mục tiêu học tập:
- Hiểu sự khác biệt kiến trúc bộ nhớ và chi phí gọi ảo giữa **Volcano Tuple-at-a-Time (`next_row`)** và **Vectorized Execution (`ColumnBatch` + `sel`)**.
- Cài đặt ba phép biến đổi đại số chuẩn của **Cost-Based Optimizer**: đẩy vị từ (`Predicate Pushdown`), tỉa cột sớm (`Projection Pruning`) và ước lượng độ chọn lọc *System R* để đảo thứ tự Build/Probe trong `HashJoin`.
- Triển khai đầy đủ **3 pha ARIES (`Analysis -> Redo -> Undo`)** với bảng `ATT`, `DPT`, quy tắc `page_lsn < rec.lsn`, và chuỗi **`CLR.undo_next_lsn`** giúp hệ thống chịu được cả sự cố mất điện lặp lại ngay giữa lúc khôi phục.

---

## 1. Cost-Based Optimizer (CBO): Đại số Quan hệ & Ước lượng Chi phí

Một truy vấn hai bảng nối rồi mới lọc ở tầng trên có thể bùng nổ chi phí $O(|R| \times |S|)$ nếu người dùng viết `FROM orders JOIN users ... WHERE users.id = 1`. Nhiệm vụ của `optimize_plan` là áp dụng ba phép tối ưu giữ nguyên hoàn toàn ngữ nghĩa toán học nhưng giảm kích thước dữ liệu di chuyển qua ống dẫn:

```text
  Kế hoạch ngây thơ (build_logical_plan):        Kế hoạch sau CBO (optimize_plan):
    Project(users.name, orders.amount)             Project(users.name, orders.amount)
       └─ Filter(users.id = 1)                        └─ HashJoin(build=left, probe=right)
           └─ HashJoin(orders, users)                      ├─ Filter(users.id = 1, est=1)
               ├─ Scan(orders [toàn bộ cột])              │   └─ Scan(users [id, name])
               └─ Scan(users [toàn bộ cột])               └─ Scan(orders [uid, amount])
```

### Ba Quy tắc Tối ưu cốt lõi trong `ch128`

1. **Predicate Pushdown (Đẩy vị từ lọc xuống lá)**: Mọi điều kiện đơn lẻ chỉ phụ thuộc một bảng (`table_has_col(catalog, tbl, &p.col)`) được đẩy trực tiếp xuống nằm ngay trên nút `Scan` của bảng đó. Với ví dụ `users.id = 1`, số dòng ước lượng của nhánh `users` tụt từ `100` xuống `1` ngay *trước khi* chạm tới `HashJoin`.
2. **Projection Pruning (Tỉa cột sớm)**: Nút `Scan` chỉ giữ lại tập cột thực sự xuất hiện trong `SELECT`, `JOIN ON`, `WHERE`, `GROUP BY` hoặc `ORDER BY` (nếu chỉ có `COUNT(*)`, giữ tối thiểu cột đầu tiên để đếm). Trong bài kiểm thử `cbo_pushes_filter_below_join_and_prunes_columns`, cột thừa `users.tier` biến mất hoàn toàn khỏi tầng đọc gốc.
3. **System R Selectivity & Build-Side Join Reordering**: Hàm `pred_selectivity` áp dụng công thức chọn lọc cổ điển của Patricia Selinger (1979):
   - Với phép bằng `col = lit`: độ chọn lọc $\approx \frac{1}{\text{NDV}(\text{col})}$ (`catalog.distinct(table, col)`).
   - Với phép so sánh bất đẳng thức (`<, <=, >, >=`): heuristic $\approx 0{,}33$.
   - Với phép khác (`!=`): $1 - \frac{1}{\text{NDV}(\text{col})}$.

   Nhờ ước lượng được kích thước sau lọc, `optimize_plan` ưu tiên phép nối cho kết quả trung gian nhỏ nhất trước và **luôn đặt nhánh nhỏ hơn sang bên trái (`build side`) của `HashJoin`**, giảm đáng kể bộ nhớ bảng băm và số phép băm xây dựng.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Vì sao việc tỉa cột (`Projection Pruning`) bắt buộc vẫn phải giữ lại một cột khi câu truy vấn là `SELECT COUNT(*) FROM orders` và không có điều kiện `WHERE` nào?

**Phân tích:** Trong biểu diễn hàng/lô cột (`QueryResult` hoặc `ColumnBatch`), số hàng của một `ColumnBatch` được xác định thông qua độ dài cột hoặc vector chọn lọc `sel` dựng từ các cột thành phần của `Scan`. Nếu tỉa hết sạch 100% cột thành `0` cột rỗng (`cols = []`), toán tử đọc dưới cùng sẽ không thể phân biệt một bảng có `0` hàng với một bảng có `180` hàng đều có chiều dài vector cột bằng nhau! Giữ lại tối thiểu một cột nhẹ nhất (ví dụ cột khóa chính đầu tiên) bảo toàn trọn vẹn số lượng dòng (`row_count`) mà vẫn loại bỏ được toàn bộ các cột chuỗi hay payload lớn còn lại.

</details>

---

## 2. Động cơ Thực thi: Volcano Pull-Iterator vs Vectorized 64-Row `ColumnBatch`

Khi cây kế hoạch tối ưu đã sẵn sàng, ta có hai triết lý thực thi đối lập kinh điển trong thế giới CSDL:

| Khía cạnh | Volcano Pull-Iterator (`next_row`) | Vectorized Batch (`ColumnBatch`, `BATCH_SIZE = 64`) |
|---|---|---|
| Đơn vị truyền | 1 bộ (`Vec<SqlVal>`) mỗi lần gọi | 1 lô cột gồm tối đa **64 dòng** cùng vector chọn lọc `sel` |
| Chi phí điều phối | 1 lời gọi động (`dyn VolcanoOp`) **trên mỗi hàng** | 1 lời gọi **trên mỗi 64 hàng** (khấu hao ảo hóa xuống `1/64`) |
| Lưu trữ trong RAM | Row-oriented (dễ đọc lẫn các cột không lọc) | Columnar (các giá trị cùng cột nằm liên tiếp nhau) |
| Xử lý `Filter` | Nếu sai thì kéo hàng tiếp theo | Rút gọn `batch.sel.retain(...)` ngay tại chỗ không copy dữ liệu |

```text
  Volcano (1 hàm gọi / 1 dòng):             Vectorized (1 hàm gọi / 64 dòng):
  ┌──────────┐                              ┌───────────────────────────────────┐
  │ Project  │ ◄─ next_row() ── 1 tuple     │ Project: cols[idx]                │
  └────▲─────┘                              └────────────────▲──────────────────┘
       │ next_row()                                          │ next_batch(64)
  ┌────┴─────┐                              ┌────────────────┴──────────────────┐
  │  Filter  │ ◄─ tốn branch mispredict     │ Filter: batch.sel.retain(...)     │
  └────▲─────┘                              └────────────────▲──────────────────┘
       │ next_row()                                          │
  ┌────┴─────┐                              ┌────────────────┴──────────────────┐
  │   Scan   │                              │ Scan: ColumnBatch { cols, sel }   │
  └──────────┘                              └───────────────────────────────────┘
```

Đặc biệt chú ý cơ chế **Selection Vector (`sel: Vec<usize>`)** trong `ColumnBatch`: thay vì cấp phát và sao chép các hàng thỏa mãn `WHERE` sang vùng nhớ mới, `Filter` chỉ lọc các chỉ số dòng ngay trên `batch.sel` (chỉ chạm tới cột đang so sánh trong `batch.cols[cidx]`). Các cột còn lại của bảng không bị di chuyển nửa byte cho tới bước chiếu hoặc `HashJoin` cuối cùng!

Bộ kiểm thử trong [code/ch128/src/main.rs](./code/ch128/src/main.rs) chạy hàm `assert_all_plans_match` trên cả **4 tổ hợp** `(Volcano Unopt, Volcano Opt, Vectorized Unopt, Vectorized Opt)` xuyên suốt các ranh giới `64` và `65` hàng, phép nối 3 bảng, `NULL`, `GROUP BY` và `ORDER BY/LIMIT` — bảo đảm bốn kết quả phải bằng nhau từng giá trị một.

---

## 3. Phục hồi sau Sự cố: ARIES 3 Pha (`Analysis -> Redo -> Undo`)

Một động cơ lưu trữ hiệu năng cao dùng bộ nhớ đệm trang (Buffer Pool) với chính sách **STEAL / NO-FORCE**:
- **STEAL**: Để giải phóng khung RAM cho trang khác, bộ đệm có quyền ghi trang bẩn xuống đĩa ngay cả khi giao dịch sửa nó **chưa** `Commit`. Hệ quả: khi mất điện, trên đĩa có thể lẫn **rác của giao dịch chưa xong** cần phải hoàn tác (**Undo**).
- **NO-FORCE**: Khi giao dịch `Commit`, hệ thống chỉ bắt buộc đẩy bản ghi nhật ký `WAL` (Write-Ahead Log) xuống đĩa, *không* bắt buộc flush trang dữ liệu gốc ngay tức thì. Hệ quả: khi mất điện, trang dữ liệu của giao dịch **đã commit** trên đĩa có thể vẫn đang ở trạng thái cũ kỹ (`page_lsn` nhỏ hơn LSN trong WAL), cần phải phát lại (**Redo**).

Thuật toán **ARIES** (C. Mohan et al., 1992) giải quyết cả hai hiện tượng trên cùng kịch bản mất điện lặp đi lặp lại ngay lúc đang phục hồi bằng **ba pha tuần tự**:

```text
  WAL Lịch sử: [LSN 1..N] (gồm Checkpoint, Update, Commit, Abort, CLR, End)
     │
     ├─► Pha 1: ANALYSIS (từ checkpoint.lsn tới cuối WAL)
     │     ├─ Tái dựng ATT (Active Tx Table): phân loại Winners (Committed) vs Losers
     │     └─ Tái dựng DPT (Dirty Page Table): ghi nhớ `rec_lsn` sớm nhất làm bẩn trang
     │
     ├─► Pha 2: REDO ("Repeating History" từ min(DPT.rec_lsn))
     │     └─ Áp dụng LẠI MỌI Update & CLR (cả Winner lẫn Loser!) nếu:
     │        (page ∈ DPT) && (rec.lsn >= DPT[page]) && (page.page_lsn < rec.lsn)
     │
     └─► Pha 3: UNDO (dùng Max-Heap theo LSN giảm dần trên tập Losers)
           ├─ Gặp Update -> hoàn tác `before` lên page, GHI MỘT `CLR` mới với
           │                `undo_next_lsn = rec.prev_lsn`, cập nhật `page_lsn = clr_lsn`
           └─ Gặp CLR    -> KHÔNG BAO GIỜ UNDO LẠI! Nhảy thẳng sang `clr.undo_next_lsn`!
```

### Tại sao Hai Quy tắc Kinh điển của ARIES lại Bất khả xâm phạm?

1. **Tại sao Pha 2 (`Redo`) phải phát lại lịch sử cho CẢ giao dịch thất bại (`Losers`) trước khi hủy chúng ở Pha 3?**
   Giả sử giao dịch `T1` (`Loser`) cập nhật trang `P` tại `LSN 10`, rồi chết khi đang ghi. Nếu `T1` cũng sửa `P` mà đĩa chưa kịp nhận bản ghi nào, Pha `Redo` đưa toàn bộ trang đĩa về **trạng thái chính xác tại đúng thời khắc sập nguồn** (`Repeating History`). Nhờ vậy, mọi lịch sử thay đổi và bất biến `before -> after` đều khớp hoàn toàn để Pha `Undo` chỉ cần bước lùi máy móc từng `Update` về đúng điểm xuất phát, bất kể trang bị `STEAL` hay `NO-FORCE` nửa vời trước đó!
2. **Tại sao phải viết bản ghi `CLR` (Compensation Log Record) khi Undo?**
   Xét kịch bản kiểm thử `aries_crash_during_undo_recovery_is_idempotent_via_clrs`: giao dịch `T1` có hai lệnh sửa `LSN 2` và `LSN 3`. Trong lần phục hồi thứ nhất, hệ thống mới Undo xong `LSN 3` (ghi ra `CLR` ở `LSN 4` với `undo_next_lsn = Some(2)` và ghi `page_lsn = 4`) thì máy lại... mất điện tiếp trước khi kịp Undo `LSN 2`! Khi khởi động lại lần 2:
   - Pha `Redo` nhìn thấy `CLR@4` và đảm bảo thay đổi hoàn tác đã nằm trên đĩa.
   - Pha `Undo` bắt đầu từ LSN cuối cùng của `T1` là `CLR@4`: nhờ trường `undo_next_lsn = Some(2)`, ARIES **nhảy thẳng qua `LSN 3` mà không bao giờ hoàn tác lặp lại**, tiến thẳng tới Undo `LSN 2` và kết thúc bằng bản ghi `End`. Chạy `recover()` lần thứ 3 không còn tạo thêm bất kỳ thay đổi nào (`idempotent`).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Trong Pha `Redo` của ARIES, tại sao ta phải kiểm tra điều kiện `page.page_lsn < rec.lsn` trước khi áp dụng giá trị `after` lên trang đĩa?

**Phân tích:** Vì hệ thống quản lý bộ nhớ đệm chạy theo chính sách `STEAL` và kiểm soát điểm dừng lỏng lẻo (fuzzy checkpoint): một số trang bẩn có thể **đã được flush xuống đĩa trước khi mất điện** với `page_lsn` mới hơn nhiều bản ghi cũ nằm trong WAL sau thời điểm `min(DPT.rec_lsn)`. Nếu cứ mù quáng ghi đè bản ghi cũ `rec.after` lên một trang đã mang `page_lsn >= rec.lsn` (ví dụ một `CLR` ở LSN cao hơn đã khôi phục trang về giá trị gốc), ta sẽ vô tình ghi đè dữ liệu cũ lên dữ liệu mới hơn! Bất biến `page_lsn < rec.lsn` bảo đảm chỉ những thay đổi thực sự chưa kịp chạm đĩa mới được tái thực thi.

</details>

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Tại sao Pha `Undo` của ARIES lại dùng hàng đợi ưu tiên giảm dần theo LSN (`BinaryHeap<(u64, u32)>`) để hủy *tất cả* giao dịch Loser xen kẽ nhau thay vì chạy vòng `for tx in losers` hủy trọn từng giao dịch một?

**Phân tích:** Việc đẩy `last_lsn` của mọi Loser vào một `Max-Heap` chung giúp pha `Undo` duyệt ngược lịch sử WAL trong **một lượt đọc tuần tự từ cuối về đầu** (nhiều đĩa cứng/SSD tối ưu khi đọc tuyến tính ngược hơn là nhảy ngẫu nhiên qua lại giữa các tx). Quan trọng hơn, nếu trong cùng một trang có hai thay đổi của hai giao dịch khác nhau chưa `End`, thứ tự LSN giảm dần tuyệt đối luôn giữ mạch `prev_lsn` và `page_lsn` đồng nhất tuần tự thời gian vật lý.

</details>

---

## Đối chiếu Lỗi Ngây thơ vs Thiết kế An toàn & Bảng Lỗi Biên Dịch

| Hạng mục | ❌ Cách làm ngây thơ | ✅ Cách làm chuẩn trong `ch128` |
|---|---|---|
| Trình tự thực thi SQL | Join toàn bộ bảng rồi mới lọc `WHERE` & lấy hết cột | `optimize_plan` đẩy `Filter` xuống dưới `HashJoin`, tỉa cột ở `Scan`, đảo Build side nhỏ hơn |
| Xử lý `NULL` trong SQL | So sánh `Null == Null` trả về `true` hoặc `COUNT(col)` đếm cả `Null` | `eval_cmp` trả `false` khi gặp `Null`; `COUNT(*)` đếm mọi hàng còn `COUNT(col)` bỏ qua `Null` |
| Thực thi khối lớn | Chỉ dùng Volcano kéo từng bộ khiến dự đoán nhánh & call ảo cao | Hỗ trợ song song `ColumnBatch` 64 hàng/lô dùng `sel` selection vector khớp 100% ngữ nghĩa |
| Phục hồi crash | Bỏ qua trang đã flush hoặc Undo lặp lại `Update` khi mất điện lần 2 | Tuân thủ đúng ARIES: `page_lsn < rec.lsn`, `CLR` mang `undo_next_lsn`, Replay cả CLR |

| Lỗi Rust / logic khi cài đặt | Tình huống kích hoạt | Cách xử lý |
|---|---|---|
| `E0502` / `E0499` trong ARIES Undo | Mượn bất biến `&img.wal[idx]` để match `LogKind` trong khi đẩy `CLR` vào `img.wal` (`&mut`) | Lưu chỉ mục `lsn_index` tách biệt và `.clone()` bản ghi `rec` cần xử lý trước khi gọi `img.wal.push(...)` |
| Ambiguous column sau `Join` | Hai bảng `users` và `badges` đều có cột `tier`, truy vấn viết `SELECT tier` không tiền tố bảng | `resolve_col_idx` phát hiện nhiều cột khớp tên đuôi và trả lỗi rõ ràng thay vì lấy bừa cột đầu |
| Lỗi `EMPTY` aggregate | Bảng lọc rỗng (`0` hàng) với `SELECT COUNT(*) FROM t WHERE false` lại trả về `0` dòng | Chuẩn SQL: nếu `group_by.is_empty()` và không có hàng đầu vào vẫn sinh 1 nhóm rỗng cho `COUNT(*) = 0, SUM = NULL` |

---

## Bài tập Thực hành

> Mọi bài tập dưới đây biên dịch và chạy kiểm chứng trực tiếp với thư viện công khai của [code/ch128/src/main.rs](./code/ch128/src/main.rs).

### Bài tập 1: Đo tỷ lệ cắt giảm dữ liệu nhờ CBO

Viết hàm `benchmark_cbo_reduction(sql: &str, cat: &Catalog) -> Result<(usize, usize), String>` phân tích `sql`, dựng cả `unoptimized = build_logical_plan` lẫn `optimized = optimize_plan`, trả về cặp `(unopt.est_rows(), opt.est_rows())` đồng thời kiểm chứng hai động cơ trên kế hoạch tối ưu trả về kết quả giống hệt nhau.

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn benchmark_cbo_reduction(sql: &str, cat: &Catalog) -> Result<(usize, usize), String> {
    let stmt = parse_sql(sql)?;
    let unopt = build_logical_plan(&stmt, cat)?;
    let opt = optimize_plan(&stmt, cat)?;
    let r1 = execute_volcano(&opt, cat)?;
    let r2 = execute_vectorized(&opt, cat)?;
    if r1 != r2 {
        return Err("execution engine mismatch".into());
    }
    Ok((unopt.est_rows(), opt.est_rows()))
}

#[cfg(test)]
mod ex1_tests {
    use super::*;

    #[test]
    fn verify_cbo_reduction() {
        let mut cat = Catalog::new();
        let rows: Vec<_> = (1i64..=50)
            .map(|i| vec![SqlVal::Int(i), SqlVal::Int(i % 5)])
            .collect();
        cat.register_table("events", vec!["id", "kind"], rows);
        let (before, after) = benchmark_cbo_reduction("SELECT id FROM events WHERE id = 10", &cat).unwrap();
        assert!(after < before);
        assert_eq!(after, 1);
    }
}
```

</details>

### Bài tập 2: Chia kết quả thành từng `ColumnBatch` với kích thước tùy chỉnh

Viết hàm `split_query_result_batches(res: &QueryResult, batch_cap: usize) -> Vec<ColumnBatch>` đóng gói một `QueryResult` bất kỳ thành danh sách các `ColumnBatch` (mỗi batch có tối đa `batch_cap` hàng) và viết test chứng minh ghép lại `materialize_rows()` khôi phục trọn vẹn `res.rows`.

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn split_query_result_batches(res: &QueryResult, batch_cap: usize) -> Vec<ColumnBatch> {
    assert!(batch_cap > 0, "batch capacity must be positive");
    res.rows
        .chunks(batch_cap)
        .map(|chunk| {
            let mut cols = vec![Vec::with_capacity(chunk.len()); res.columns.len()];
            for r in chunk {
                for (ci, v) in r.iter().enumerate() {
                    cols[ci].push(v.clone());
                }
            }
            ColumnBatch {
                schema: res.columns.clone(),
                cols,
                sel: (0..chunk.len()).collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod ex2_tests {
    use super::*;

    #[test]
    fn verify_split_query_result_batches() {
        let mut cat = Catalog::new();
        let rows: Vec<_> = (0..10i64).map(|i| vec![SqlVal::Int(i)]).collect();
        cat.register_table("nums", vec!["x"], rows);
        let stmt = parse_sql("SELECT x FROM nums ORDER BY x ASC").unwrap();
        let plan = optimize_plan(&stmt, &cat).unwrap();
        let res = execute_vectorized(&plan, &cat).unwrap();
        let batches = split_query_result_batches(&res, 4);
        assert_eq!(batches.len(), 3);
        let merged: Vec<Vec<SqlVal>> = batches.iter().flat_map(ColumnBatch::materialize_rows).collect();
        assert_eq!(merged, res.rows);
    }
}
```

</details>

### Bài tập 3: Tạo giao dịch trên `CrashImage` và kiểm chứng phục hồi hỗn hợp Winner + Loser

Viết hàm `run_mixed_crash_scenario() -> (i64, i64)` mô phỏng hai giao dịch chạy trên cùng trang `page_id = 1`: `T1` sửa khóa `100` (`0 -> 777`) rồi `Commit` (nhưng đĩa chưa flush: `page_lsn = 0`), sau đó `T2` sửa khóa `200` (`50 -> 999`) và bị STEAL xuống đĩa (`page_lsn` của page `2` đã ghi `999`) nhưng **chưa `Commit`** rồi sập nguồn. Gọi `aries::recover` và trả về cặp `(val_key_100, val_key_200)` sau phục hồi.

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn run_mixed_crash_scenario() -> (i64, i64) {
    use aries::*;

    let mut img = CrashImage::new();
    img.wal = vec![
        LogRecord { lsn: 1, tx_id: 1, prev_lsn: None, kind: LogKind::Begin },
        LogRecord {
            lsn: 2,
            tx_id: 1,
            prev_lsn: Some(1),
            kind: LogKind::Update { page_id: 1, key: 100, before: 0, after: 777 },
        },
        LogRecord { lsn: 3, tx_id: 1, prev_lsn: Some(2), kind: LogKind::Commit },
        LogRecord { lsn: 4, tx_id: 2, prev_lsn: None, kind: LogKind::Begin },
        LogRecord {
            lsn: 5,
            tx_id: 2,
            prev_lsn: Some(4),
            kind: LogKind::Update { page_id: 2, key: 200, before: 50, after: 999 },
        },
    ];
    img.pages.insert(1, Page { page_lsn: 0, cells: BTreeMap::from([(100, 0)]) });
    img.pages.insert(2, Page { page_lsn: 5, cells: BTreeMap::from([(200, 999)]) });

    let _rep = recover(&mut img, None);
    (img.pages[&1].cells[&100], img.pages[&2].cells[&200])
}

#[cfg(test)]
mod ex3_tests {
    use super::*;

    #[test]
    fn verify_run_mixed_crash_scenario() {
        assert_eq!(run_mixed_crash_scenario(), (777, 50));
    }
}
```

</details>

---

## Tài liệu gốc & Đọc thêm

1. Goetz Graefe — *Volcano — An Extensible and Parallel Query Evaluation System* (IEEE TKDE 6(1), 1994): thiết kế kinh điển cho mô hình Iterator kéo (`open / next / close`).
2. Peter A. Boncz, Marcin Zukowski, Niels Nes — *MonetDB/X100: Hyper-Pipelining Query Execution* (CIDR 2005): chứng minh động cơ vector hóa theo lô cột vừa cache L1/L2 tăng tốc truy vấn OLAP gấp hàng chục lần.
3. Patricia G. Selinger, Morton M. Astrahan, Donald D. Chamberlin, Raymond A. Lorie, Thomas G. Price — *Access Path Selection in a Relational Database Management System* (ACM SIGMOD, 1979): nền tảng *System R* cho ước lượng độ chọn lọc và tối ưu thứ tự join theo chi phí.
4. C. Mohan, Don Haderle, Bruce Lindsay, Hamid Pirahesh, Peter Schwarz — *ARIES: A Transaction Recovery Method Supporting Fine-Granularity Locking and Partial Rollbacks Using Write-Ahead Logging* (ACM TODS 17(1), 1992): bài báo gốc chuẩn mực cho phục hồi 3 pha và CLR.
5. Andy Pavlo — *CMU 15-445/645: Database Systems* (Carnegie Mellon University): bài giảng Query Optimization, Vectorized Execution và ARIES Logging & Recovery.
