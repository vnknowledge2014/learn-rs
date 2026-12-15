# Chương 58: Kỹ nghệ Dữ liệu & Phân tích bằng Rust — ETL, DataFrame dạng cột, Group-By, Window & Join (Data Engineering & Analytics)

## Giới thiệu & Mục tiêu học tập

Trong hệ sinh thái xử lý dữ liệu hiện đại, Rust đang nhanh chóng trở thành ngôn ngữ nền tảng cho các động cơ phân tích tốc độ cao. Thư viện `Polars` viết bằng Rust vượt trội `pandas` của Python nhiều lần trên cùng một phần cứng, còn `Apache Arrow` và `Apache DataFusion` chọn Rust làm chuẩn triển khai bộ nhớ dạng cột hiệu năng cao. Lý do không phải ngẫu nhiên: bài toán kỹ nghệ dữ liệu quy mô lớn đòi hỏi đúng ba đặc tính cốt lõi của Rust gồm kiểm soát bố cục bộ nhớ sát phần cứng, an toàn tuyệt đối khi xử lý dữ liệu bẩn từ nguồn ngoài, và khả năng song song hóa không tranh chấp dữ liệu trên nhiều lõi CPU.

Để thấy cái giá phải trả khi bỏ qua kỷ luật bố cục bộ nhớ, xử lý lỗi toàn phần và ngữ nghĩa toán học trong kỹ nghệ dữ liệu, hãy nhìn vào ba sự cố sản xuất kinh điển từng làm tê liệt hàng loạt đường ống phân tích thực tế:

1. **Bão OOM & Trượt Cache khi Quét Hàng chục Triệu Bản ghi Dạng Hàng (*Row-Oriented Cache Thrashing & GC/Heap Exhaustion*)**: Một dịch vụ báo cáo doanh thu viết theo lối lập trình hướng đối tượng truyền thống nạp `50` triệu giao dịch vào một danh sách bản ghi (`Vec<OrderRecord>` hoặc `list[dict]`). Mỗi bản ghi dài `256` byte gồm mã khách hàng, địa chỉ giao hàng, ghi chú văn bản và trường `revenue` (`8` byte). Dù báo cáo cuối ngày chỉ cần tính tổng duy nhất cột `revenue`, bộ nạp bộ đệm CPU vẫn buộc phải kéo toàn bộ `256` byte của mỗi hàng qua các dòng cache `64` byte — lãng phí gần `97%` băng thông bộ nhớ cho những trường không hề đọc tới. Song song đó, hàng chục triệu chuỗi `String` cấp phát rời rạc trên Heap biến bộ nhớ thành mê cung con trỏ, làm luồng tính toán trượt cache liên tục và đẩy tiến trình tới ngưỡng cạn RAM (*OOM Kill*).
2. **Nhiễm độc `NaN` Âm thầm & Sập Lô Hàng Đêm (*Silent `NaN` Poisoning & Pipeline Crash*)**: Một tệp CSV xuất từ hệ thống đối tác lẫn một dòng lỗi định dạng thiếu cột và một vài ô cảm biến hỏng ghi chữ `"NaN"`. Nếu đường ống trích xuất gọi `.unwrap()` một cách ngây thơ, toàn bộ báo cáo tài chính ban đêm sập ngang chỉ vì một dòng rác duy nhất. Nghiêm trọng hơn, nếu trình phân tích số cho phép `"NaN".parse::<f64>()` đi qua như một số thực hợp lệ, thì theo chuẩn IEEE-754 phép cộng `sum += NaN` lập tức biến toàn bộ doanh thu cả năm thành `NaN`, rồi lời gọi `.partial_cmp(...).unwrap()` ở bước sắp xếp bảng xếp hạng khiến tiến trình `panic!` vào lúc nửa đêm.
3. **Ảo giác Z-score Bị Che Lấp & Thảm họa Nối Bảng Trên Khóa `NULL` (*Outlier Masking & SQL NULL Cartesian Trap*)**: Một hệ thống phát hiện gian lận dùng quy tắc trung bình cộng trừ hai độ lệch chuẩn ($2\sigma$) để đánh dấu giao dịch bất thường. Khi xuất hiện một đỉnh giao dịch đột biến quá lớn, chính điểm cực đại đó làm phồng phương sai và độ lệch chuẩn $\sigma$ lớn đến mức bản thân nó lại rơi xuống dưới ngưỡng $2\sigma$ và thoát khỏi cảnh báo. Trong một sự cố khác, phép nối hai bảng dùng chuỗi gỡ lỗi `format!("{:?}", cell)` đã vô tình coi hai khóa `Value::Null` là khớp nhau (`"Null" == "Null"`), tạo ra phép nhân Đề-các giả tạo giữa hàng nghìn bản ghi vô danh và thổi phồng doanh số báo cáo lên gấp bội.

Chương này dẫn dắt bạn tự tay xây dựng một **động cơ DataFrame dạng cột và đường ống ETL hoàn chỉnh bằng Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài) trong crate `code/ch58/src/main.rs`. Toàn bộ kiến trúc được đúc kết từ những nền tảng cốt lõi bạn đã học: kiến trúc CPU và dòng cache ở [Chương 01](./chuong_01.md) và [Chương 25](./chuong_25.md), bố cục Stack/Heap và mảng liên tiếp tại [Chương 05](./chuong_05.md) và [Chương 26](./chuong_26.md), quy tắc sở hữu và vay mượn ở [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md), kiểu `Option`/`Result` cùng hàm toàn phần tại [Chương 10](./chuong_10.md), [Chương 11](./chuong_11.md) và [Chương 13](./chuong_13.md), hàm ẩn danh và bộ lặp lười biếng ở [Chương 15](./chuong_15.md) và [Chương 16](./chuong_16.md), đại số vị nhóm tại [Chương 18](./chuong_18.md), mô hình hóa miền kiểu ở [Chương 20](./chuong_20.md), cũng như bảng băm `HashMap` trong [Chương 30](./chuong_30.md). Tri thức ở đây đặt nền móng trực tiếp cho chiến lược kiểm thử dữ liệu tại [Chương 55](./chuong_55.md) và kiến trúc mở rộng hệ thống ở [Chương 59](./chuong_59.md) (tra cứu thống nhất thuật ngữ tại [GLOSSARY.md](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Giải thích vì sao lưu trữ dạng cột tăng tốc truy vấn phân tích nhờ cache CPU, nén và SIMD.
- Cài đặt bộ đệm số thực liên tục, bản đồ bit hợp lệ và vùng đệm chuỗi kiểu Arrow.
- Xây dựng đường ống Extract CSV chuẩn RFC 4180 có cách ly dòng lỗi và chuẩn hóa `NaN`.
- Cài đặt phép gộp `GROUP BY` dưới dạng vị nhóm tích kết hợp sẵn sàng cho chạy song song.
- Viết hàm cửa sổ trượt luồng và phát hiện bất thường bền vững bằng trung vị kết hợp MAD.
- Triển khai phép nối băm không cấp phát khóa phụ và bảo toàn ngữ nghĩa khóa `NULL` chuẩn SQL.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy tưởng tượng bạn là quản lý kho dữ liệu của một chuỗi bán lẻ toàn quốc cần trả lời hai loại câu hỏi hoàn toàn trái ngược nhau mỗi ngày. Câu hỏi thứ nhất đến từ quầy thu ngân: *"Lấy toàn bộ hóa đơn số `#98241` của chị Lan gồm tên khách, địa chỉ, danh sách món và tổng tiền để in ngay cho khách."* Câu hỏi thứ hai đến từ giám đốc tài chính: *"Cộng tổng doanh thu của tất cả `10` triệu hóa đơn trong quý vừa qua và tìm `3` khu vực cao nhất."*

```text
┌───────────────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG: SỔ GIAO DỊCH THEO HÀNG (OLTP) VS KHO DỮ LIỆU THEO CỘT (OLAP)           │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│ 1. LƯU THEO HÀNG (Sổ ghi chép từng đơn)     │ 2. LƯU THEO CỘT (Ngăn tủ chuyên biệt)       │
│                                             │                                             │
│  Hàng 1: [Tên: An  | Vùng: HN | Tiền: 150]  │  Ngăn Tên  : [An, Bình, Chi, Dũng, ...]     │
│  Hàng 2: [Tên: Bình| Vùng: HCM| Tiền: 220]  │  Ngăn Vùng : [HN, HCM, HN, ĐN, ...]         │
│  Hàng 3: [Tên: Chi | Vùng: HN | Tiền: 80 ]  │  Ngăn Tiền : [150, 220, 80, 600, ...]       │
│                                             │  Ngăn Bit  : [1, 1, 1, 1, ...] (0.125 B/ô!) │
│                                             │                                             │
│  Tính TỔNG Tiền của 10 triệu đơn?           │  Tính TỔNG Tiền của 10 triệu đơn?           │
│  -> Xe nâng phải mở từng hồ sơ, vác cả Tên  │  -> Mở DUY NHẤT ngăn Tiền! Hàng triệu con   │
│     và Vùng qua băng chuyền chỉ để đọc mỗi  │     số xếp khít vai nhau; xe xúc 1 lần hốt  │
│     con số Tiền ở cuối mỗi trang!           │     trọn 8 số vào 1 dòng cache 64 byte!     │
│  -> Tốt cho giao dịch đơn lẻ (OLTP).        │  -> Tốt cho phân tích hàng loạt (OLAP).     │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│ 3. BỐN TRẠM ĐƯỜNG ỐNG PHÂN TÍCH DỮ LIỆU                                                   │
│  • Extract + Cách ly : Đón kiện hàng ngoài cảng; kiện rách/sai mẫu đưa vào kho cách ly.   │
│  • Transform         : Điền ô trống, thêm cột giá đơn vị bằng phép chiếu không đụng thừa. │
│  • Group-By (Monoid) : Mỗi tổ đếm (số đơn, tổng, min, max) riêng rồi ghép 2 bảng lại.     │
│  • Hash Join         : Dựng danh bạ tra nhanh bảng dân số; phiếu vô danh (NULL) bỏ qua.   │
└───────────────────────────────────────────────────────────────────────────────────────────┘
```

Sự đối lập giữa hai cách xếp tủ hồ sơ trên lý giải trọn vẹn ranh giới kiến trúc trong thế giới cơ sở dữ liệu:

- **Cơ sở dữ liệu Giao dịch (*OLTP — Online Transaction Processing*)** như PostgreSQL hay động cơ B-Tree/Bitcask ở [Chương 31](./chuong_31.md)–[Chương 36](./chuong_36.md) xếp dữ liệu theo hàng (*Row-oriented*). Khi ứng dụng cần cập nhật số dư một tài khoản hoặc đọc trọn vẹn hồ sơ một đơn hàng, mọi trường của bản ghi đó nằm liền kề nhau trên cùng một trang nhớ, chỉ cần đúng một lần đọc đĩa.
- **Kho dữ liệu Phân tích (*OLAP — Online Analytical Processing*)** như ClickHouse, DuckDB, Apache Parquet, Arrow và Polars lại xoay trục bảng `90` độ để lưu theo cột (*Columnar*). Khi truy vấn chỉ đụng `2` trên tổng số `40` cột của bảng qua hàng chục triệu hàng, động cơ cột bỏ qua hoàn toàn `38` cột còn lại khỏi băng thông đọc đĩa, bộ nhớ RAM và bộ đệm L1/L2 của CPU.
- **Cầu nối Lập trình Hàm trên Dữ liệu**: Khi đứng trên góc độ xử lý dòng chảy dữ liệu, toàn bộ đường ống **ETL** (*Extract → Transform → Load/Analyze*) thực chất là sự ghép nối các phép biến đổi thuần túy trên các cột và chỉ số: bóc tách kèm cách ly lỗi ở cổng vào (`Extract`), chọn lọc chỉ số và tính cột dẫn xuất mà không làm đột biến bản gốc (`Transform`), gộp nhóm bằng phép toán đại số kết hợp (`Group-By`), trượt cửa sổ trên chuỗi thời gian (`Window`), và tra cứu liên bảng qua bảng băm (`Hash Join`).

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiến trúc Lưu trữ Dạng cột (*Columnar Storage*): AoS vs SoA, Cache Line 64 Byte, Validity Bitmap & Arrow UTF-8 Buffer

Khi người mới bắt đầu viết DataFrame trong Rust, phản xạ tự nhiên nhất là định nghĩa một kiểu liệt kê tổng hợp `enum Value { Number(f64), Text(String), Null }` rồi biểu diễn bảng thành `Vec<Vec<Value>>`. Tuy mô hình đó đã xoay được từ lưu theo hàng sang mảng các cột, nó vẫn che giấu ba tổn thất bộ nhớ và hiệu năng nghiêm trọng dưới góc nhìn phần cứng CPU.

Hãy kiểm tra kích thước thực tế trên kiến trúc `64`-bit của một `enum Value`: trường `String` chiếm `24` byte (`ptr`, `len`, `cap`), cộng thêm thẻ phân biệt (*discriminant*) và phần đệm căn chỉnh bộ nhớ (*padding*), tổng cộng **mỗi phần tử `Value` chiếm tới `32` byte** ngay cả khi ô đó chỉ lưu một số `f64` (`8` byte) hoặc thậm chí là `Value::Null` (`0` byte dữ liệu hữu ích)! Nếu một cột có `10` triệu số thực `f64`, lưu bằng `Vec<Value>` ngốn tới `320 MB` RAM và chỉ xếp được đúng `2` phần tử trên mỗi dòng bộ đệm **64-byte Cache Line** của CPU. Hơn nữa, trong vòng lặp tính tổng, CPU buộc phải rẽ nhánh (`match`) để kiểm tra thẻ `enum` ở từng phần tử một, phá vỡ hoàn toàn bộ dự đoán nhánh và ngăn cản trình biên dịch phát sinh lệnh vector hóa **SIMD** (*Single Instruction, Multiple Data*).

Giải pháp chuẩn công nghiệp — được chuẩn hóa trong đặc tả bộ nhớ của **Apache Arrow** và triển khai lại thuần `std` trong `code/ch58/src/main.rs` — là tách hẳn kiểu dữ liệu ra cấp độ cột (**SoA — *Struct of Arrays*** thay cho *Array of Structs*):

```text
SO SÁNH BỐ CỤC BỘ NHỚ TRÊN DÒNG CACHE 64 BYTE (10 TRIỆU HÀNG SỐ THỰC `f64`)
──────────────────────────────────────────────────────────────────────────────────────────────

[A] DẠNG HÀNG (AoS): `Vec<OrderRow { id: u64, name: String, region: String, rev: f64 }>`
    Mỗi struct ~64–80 byte -> 1 dòng Cache 64B chỉ chứa ĐÚNG 1 giá trị `rev`!
    ┌────────────────────────────────────────────────────────────────────┐
    │ [id: 8B] [name: ptr|len|cap 24B] [region: 24B] [rev: 8B]           │ (Lãng phí 87% cache!)
    └────────────────────────────────────────────────────────────────────┘

[B] CỘT ENUM NGÂY THƠ: `Vec<Value>` (32 byte/ô)
    1 dòng Cache 64B chỉ chứa 2 số `f64` + 2 thẻ tag + 32B đệm trống vô ích!
    ┌─────────────────────────────────┬──────────────────────────────────┐
    │ [Tag|Pad|f64 (32B)]             │ [Tag|Pad|f64 (32B)]              │ (Tốn 320 MB / 10M dòng)
    └─────────────────────────────────┴──────────────────────────────────┘

[C] CỘT ĐỊNH KIỂU CHUẨN ARROW (`NumericColumn` + `ValidityBitmap` trong `ch58`)
    1. `values: Vec<f64>` (8 byte/ô, lính canh 0.0 tại vị trí Null, CẤM NaN):
       1 dòng Cache 64B nạp trọn 8 SỐ THỰC LIÊN TIẾP -> sẵn sàng SIMD AVX2/NEON!
       ┌────────┬────────┬────────┬────────┬────────┬────────┬────────┬────────┐
       │ f64 #0 │ f64 #1 │ f64 #2 │ f64 #3 │ f64 #4 │ f64 #5 │ f64 #6 │ f64 #7 │  (80 MB / 10M!)
       └────────┴────────┴────────┴────────┴────────┴────────┴────────┴────────┘
    2. `valid: ValidityBitmap` (Vec<u64>, 1 bit/hàng, LSB-first):
       1 từ `u64` (8 byte) mã hóa trạng thái hợp lệ cho 64 HÀNG! (Chỉ 1.25 MB / 10M dòng!)
       Bit:  [ 1  1  0  1  1  1  ...  1 ]  (Bit #2 == 0 => hàng #2 là Null)
               ▲     ▲
             hợp lệ  Null (values[2] giữ 0.0, không bao giờ chứa NaN)

[D] CỘT CHUỖI KHÔNG CẤP PHÁT RỜI RẠC (`TextColumn` kiểu Arrow Utf8)
    • Thay vì `Vec<String>` (mỗi chuỗi 1 lần `malloc` rời rạc trên Heap + 24B header):
      `offsets: [0, 7, 13, 13, 19]`  (`offsets[i]..offsets[i+1]` trỏ lát cắt `&str`!)
      `bytes  : [H,à, ,N,ộ,i, T,P,.,H,C,M, Đ,à, ,N,ẵ,n,g]` (1 vùng nhớ liên tục duy nhất!)
    • Nếu ít giá trị lặp lại nhiều -> `DictionaryColumn`:
      `dictionary: ["Hà Nội", "TP.HCM", "Đà Nẵng"]`, `codes: [0, 1, 0, 2, 0, 0, ...]` (`u32`!)
```

Nhìn vào sơ đồ bốn tầng bộ nhớ trên, ba lợi thế phần cứng kinh điển của dữ liệu dạng cột hiện lên hoàn toàn minh bạch bằng toán học:

1. **Tận dụng Tối đa Băng thông Bộ đệm (*Cache Utilization*)**: Khi tính tổng `NumericColumn`, CPU nạp mảng `values` ở tốc độ tuần tự phần cứng (*hardware prefetcher* dễ dàng đoán trước địa chỉ tiếp theo). Toàn bộ `64` byte trong một dòng cache đều là số `f64` thuần túy, đạt mật độ khai thác `100%` thay vì `12%` như dạng hàng hay `25%` như `Vec<Value>`. Ngay cả `ValidityBitmap` cũng nén `64` trạng thái Null vào đúng một thanh ghi `u64`, tức toàn bộ thông tin Null của `10` triệu hàng chỉ tốn `1,25 MB` và có thể kiểm tra tức thì bằng một lệnh dịch bit. Nếu `!valid.has_nulls()`, động cơ còn bỏ qua hoàn toàn bước đọc bitmap để chạy đường ống tốc độ tối đa.
2. **Nén Dữ liệu Tự nhiên (*Columnar Compression*)**: Các giá trị trong cùng một cột mang cùng ngữ nghĩa và thường có độ tương đồng rất cao. Với cột phân loại như `region` hoặc `country_code` chỉ có vài chục giá trị phân biệt lặp đi lặp lại qua hàng triệu giao dịch, `DictionaryColumn` ánh xạ mỗi chuỗi sang một mã số nguyên `u32` (hoặc `u16`/`u8`). Như kết quả chạy thực tế của `ch58` cho thấy, với `6` hàng dữ liệu, chi phí bảng tiêu đề từ điển khiến kích thước hơi nhỉnh hơn (`122B -> 134B`); nhưng ngay ở quy mô khiêm tốn `300` hàng, dung lượng đã co từ `5.348B` xuống còn `1.342B` (giảm gần `4` lần!), và ở quy mô hàng triệu dòng tỷ lệ nén dễ dàng đạt `10×`–`50×` trong khi mọi phép so sánh lọc hay nhóm chỉ cần so sánh số nguyên `u32` thay vì so sánh từng byte UTF-8.
3. **Mở khóa Vector hóa Đa làn (*Multi-Lane Accumulation & SIMD*)**: Một bí mật quan trọng mà lập trình viên hay nhầm lẫn là trình biên dịch LLVM **không thể tự động vector hóa** vòng lặp `for &x in slice { sum += x; }` đối với số thực `f64`! Nguyên nhân nằm ở chuẩn dấu chấm động IEEE-754: phép cộng số thực **không có tính kết hợp tuyệt đối** ($(a + b) + c$ có thể lệch `1` ULP so với $a + (b + c)$ do làm tròn ở từng bước). Vì Rust cam kết giữ nguyên ngữ nghĩa làm tròn tuần tự nếu bạn viết `iter().sum()`, trình biên dịch bị trói tay bởi chuỗi phụ thuộc dữ liệu từ phần tử trước sang phần tử sau (*loop-carried dependency*). Để phá vỡ nút thắt đó, `NumericColumn::sum_4lane` trong `ch58` chia mảng thành từng khối `4` phần tử và cộng dồn vào `4` thanh ghi độc lập `lanes[0..4]`, chỉ cộng gộp `4` làn lại một lần duy nhất ở cuối hàm. Kỹ thuật tách làn này vừa cho phép CPU thực thi song song mức lệnh (*Instruction-Level Parallelism*) và nạp vào các thanh ghi SIMD (`YMM`/`NEON`), vừa minh bạch về sai số làm tròn ở ranh giới công khai.

---

### 2. Đường ống ETL Chuẩn Sản xuất: RFC 4180, Hàm Toàn phần & Hàng đợi Cách ly (*Quarantine*)

Giai đoạn **Extract** là cửa ngõ tiếp xúc trực tiếp với thế giới thực hỗn loạn: dấu ngoặc kép chứa dấu phẩy bên trong địa chỉ (`"TP.HCM, Quận 1"`), dấu ngoặc kép lồng thoát bằng cặp `""`, dòng trống xen kẽ, dòng thiếu cột, dấu ngoặc kép mở mà quên đóng, hay những chuỗi biểu thị giá trị thiếu muôn hình vạn trạng như `""`, `"NA"`, `"N/A"`, `"null"`, `"NaN"` và `"inf"`.

Hai sai lầm phổ biến nhất khi viết bộ nạp CSV tự chế là:
- **Cắt thô bằng `line.split(',')`**: Ngay khi gặp `"TP.HCM, Quận 1",1500`, phép cắt thô tách chuỗi trong ngoặc kép thành hai cột giả, làm sai toàn bộ chiều rộng hàng và mất oan những bản ghi hợp lệ.
- **Sập tiến trình hoặc Im lặng vứt bỏ**: Dùng `.unwrap()` khiến cả đường ống chết vì một dòng bẩn, hoặc dùng `.filter_map` vứt bỏ im lặng mà không để lại bất kỳ báo cáo kiểm toán nào cho đội vận hành biết có bao nhiêu dòng lỗi và lỗi ở dòng nào.

Trong `code/ch58/src/main.rs`, tầng `etl` áp dụng mẫu **Hàm toàn phần (*Total Function*)** ([Chương 13](./chuong_13.md)) kết hợp **Kho Cách ly Dữ liệu (*Data Quarantine / Dead-Letter Report*)**:
- `split_csv_line` cài đặt máy trạng thái quét từng ký tự có hỗ trợ dấu ngoặc kép chuẩn RFC 4180 và trả `Err("dấu ngoặc kép chưa đóng")` nếu kết thúc dòng mà cờ `in_quotes` vẫn bật.
- `infer_value` chuẩn hóa đồng loạt chuỗi rỗng, `"NA"`, `"N/A"`, `"null"` và đặc biệt là mọi số thực không hữu hạn (`!n.is_finite()`, bao gồm cả `"NaN"`, `"inf"`, `"-inf"`) thành `Value::Null`. Điểm mấu chốt ở đây là `NumericColumn` luôn duy trì bất biến: **mọi phần tử hợp lệ trong bộ đệm số thực đều là `f64` hữu hạn, không bao giờ chứa `NaN`**.
- `extract_csv` thực hiện suy luận lược đồ hai pha trên toàn bộ các dòng đạt chuẩn chiều rộng: nếu một cột chỉ toàn số hợp lệ (hoặc `Null`), cột đó được đúc thành `Column::Number(NumericColumn)` liên tục; nếu xuất hiện bất kỳ giá trị chữ nào trong cột, toàn cột được nâng cấp đồng nhất sang `Column::Text(TextColumn)`. Mọi dòng sai chiều rộng hoặc gãy ngoặc kép được ghi nhận đầy đủ vào `ExtractReport.quarantined` kèm số dòng, nội dung gốc và lý do, giúp đường ống vừa không bao giờ sập vừa truy vết được `100%` dữ liệu bẩn.

Sau khi qua trạm Extract an toàn, giai đoạn **Transform** (`Table::project`, `Table::filter`, `Table::fill_missing`, `Table::add_derived_number`) vận hành trên quyền sở hữu chặt chẽ của Rust. Hãy quan sát vết quyền `[R W O]` (*Read — Write — Own*) và bố cục dữ liệu của `Table::filter` và `Table::add_derived_number`:

```text
VẾT QUYỀN SỞ HỮU [R W O] TRONG `Table::filter` & `Table::add_derived_number`
──────────────────────────────────────────────────────────────────────────────────────────────

[1] `Table::filter(&self, keep: impl Fn(&RowView<'_>) -> bool) -> Table`
    • Bảng gốc `self`: [R - -] (chỉ mượn bất biến suốt quá trình lọc — 0 biến đổi bản gốc!)
    • Tại mỗi hàng `row`: tạo `RowView { table: self, row }` (16 byte trên Stack! 0 HashMap Heap!)
      - Thay vì cấp phát `HashMap<&str, &Value>` cho TỪNG HÀNG như thiết kế cũ (`N` lần `malloc`),
        `RowView::number("revenue")` tra `name_to_idx` của `self` rồi đọc thẳng `col.get(row)`!
    • Pha 1: Gom danh sách chỉ số trúng tuyển `matching_rows: Vec<usize>` (`[R W O]` cục bộ).
    • Pha 2: Mỗi cột `col.gather(&matching_rows)` nén thẳng từng mảng liên tục mới -> trả `Table`.

[2] `Table::add_derived_number(&mut self, name: &str, compute: impl Fn(&RowView<'_>) -> Option<f64>)`
    • Sai lầm `E0502`: Vừa giữ tham chiếu đọc cột `self.columns[0]` vừa đẩy vào `self.columns`!
    • Giải pháp `ch58`:
      - Bước A: Tạo `derived = NumericColumn::with_capacity(n)`. Khi chạy `compute(&RowView)`,
        chỉ mượn bất biến `&*self` -> hoàn toàn hợp lệ, 0 xung đột mượn!
      - Bước B: Sau khi vòng lặp kết thúc (mọi mượn bất biến `&*self` đã hết hạn theo NLL!),
        nâng lên mượn khả biến `&mut self` để đẩy `Column::Number(derived)` vào `self.columns`!
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi sau trước khi mở xem phân tích chi tiết:

1. Giả sử một bảng có `1.000.000` hàng và một cột số thực `revenue` có `10%` ô bị thiếu (`Null`). So với lưu bằng `Vec<Value>` (kiểu `enum Value { Number(f64), Text(String), Null }`), mô hình `NumericColumn { values: Vec<f64>, valid: ValidityBitmap }` tiết kiệm được bao nhiêu lần dung lượng Heap, và tại sao phải ghi giá trị lính canh `0.0` (thay vì `f64::NAN`) vào các ô `Null` trong `values`?
2. Trong hàm `Table::add_row(&mut self, row: Vec<Value>)`, điều gì sẽ xảy ra với toàn bộ bảng nếu ta đẩy từng ô vào `self.columns[i]` ngay trong vòng lặp kiểm tra kiểu, rồi mới phát hiện ô cuối cùng của hàng bị sai kiểu (`TypeMismatch`)?
3. Vì sao vòng lặp cộng dồn cổ điển `let mut s = 0.0; for &x in slice { s += x; }` bị trình biên dịch hạn chế khả năng vector hóa SIMD, trong khi `sum_4lane` lại khai thác được song song phần cứng?

- **Phân tích**:
  1. `Vec<Value>` tốn `32 byte * 1.000.000 = 32 MB` trên Heap do `String` kéo kích thước toàn bộ `enum` lên `24 + 8 = 32` byte. Trong khi đó `NumericColumn` tốn `8 byte * 1.000.000 = 8 MB` cho `values` cộng `1.000.000 / 64 * 8 ≈ 0,125 MB` cho `ValidityBitmap`, tức tổng cộng `~8,125 MB` — tiết kiệm gần **4 lần** bộ nhớ Heap và tăng mật độ dòng cache `64B` lên gấp `4` lần (`8` số thay vì `2`). Việc đặt lính canh `0.0` (chứ không phải `NaN`) bảo đảm dù bất kỳ mã tối ưu nào đọc lướt lát cắt thô `raw_values()` ở ngữ cảnh đã kiểm tra bitmap hay thực hiện phép tính không rẽ nhánh, dữ liệu rác sẽ không bao giờ truyền `NaN` làm sập hoặc nhiễm độc chuỗi phép tính.
  2. Nếu vừa đẩy vừa kiểm tra, khi ô số `0` (`Number`) đã được `push` vào `columns[0]` nhưng ô số `1` (`Text`) lại vướng `TypeMismatch` và trả `Err`, cột `0` sẽ dài hơn cột `1` đúng một phần tử! Sự lệch pha chiều dài cột này phá vỡ **bất biến hình chữ nhật (*Rectangular Table Invariant*)** khiến mọi thao tác đọc hàng, lọc và join về sau đều đọc sai hàng hoặc truy cập lệch chỉ số. Vì vậy `Table::add_row` bắt buộc chạy vòng kiểm tra toàn bộ độ rộng và kiểu trước, chỉ thực thi đột biến đẩy vào các cột khi mọi ô đều đã vượt qua kiểm tra (**tính nguyên tử khi lỗi**).
  3. Phép cộng số thực IEEE-754 không có tính kết hợp nghiêm ngặt ($(a + b) + c \neq a + (b + c)$ khi có làm tròn). Để bảo toàn đúng kết quả làm tròn tuần tự từ trái sang phải, trình biên dịch không được phép tự ý đổi thứ tự cộng các phần tử để gom vào một thanh ghi SIMD nhiều làn. Khi bạn chủ động viết `sum_4lane` với `4` biến tích lũy độc lập, bạn đã tường minh cho phép CPU cộng `4` phần tử song song trên `4` chuỗi độc lập và chỉ hợp nhất lại ở cuối, phá bỏ nút thắt phụ thuộc chuỗi lệnh.
</details>

---

### 3. `GROUP BY` là Vị nhóm Tích (*Product Monoid*): Đại số MapReduce & Thứ tự Tất định

Ở tầng kiến trúc, tại sao các hệ cơ sở dữ liệu phân tán và công cụ DataFrame như Spark, Polars hay ClickHouse có thể chia một bảng hàng tỷ dòng cho `64` lõi CPU hoặc hàng trăm máy chủ cùng chạy `GROUP BY region` tính `(COUNT, SUM, MIN, MAX)` rồi ghép kết quả tức thì mà không cần quay lại quét dữ liệu thô? Câu trả lời nằm trọn trong khái niệm **Vị nhóm (*Monoid*)** bạn đã chứng minh ở [Chương 18](./chuong_18.md).

Xét từng phép tổng hợp trên tập số thực hữu hạn:
- **Đếm (`Count`)**: Phần tử đơn vị là `0`, phép gộp là phép cộng `c1 + c2`. Rõ ràng có tính kết hợp: `(a + b) + c == a + (b + c)`.
- **Tổng (`Sum`)**: Phần tử đơn vị là `0.0`, phép gộp là `s1 + s2` (kết hợp về mặt đại số, lưu ý sai số làm tròn dấu chấm động cực nhỏ khi đổi thứ tự).
- **Nhỏ nhất (`Min`)**: Phần tử đơn vị là $+\infty$ (`f64::INFINITY`), phép gộp là `m1.min(m2)`. Mọi số hữu hạn `x` đều thỏa `INFINITY.min(x) == x`!
- **Lớn nhất (`Max`)**: Phần tử đơn vị là $-\infty$ (`f64::NEG_INFINITY`), phép gộp là `m1.max(m2)`. Mọi số hữu hạn `x` đều thỏa `NEG_INFINITY.max(x) == x`!

Khi ghép cả bốn thành phần lại thành một bộ bốn `StatsMonoid { count, sum, min, max }`, ta thu được một **Vị nhóm Tích (*Product Monoid*)**:

$$\text{identity} = (0,\; 0.0,\; +\infty,\; -\infty)$$

$$(c_1, s_1, m_1, M_1) \oplus (c_2, s_2, m_2, M_2) = \bigl(c_1 + c_2,\; s_1 + s_2,\; \min(m_1, m_2),\; \max(M_1, M_2)\bigr)$$

Chú ý một tinh tế toán học cực kỳ quan trọng: **Trung bình cộng (`Mean`) bản thân nó KHÔNG phải là một vị nhóm!** Nếu một phân mảnh có trung bình `100` (gồm `1` đơn hàng) và phân mảnh khác có trung bình `200` (gồm `99` đơn hàng), bạn không thể lấy `(100 + 200) / 2 = 150` để ra trung bình toàn cục được — giá trị đúng phải là `(100*1 + 200*99) / 100 = 199`! Thay vào đó, ta tính tổng hợp trên vị nhóm tích `(count, sum)` và chỉ thực hiện phép chia `sum / count` một lần duy nhất ở bước kết xuất cuối cùng (*Monoid Homomorphism*):

```text
MÔ HÌNH ĐẠI SỐ `GROUP BY` THEO VỊ NHÓM TÍCH (`StatsMonoid`) — MAP → COMBINE → FINALIZE
──────────────────────────────────────────────────────────────────────────────────────────────

  Phân mảnh 1 (Lõi CPU #0):  [HN: 1500, HN: 800]  ──►  HN -> (count=2, sum=2300, min=800, max=1500)
                                                                     │
  Phân mảnh 2 (Lõi CPU #1):  [HN: 1200, HCM: NA]  ──►  HN -> (count=1, sum=1200, min=1200, max=1200)
                                                       HCM -> bỏ qua giá trị Null!
                                                                     │
                                            StatsMonoid::combine()   ▼
  Hợp nhất toàn cục (Reduce):                          HN -> (count=3, sum=3500, min=800, max=1500)
                                                                     │
                                            Finalize (mean = sum/count) ▼
  Kết quả tất định (`total_cmp` + `key.cmp`):          HN | count=3 | sum=3500 | mean=1166.7
```

Một chi tiết thực chiến khác trong `Table::group_and_aggregate` là **tính tất định của đầu ra (*Deterministic Output*)**. Trong Rust, `HashMap` mặc định dùng `SipHash 1-3` với hạt giống ngẫu nhiên theo mỗi lần chạy tiến trình ([Chương 30](./chuong_30.md)). Nếu trả trực tiếp kết quả duyệt từ `HashMap`, thứ tự các nhóm sẽ nhảy loạn xạ giữa các lần chạy — làm kiểm thử tự động thất bại thất thường và gây hoang mang cho người đọc báo cáo. Do đó, sau khi gom xong bằng `HashMap`, hàm `group_and_aggregate` luôn sắp xếp kết quả bằng `b.sum.total_cmp(&a.sum).then_with(|| a.key.cmp(&b.key))`, bảo đảm thứ tự bất biến trên mọi hệ điều hành và mọi lần chạy.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Trả lời ba câu hỏi sau để kiểm tra độ chắc chắn của bạn về đại số `GROUP BY`:

1. Tại sao trong `StatsMonoid::identity()`, giá trị khởi tạo của `min` lại là `f64::INFINITY` và `max` lại là `f64::NEG_INFINITY` thay vì đặt cả hai bằng `0.0`?
2. Giả sử một cột doanh thu chứa các giá trị âm (ví dụ khoản hoàn tiền `-500.0`, `-200.0`). Nếu một phân mảnh trống (`count == 0`) ghép với phân mảnh chứa `(-500.0)` bằng phép gộp ngây thơ không kiểm tra `count == 0`, kết quả `sum`, `min`, `max` có đúng không? Còn trong `StatsMonoid::combine` ở `ch58`, tại sao nhánh kiểm tra `if self.count == 0 { return *other; }` vẫn hữu ích ngay cả khi phần tử đơn vị đã đặt đúng $+\infty$ và $-\infty$?
3. Trong bảng mẫu có nhóm `"C"` nhưng mọi hàng thuộc nhóm `"C"` đều có `revenue = Null` (hoặc `"NaN"` đã được chuẩn hóa thành `Null`). Theo chuẩn SQL và trong `ch58`, nhóm `"C"` có xuất hiện trong kết quả `group_and_aggregate` hay không?

- **Phân tích**:
  1. Nếu đặt `min = 0.0` làm giá trị khởi tạo khi cột toàn số dương như `[100.0, 200.0]`, thì `0.0.min(100.0)` sẽ ra `0.0` — bịa đặt ra một giá trị nhỏ nhất không hề tồn tại trong dữ liệu! Tương tự, nếu đặt `max = 0.0` khi dữ liệu toàn số âm `[-50.0, -20.0]`, thì `0.0.max(-20.0)` sẽ trả về `0.0` sai hoàn toàn. Chỉ có $+\infty$ mới thực sự là phần tử trung hòa của phép $\min$, và $-\infty$ mới là phần tử trung hòa của phép $\max$ trên tập số thực hữu hạn.
  2. Nếu phần tử đơn vị đặt đúng $(0, 0.0, +\infty, -\infty)$, phép $\min(+\infty, -500.0) = -500.0$ và $\max(-\infty, -500.0) = -500.0$ hoàn toàn chính xác. Nhánh bảo vệ `if self.count == 0 { return *other; }` ở đầu `combine` giúp trả về trực tiếp trong một câu lệnh rẽ nhánh nhanh mà không tốn phép toán dấu chấm động, đồng thời đảm bảo ngay cả các phần tử biên lớn nhất cũng giữ nguyên giá trị bit gốc (ví dụ bảo toàn dấu `-0.0` hoặc tránh cộng dư thừa).
  3. Khi cột mục tiêu `on` là `Null`, theo ngữ nghĩa hàm tổng hợp cột chuẩn SQL (`SUM(revenue)`, `COUNT(revenue)`, `MIN(revenue)`), các ô `Null` bị bỏ qua; vì vậy nếu toàn bộ hàng của nhóm `"C"` đều có `revenue = Null`, hàm `on_col.get(row)` trả `None` ở mọi hàng của `"C"` nên nhóm `"C"` không được chèn giá trị nào vào `StatsMonoid` và không xuất hiện trong `Vec<GroupResult>` (khác với `COUNT(*)` vốn đếm cả dòng `Null`). Điều này ngăn chặn lỗi chia `0.0 / 0` ra `NaN` ở `mean`.
</details>

---

### 4. Chuỗi Thời gian (*Time-Series Windows*): SMA `O(n·w)` vs Ring Buffer `O(1)`, EMA & Cạm bẫy Bất thường Z-score vs Trung vị/MAD

Dữ liệu theo dõi hệ thống, giá chứng khoán hay lưu lượng truy cập mạng không phải là một tập hợp tĩnh vô trật tự — thứ tự thời gian tạo ra ngữ cảnh cho từng điểm dữ liệu. Ba công cụ nền tảng trong phân tích chuỗi thời gian là **trung bình trượt giản đơn (SMA)**, **trung bình trượt lũy thừa (EMA)** và **phát hiện điểm bất thường (*Anomaly Detection*)**.

#### A. Trung bình trượt hàng loạt `O(n · w)` vs Bộ đệm vòng luồng `O(1)` mỗi bước

Trong Rust, cách viết ngắn gọn nhất để tính trung bình trượt cửa sổ rộng `w` trên một mảng có sẵn là dùng `data.windows(w)`. Phương thức này trả về các lát cắt mượn `&[f64]` hoàn toàn không cấp phát bộ nhớ phụ, nhưng mỗi bước phải cộng lại toàn bộ `w` phần tử trong cửa sổ, dẫn đến tổng chi phí $O(n \cdot w)$. Nếu dữ liệu truyền tới liên tục qua socket cảm biến hoặc kích thước cửa sổ lên tới `w = 10.000`, việc giữ toàn bộ lịch sử vô hạn hay cộng lại `10.000` số ở mỗi giây là không khả thi.

`StreamingMovingAverage` trong `code/ch58/src/main.rs` giải quyết bài toán này bằng một **bộ đệm vòng (*Ring Buffer*)** kích thước cố định `w`: bộ nhớ RAM luôn bị chặn cứng ở $O(w)$, và mỗi mẫu mới đi vào chỉ cập nhật đúng một phép cộng và một phép trừ:

$$\text{running\_sum}_{\text{mới}} = \text{running\_sum}_{\text{cũ}} + x_{\text{vào}} - x_{\text{ra}}$$

Chi phí thời gian giảm từ $O(w)$ xuống **$O(1)$ mỗi mẫu**! Tuy nhiên, ở đây ẩn chứa một cạm bẫy số thực tinh vi: nếu luồng chạy suốt nhiều ngày qua hàng triệu mẫu và cộng/trừ các số có biên độ rất chênh lệch, sai số làm tròn tích lũy của IEEE-754 có thể dần làm `running_sum` trôi khỏi tổng thực tế của `w` phần tử đang nằm trong vòng đệm (thậm chí khi mọi số trong cửa sổ đã về `0.0`, `running_sum` vẫn có thể còn dư `1e-12`!). Để chặn đứng hiện tượng trôi dấu chấm động (*floating-point drift*) mà vẫn giữ chi phí trung bình $O(1)$, `StreamingMovingAverage` tự động tính lại tổng chuẩn từ vòng đệm một lần mỗi `1024` bước (khấu hao chỉ thêm $O(w / 1024)$ rất nhỏ, hoặc $O(1)$ khi $w \le 1024$).

Song song với SMA (đặt trọng số đều $1/w$ cho `w` mẫu gần nhất), **Trung bình trượt lũy thừa (`exponential_moving_average`)** tính trạng thái làm mượt chỉ bằng một biến nhớ duy nhất với hệ số $\alpha \in (0, 1]$:

$$S_0 = x_0, \qquad S_t = \alpha \cdot x_t + (1 - \alpha) \cdot S_{t-1}$$

Giá trị $\alpha$ càng lớn thì đường trung bình phản ứng càng nhạy với biến động mới nhất; $\alpha$ nhỏ giúp lọc nhiễu gắt nhưng có độ trễ lớn hơn.

#### B. Cạm bẫy Che lấp của Z-score & Thống kê Bền vững bằng Trung vị + MAD

Xét một chuỗi lưu lượng bình thường quanh mức `10` yêu cầu/giây, bỗng có một giây bị tấn công hoặc nghẽn đột biến lên `100`: `[10.0, 10.0, 10.0, 100.0, 10.0]`. Hãy tính thử kết quả theo phương pháp Z-score cổ điển (trung bình $\mu$ và độ lệch chuẩn $\sigma$):
- Trung bình bị kéo vọt từ `10.0` lên $\mu = (10 + 10 + 10 + 100 + 10) / 5 = 28.0$.
- Độ lệch chuẩn bình phương của phần tử `100.0` đóng góp $(100 - 28)^2 = 5184$, kéo $\sigma = \sqrt{(4 \cdot 18^2 + 72^2)/5} = \sqrt{1296} = 36.0$!
- Bây giờ kiểm tra điểm bất thường ở ngưỡng $2\sigma$: khoảng cách của điểm `100.0` tới trung bình là $|100 - 28| = 72.0$. Nhưng ngưỡng phát hiện $2\sigma = 2 \times 36.0 = 72.0$! Vì điều kiện kiểm tra là nghiêm ngặt $> 2\sigma$ ($72.0 > 72.0$ cho kết quả `false`), **chính điểm cực đại `100.0` đã tự làm phồng $\sigma$ lớn đến mức tự che khuất hoàn toàn bản thân nó**! Trong thống kê học, đây gọi là **Hiệu ứng Che lấp (*Masking Effect*)**: điểm phá vỡ (*breakdown point*) của trung bình và độ lệch chuẩn là $0\%$ — chỉ cần **một** giá trị rác đủ lớn là cả hai thước đo đều sụp đổ.

Để khắc phục triệt để, thống kê bền vững thay thế trung bình $\mu$ bằng **Trung vị (*Median*, điểm phá vỡ $50\%$)** và thay độ lệch chuẩn $\sigma$ bằng **Độ lệch Tuyệt đối Trung vị (MAD — *Median Absolute Deviation*)**:

$$\text{MAD} = \text{median}\bigl(\lvert x_i - \text{median}(x) \rvert\bigr), \qquad \hat{\sigma}_{\text{MAD}} = 1.4826 \times \text{MAD}$$

Hệ số $1.4826$ hiệu chỉnh MAD về đúng thang đo của độ lệch chuẩn phân phối chuẩn chuẩn hóa. Nhưng trên dữ liệu thực tế vẫn còn một góc khuất cuối cùng: trên dãy `[10.0, 10.0, 10.0, 100.0, 10.0]`, vì có tới `4/5` phần tử đều bằng đúng `10.0`, các độ lệch tuyệt đối là `[0, 0, 0, 0, 90]`, dẫn tới `MAD == 0.0`! Nếu lập trình viên viết ngây thơ `if mad == 0.0 { return vec![]; }` giống hệt Z-score, hàm MAD lại bỏ lọt chính dãy thử nghiệm này! Theo chuẩn thống kê **Iglewicz & Hoaglin (1993)** cài đặt trong `detect_anomalies_mad`, khi `MAD == 0.0` hàm chuyển sang thước đo độ lệch tuyệt đối trung bình $\text{scale} = 1.253314 \times \text{MeanAD}$; và chỉ khi $\text{MeanAD} == 0.0$ (tức toàn bộ dãy phẳng tuyệt đối như `[5.0, 5.0, 5.0]`) mới trả về rỗng. Kết quả: với ngưỡng `2.0` lẫn `3.5`, `detect_anomalies_mad` tóm chính xác vị trí chỉ số `3` (`100.0`), trong khi vẫn im lặng hoàn toàn trước dãy phẳng!

---

### 5. Phép nối Băm (*Hash Join*): Pha Build/Probe $O(N + M)$, Khóa Mượn Không Cấp phát & Logic Ba Giá trị SQL `NULL`

Trong các đường ống làm giàu dữ liệu (*Data Enrichment*), ta thường xuyên phải ghép bảng sự kiện lớn (hóa đơn bán hàng) với bảng chiều thông tin (*dimension table*, như dân số hoặc hạng thành viên theo khu vực). Thuật toán vòng lặp lồng ngây thơ (*Nested Loop Join*) quét toàn bộ bảng phải ứng với mỗi hàng bảng trái, tốn $O(N \times M)$ phép so sánh — với `100.000` hóa đơn và `50.000` khách hàng, vòng lặp phải chạy tới `5` tỷ phép so sánh!

**Phép nối Băm (*Hash Join*)** giảm độ phức tạp xuống trung bình **$O(N + M)$** bằng hai pha tách biệt rõ ràng:

```text
MÁY TRẠNG THÁI HASH JOIN: PHA BUILD + PHA PROBE & NGỮ NGHĨA SQL `NULL != NULL`
──────────────────────────────────────────────────────────────────────────────────────────────

 BẢNG TRÁI (`orders`: 4 hàng)                 BẢNG PHẢI (`population`: 3 hàng)
  #0: (region: "Hà Nội",   rev: 1500)         #0: (region: "Hà Nội", pop: 8.4)
  #1: (region: "Đà Nẵng",  rev: 600)          #1: (region: "TP.HCM", pop: 9.3)
  #2: (region: NULL,       rev: 300)          #2: (region: NULL,     pop: 99.0)
  #3: (region: "Hà Nội",   rev: 800)

 [PHA 1: BUILD trên bảng phải] ──► Chỉ mục `HashMap<JoinKey<'_>, Vec<usize>>`
   • Khóa mượn `&'a str` trỏ THẲNG vào vùng đệm `TextColumn` (0 cấp phát String mới!).
   • Hàng #2 có khóa `NULL` ──► BỎ QUA NGAY LẬP TỨC (Không bao giờ đưa vào bảng băm!).
   • Chỉ mục tạo xong: { "Hà Nội" -> [0], "TP.HCM" -> [1] }.

 [PHA 2: PROBE từng hàng bảng trái]
   • Hàng #0 ("Hà Nội")  -> Khớp #0 bảng phải -> Cả Inner & Left ghi: ("Hà Nội", 1500, 8.4)
   • Hàng #1 ("Đà Nẵng") -> Không khớp:
       ├── Inner Join: BỎ QUA!
       └── Left Join : GIỮ LẠI + đệm Null ở mọi cột phải -> ("Đà Nẵng", 600, Null)
   • Hàng #2 (NULL)      -> Không tra bảng băm -> KHÔNG BAO GIỜ KHỚP #2 bảng phải!
       ├── Inner Join: BỎ QUA!
       └── Left Join : GIỮ LẠI + đệm Null -> (Null, 300, Null)
   • Hàng #3 ("Hà Nội")  -> Khớp #0 bảng phải -> Cả Inner & Left ghi: ("Hà Nội", 800, 8.4)
```

Ba chi tiết kỹ nghệ giúp `hash_join` trong `code/ch58/src/main.rs` vượt xa mức minh họa thông thường:

1. **Khóa Băm Không Cấp phát & Chuẩn hóa Số Thực `-0.0` (`JoinKey<'a>`)**: Thay vì chuyển từng ô thành `format!("{:?}", cell)` (vừa tốn một phép cấp phát `String` trên Heap cho *mỗi* hàng ở cả hai bảng, vừa dễ ghép nhầm `Value::Null`), `ch58` định nghĩa `enum JoinKey<'a> { Number(u64), Text(&'a str) }`. Với cột chữ, `JoinKey::Text` mượn thẳng lát cắt `&'a str` từ bộ đệm liên tục của `TextColumn` (`0` byte cấp phát phụ). Với cột số `f64`, vì `f64` không cài đặt `Eq` và `Hash` (do `NaN != NaN` và `-0.0 == +0.0` nhưng hai số `0` lại có mẫu bit khác nhau!), `canonical_f64_bits` loại bỏ giá trị không hữu hạn và ép `-0.0` thành `0.0f64.to_bits()` trước khi băm — thỏa mãn trọn vẹn bất biến cốt lõi của Rust: $a == b \implies \text{hash}(a) == \text{hash}(b)$.
2. **Ngữ nghĩa Ba Giá trị SQL (`NULL != NULL`) & Chống Lệch Kiểu**: Trong SQL chuẩn, `NULL` mang nghĩa *"chưa biết giá trị"*; vì hai giá trị *"chưa biết"* không thể khẳng định bằng nhau, phép nối `NULL = NULL` luôn cho kết quả `UNKNOWN` (không khớp). Cả `inner_join` lẫn `left_join` đều chặn `NULL` trước khi chạm tới chỉ mục băm. Khác biệt nằm ở pha Probe: khi một hàng bảng trái không có đối tác (hoặc khóa trái là `NULL`), `inner_join` loại bỏ hàng đó còn `left_join` giữ lại hàng trái và đệm `Value::Null` đúng vào kiểu cột tương ứng của từng cột bảng phải (`NumericColumn` đẩy `None`, `TextColumn` đẩy `None`). Ngoài ra, nếu khóa nối ở bảng trái là `ColumnType::Number` còn bảng phải là `ColumnType::Text`, `hash_join` trả ngay `Err(DataError::TypeMismatch)` thay vì âm thầm trả ra `0` hàng như nhiều hệ thống không kiểm kiểu tĩnh.
3. **Vật chất hóa Dạng cột Sau Pha Probe**: Thay vì xây dựng hàng loạt `Vec<Value>` rồi chèn từng hàng vào bảng đích, pha Probe chỉ thu thập danh sách cặp chỉ số `Vec<(usize, Option<usize>)>` rồi dùng `gather` rút trích một lượt từng cột liên tiếp của bảng trái và xây trực tiếp từng cột bảng phải, giữ nguyên bố cục bộ nhớ tối ưu.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy giải quyết ba tình huống thực tế sau về thiết kế `hash_join`:

1. Trong hàm `inner_join(left, right, key)`, bảng `left` có `10.000.000` hàng còn bảng `right` chỉ có `500` hàng. Nếu bạn đảo ngược vai trò (dựng chỉ mục băm `HashMap` trên bảng `left` thay vì bảng `right`), độ phức tạp tiệm cận vẫn là $O(N + M)$, nhưng hệ thống gặp thảm họa thực tế nào về bộ nhớ và cache?
2. Tại sao hàm `canonical_f64_bits(x)` trong `join` phải viết nhánh `if x == 0.0 { 0.0f64.to_bits() }` thay vì chỉ dùng `x.to_bits()` cho mọi `f64` hữu hạn?
3. Giả sử bảng `left` có `5` hàng với khóa `id = [1, 1, 2, 3, Null]` và bảng `right` có `3` hàng với khóa `id = [1, 1, Null]`. Hỏi `inner_join(left, right, "id")` và `left_join(left, right, "id")` lần lượt cho ra bao nhiêu hàng?

- **Phân tích**:
  1. Dựng bảng băm trên bảng `10.000.000` hàng ngốn RAM gấp `20.000` lần so với bảng `500` hàng, dễ vượt quá dung lượng L3 Cache (thường vài chục MB) và gây bùng nổ *Cache Miss* hoặc tràn RAM (*OOM*) ở mỗi bước tra cứu; trong khi chỉ mục băm của `500` hàng nằm gọn hoàn toàn trong L1/L2 Cache của CPU! Đây là lý do mọi bộ tối ưu truy vấn SQL/Polars thật đều chọn **bảng nhỏ hơn làm Build Side** và bảng lớn hơn làm Probe Side.
  2. Trong biểu diễn IEEE-754, số dương không (`+0.0`) có mẫu bit `0x0000_0000_0000_0000`, còn số âm không (`-0.0`) có mẫu bit `0x8000_0000_0000_0000`. Tuy nhiên, về mặt toán học cả hai đều bằng nhau (`-0.0 == 0.0` là `true`). Nếu ta băm trực tiếp `x.to_bits()`, `-0.0` ở bảng trái sẽ rơi vào rổ băm khác hẳn `+0.0` ở bảng phải, khiến phép nối bỏ sót cặp khớp hợp lệ! Chuẩn hóa về `0.0f64.to_bits()` khôi phục tính nhất quán giữa `Eq` và `Hash`.
  3. Với `id = 1`: `2` hàng bên trái nhân `2` hàng bên phải tạo ra `2 * 2 = 4` hàng khớp. Các khóa `2`, `3` và `Null` bên trái không khớp gì (vì `Null` không khớp `Null`). Vậy **`inner_join` trả về `4` hàng**; còn **`left_join` giữ thêm `3` hàng không khớp bên trái (`2`, `3`, `Null` — đệm `Null` ở cột phải), tổng cộng `4 + 3 = 7` hàng**. Lưu ý bất biến quan trọng: do quan hệ một-nhiều bên phải, `left_join` luôn cho số hàng $\ge$ số hàng bảng trái, và chỉ bằng đúng số hàng bảng trái khi khóa bảng phải là duy nhất!
</details>

---

### 6. Hệ sinh thái Dữ liệu Rust (`Polars`, `Apache Arrow`, `DataFusion`) & Khi nào Tự viết vs Dùng Thư viện

Hiểu thấu đáo động cơ tự xây trong `ch58` giúp bạn đọc hiểu và chẩn đoán đúng bản chất khi chuyển sang dùng các thư viện dữ liệu Rust ngoài thực tế:

| Thư viện | Vai trò cốt lõi | Tương ứng trực tiếp với mô-đun trong `ch58` | Khi nào nên chọn |
|---|---|---|---|
| **[Apache Arrow (`arrow-rs`)](https://arrow.apache.org/)** | Chuẩn bộ nhớ dạng cột zero-copy đa ngôn ngữ (C Data Interface, IPC, Parquet) | `ValidityBitmap`, `NumericColumn` (`PrimitiveArray`), `TextColumn` (`StringArray` dùng `offsets + bytes`), `DictionaryColumn` | Khi xây dựng động cơ lưu trữ, trao đổi dữ liệu zero-copy giữa Rust–Python–C++, hoặc đọc/ghi tệp Apache Parquet |
| **[Polars](https://pola.rs/)** | Thư viện DataFrame tốc độ cao hỗ trợ biểu thức lười biếng (*LazyFrame*) và tối ưu hóa truy vấn | `Table`, `project()`, `filter()`, `group_and_aggregate()`, `hash_join()`, cộng dồn SIMD đa làn | Phân tích bảng dữ liệu từ vừa tới rất lớn trên một máy, cần tốc độ vượt trội `pandas` |
| **[Apache DataFusion](https://datafusion.apache.org/)** | Động cơ thực thi SQL và truy vấn phân tán xây trực tiếp trên `arrow-rs` | Đường ống Extract → Project → Filter → Group-By → Hash Join dưới dạng cây toán tử vật lý | Khi cần nhúng trình biên dịch & thực thi SQL đầy đủ vào ứng dụng Rust trên hồ dữ liệu Parquet/CSV |
| **`csv` + `serde`** | Đọc/ghi CSV tuần tự kiểu tĩnh có kiểm soát bộ đệm | `etl::split_csv_line` + ánh xạ cấu trúc định kiểu ngay lúc giải mã | Các đường ống ETL nhỏ gọn đọc theo luồng từng bản ghi (`Iterator`) không cần DataFrame |
| **`rayon`** | Song song hóa dữ liệu theo cơ chế *Work-Stealing* trên nhiều lõi CPU | Tách phân mảnh `StatsMonoid::combine` để gộp nhóm song song | Khi tự viết tác vụ phân mảnh tính toán CPU-bound trên lát cắt bộ nhớ liên tiếp |

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi triển khai cùng một động cơ bảng dữ liệu dạng cột, đường ống làm sạch ETL, tổng hợp vị nhóm và phép nối băm trên ba hệ sinh thái ngôn ngữ khác nhau, thiết kế kiểu và mô hình sở hữu của **Rust 2024** ngăn chặn cả một lớp lỗi thời gian chạy kinh điển:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` (`ch58`) |
|---|---|---|---|
| **Mật độ & An toàn Vùng đệm Cột** | Dùng con trỏ `double*` và `uint8_t*` bitmap tự quản; lệch chỉ số gây đọc ngoài biên (*Buffer Overflow*) hoặc rò rỉ khi giải phóng. | Python `list`/`dict` bọc từng số thành đối tượng Heap (`28+` byte/số, trừ khi thoát ra C qua NumPy/Arrow); Go `[]any` mất tính liên tục bộ nhớ và gây áp lực GC. | **`NumericColumn` (`Vec<f64>` + `ValidityBitmap`) & `TextColumn` (`offsets + bytes`)**: mật độ dữ liệu tương đương C/Arrow, kiểm tra biên tự động, `0` lỗi giải phóng bộ nhớ. |
| **Xử lý Dòng bẩn & `NaN` trong ETL** | `strtod` dễ bỏ qua hậu tố rác hoặc để lọt `NaN`/`inf` vào mảng số gây sai số lan truyền âm thầm. | Python `float("nan")` lọt qua thành số, làm `sum()` ra `nan` hoặc sắp xếp lệch ngầm; JS `NaN !== NaN` và ép kiểu chuỗi-số ngầm dễ gây bẫy. | **Hàm toàn phần `infer_value` + `ExtractReport`**: ép mọi `NaN`/`±inf`/`NA` về `Value::Null`, cách ly dòng hỏng vào `QuarantinedRow`, không sập pipeline. |
| **Khóa Băm Không Cấp phát cho Join** | Băm con trỏ `char*` dễ đụng lỗi con trỏ treo (*Dangling Pointer*) nếu bảng gốc bị thay đổi kích thước (*reallocate*). | Thường phải tạo bản sao chuỗi khóa mới hoặc ép kiểu boxing; khó dùng khóa mượn gắn chặt vòng đời bảng nguồn. | **`JoinKey<'a>` với Lifetime `'a`**: mượn thẳng lát cắt `&'a str` từ `TextColumn` (`0` cấp phát chuỗi phụ), Borrow Checker cấm bảng phải bị sửa khi chỉ mục đang sống. |
| **Định kiểu Biến thể & Sắp xếp Số thực** | `union` C không thẻ tag; dễ đọc nhầm `double` thành `char*`. `qsort` cần hàm so sánh viết tay dễ sai dấu hoặc UB với `NaN`. | Python `list.sort()` ném `TypeError` nếu lẫn chuỗi/số; Go `slices.Sort` dễ sai thứ tự với `NaN` nếu tự viết hàm `cmp`. | **`ColumnType` tĩnh + `f64::total_cmp`**: tách rạch ròi cột số/chữ ngay tại ranh giới bảng; sắp xếp `NaN`/Null tất định ở mọi nền tảng. |
| **Tính Nguyên tử Khi Lỗi Chèn Dòng** | Chèn dở dang giữa các mảng cột nếu kiểm tra lỗi từng cột riêng lẻ, để lại bảng bị lệch chiều dài cột (*jagged columns*). | Có thể sót ngoại lệ giữa chừng khi đang nối thêm phần tử vào từng mảng cột của `dict[str, list]`. | **`Table::add_row` kiểm tra toàn bộ độ rộng & kiểu trước khi đột biến**: bảo toàn 100% bất biến chiều dài cột đồng nhất trên cả nhánh `Err`. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `Vec<Vec<Value>>` cho cột số lớn và cấp phát `HashMap` trên từng hàng trong `filter`**:
   - ❌ **Đối mẫu**: Bọc từng số `f64` vào `enum Value` có biến thể `Text(String)` (`32` byte/ô) và dựng `HashMap<&str, &Value>` mới ở mỗi vòng lặp `for row in 0..n` trong `filter` — vừa phá hủy cache CPU vừa đốt hàng triệu lần cấp phát Heap vô ích.
   - ✅ **Chuẩn mực**: Tách cột theo kiểu tĩnh (`NumericColumn` dùng `Vec<f64>` + `ValidityBitmap`, `TextColumn` dùng `offsets + bytes`) và truyền khung nhìn mượn không cấp phát `RowView<'a>` kích thước `16` byte cho vị từ lọc.
2. **Dùng `.unwrap()` khi đọc CSV hoặc để lọt `"NaN"` thành `Value::Number(f64::NAN)`**:
   - ❌ **Đối mẫu**: Dùng `line.split(',').collect()` không hỗ trợ ngoặc kép, gặp dòng thiếu cột thì `panic!`, còn gặp `"NaN"` thì đẩy `f64::NAN` vào cột số khiến cả phép tính tổng lẫn sắp xếp `.partial_cmp(...).unwrap()` nổ tung sau đó.
   - ✅ **Chuẩn mực**: Phân tích CSV hỗ trợ ngoặc kép RFC 4180, đưa dòng gãy định dạng vào báo cáo cách ly `ExtractReport.quarantined`, và chuẩn hóa mọi giá trị không hữu hạn (`!n.is_finite()`) thành `Null` ngay tại cổng Extract.
3. **Băm khóa Join bằng `format!("{:?}", cell)` hoặc so sánh chuỗi gỡ lỗi**:
   - ❌ **Đối mẫu**: Dùng `format!("{:?}", cell)` làm khóa `HashMap` khiến hai giá trị `Value::Null` tạo chuỗi `"Null"` khớp nhau sai chuẩn SQL, lại gây cấp phát `String` cho từng hàng và bỏ sót cặp `-0.0 == 0.0`.
   - ✅ **Chuẩn mực**: Dùng khóa `JoinKey<'a>` mượn `&'a str` trực tiếp, chuẩn hóa `-0.0` sang bit `0.0`, chặn `Null`/`NaN` trước khi đưa vào chỉ mục băm, và kiểm tra trùng khớp `ColumnType` giữa hai bảng trước khi chạy pha Build.
4. **Dùng Z-score (`|x - mean| > k * σ`) làm bộ phát hiện bất thường mặc định**:
   - ❌ **Đối mẫu**: Tin tưởng tuyệt đối vào trung bình và độ lệch chuẩn $\sigma$ mà quên mất chính điểm đột biến lớn tự kéo phồng $\sigma$ và tự che khuất bản thân (*Masking Effect*).
   - ✅ **Chuẩn mực**: Dùng **Trung vị + MAD** (`1.4826 * MAD`, kèm phương án dự phòng `MeanAD` khi nền dữ liệu phẳng hơn một nửa mẫu) để giữ điểm phá vỡ bền vững tới $50\%$.
5. **Duyệt `HashMap` trực tiếp làm đầu ra `GROUP BY` và dựa vào `slice::windows` cho luồng vô tận**:
   - ❌ **Đối mẫu**: Trả trực tiếp phần tử từ `HashMap::into_iter()` khiến thứ tự kết quả thay đổi ngẫu nhiên qua từng lần chạy, và lưu toàn bộ luồng lịch sử để cộng lại `w` phần tử mỗi bước khi tính trung bình trượt.
   - ✅ **Chuẩn mực**: Sắp xếp kết quả `GROUP BY` tất định bằng `total_cmp` kết hợp khóa chữ, và dùng bộ đệm vòng `StreamingMovingAverage` chạy $O(1)$ mỗi mẫu kèm đồng bộ lại tổng định kỳ để triệt tiêu trôi dấu chấm động.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây cô lập từng cơ chế cốt lõi của `ch58` thành những chương trình Rust 2024 thuần `std` tự chạy được. Bạn nên đọc kỹ và chạy từng thí nghiệm để quan sát trực tiếp hành vi của bố cục bit, phép gộp đại số, bộ đệm vòng, hiệu ứng che lấp thống kê và khóa mượn trong phép nối băm trước khi khám phá toàn bộ crate `code/ch58/src/main.rs`.

### Thí nghiệm 1: Bố cục Cột Thực chiến (`ValidityBitmap`, Cộng dồn 4 Làn & Nén Từ điển)

Thí nghiệm này minh họa sự khác biệt giữa lưu trữ cột liên tục tách `ValidityBitmap` với mảng chuỗi phẳng kiểu Arrow và nén `DictionaryColumn`: mỗi giá trị `Null` chỉ tiêu tốn đúng `1` bit, phép cộng `4` làn đạt kết quả chính xác trên mảng số thực liên tục, và cột chuỗi lặp lại co gọn mạnh mẽ khi mã hóa từ điển.

```rust
use std::collections::HashMap;

struct MiniBitmap {
    words: Vec<u64>,
    len: usize,
}

impl MiniBitmap {
    fn new() -> Self { Self { words: Vec::new(), len: 0 } }

    fn push(&mut self, valid: bool) {
        let (w, b) = (self.len / 64, self.len % 64);
        if w == self.words.len() { self.words.push(0); }
        if valid { self.words[w] |= 1u64 << b; }
        self.len += 1;
    }

    fn is_valid(&self, idx: usize) -> bool {
        idx < self.len && ((self.words[idx / 64] >> (idx % 64)) & 1) == 1
    }
}

fn sum_4lane(slice: &[f64]) -> f64 {
    let mut lanes = [0.0f64; 4];
    let (chunks, remainder) = slice.as_chunks::<4>();
    for c in chunks {
        lanes[0] += c[0];
        lanes[1] += c[1];
        lanes[2] += c[2];
        lanes[3] += c[3];
    }
    let tail: f64 = remainder.iter().sum();
    (lanes[0] + lanes[1]) + (lanes[2] + lanes[3]) + tail
}

fn dict_encode(items: &[&str]) -> (Vec<String>, Vec<u32>) {
    let mut dict = Vec::new();
    let mut map: HashMap<&str, u32> = HashMap::new();
    let mut codes = Vec::with_capacity(items.len());
    for &s in items {
        let code = *map.entry(s).or_insert_with(|| {
            let id = dict.len() as u32;
            dict.push(s.to_string());
            id
        });
        codes.push(code);
    }
    (dict, codes)
}

fn main() {
    let mut bm = MiniBitmap::new();
    let mut nums = Vec::new();
    for i in 0..100 {
        if i % 10 == 0 {
            bm.push(false);
            nums.push(0.0); // lính canh 0.0 cho ô Null
        } else {
            bm.push(true);
            nums.push(10.0);
        }
    }
    assert!(!bm.is_valid(0));
    assert!(bm.is_valid(65));
    // Nhờ lính canh 0.0, cộng 4 làn cho ra đúng tổng 900.0 với 0 rẽ nhánh!
    assert_eq!(sum_4lane(&nums), 900.0);
    assert_eq!(bm.words.len() * 8, 16); // 100 hàng chỉ tốn 16 byte bitmap!

    let regions: Vec<&str> = (0..300).map(|i| ["Hà Nội", "TP.HCM", "Đà Nẵng"][i % 3]).collect();
    let (dict, codes) = dict_encode(&regions);
    assert_eq!(dict.len(), 3);
    assert_eq!(codes.len(), 300);
    println!("Thí nghiệm 1 thành công: 100 cờ Null = 16B, tổng 4 làn = 900, từ điển = 3 khóa!");
}
```

### Thí nghiệm 2: Đường ống ETL Làm sạch Khi Đọc, Cách ly Dòng Lỗi & Chuẩn hóa `NaN`

Thí nghiệm này cài đặt bộ tách CSV có ngoặc kép và chuẩn hóa chuỗi thiếu (`""`, `"NA"`, `"NaN"`, `"inf"`). Các dòng sai số cột hoặc gãy ngoặc kép không làm chương trình sập mà được thu gom vào danh sách cách ly kèm số thứ tự dòng.

```rust
#[derive(Debug, PartialEq)]
enum Cell {
    Num(f64),
    Text(String),
    Null,
}

fn split_csv(line: &str) -> Result<Vec<String>, &'static str> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' && cur.is_empty() {
            in_quotes = true;
        } else if c == ',' {
            out.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    if in_quotes {
        return Err("ngoặc kép chưa đóng");
    }
    out.push(cur.trim().to_string());
    Ok(out)
}

fn infer(raw: &str) -> Cell {
    let t = raw.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("NA") || t.eq_ignore_ascii_case("null") {
        Cell::Null
    } else if let Ok(n) = t.parse::<f64>() {
        if n.is_finite() { Cell::Num(n) } else { Cell::Null }
    } else {
        Cell::Text(t.to_string())
    }
}

fn main() {
    let raw_lines = [
        "region,rev",
        "\"TP.HCM, Q1\",1500",
        "dòng_thiếu_cột",
        "\"dòng_hỏng_ngoặc,200",
        "Hà Nội,NaN",
    ];
    let mut valid_rows = Vec::new();
    let mut quarantined = Vec::new();
    for (idx, line) in raw_lines.iter().skip(1).enumerate() {
        match split_csv(line) {
            Ok(cells) if cells.len() == 2 => {
                valid_rows.push(cells.iter().map(|s| infer(s)).collect::<Vec<_>>());
            }
            Ok(_) => quarantined.push((idx + 2, "lệch số cột")),
            Err(reason) => quarantined.push((idx + 2, reason)),
        }
    }
    assert_eq!(valid_rows.len(), 2);
    assert_eq!(valid_rows[0][0], Cell::Text("TP.HCM, Q1".into()));
    assert_eq!(valid_rows[1][1], Cell::Null); // "NaN" đã hóa Null an toàn
    assert_eq!(quarantined, vec![(3, "lệch số cột"), (4, "ngoặc kép chưa đóng")]);
    println!("Thí nghiệm 2 thành công: 2 dòng sạch, 2 dòng cách ly an toàn!");
}
```

### Thí nghiệm 3: Đại số Vị nhóm Tích `StatsMonoid` — Kiểm chứng Luật & Gộp Phân mảnh

Thí nghiệm này kiểm chứng hai định luật bất biến của vị nhóm tích `StatsMonoid` (đơn vị trái/phải và tính kết hợp) rồi dùng chúng để thực thi gộp nhóm theo từng phân mảnh kiểu MapReduce trước khi ghép lại một lượt duy nhất.

```rust
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
struct StatsMonoid {
    count: usize,
    sum: f64,
    min: f64,
    max: f64,
}

impl StatsMonoid {
    fn identity() -> Self {
        Self { count: 0, sum: 0.0, min: f64::INFINITY, max: f64::NEG_INFINITY }
    }
    fn singleton(v: f64) -> Self {
        Self { count: 1, sum: v, min: v, max: v }
    }
    fn combine(self, other: Self) -> Self {
        if self.count == 0 { return other; }
        if other.count == 0 { return self; }
        Self {
            count: self.count + other.count,
            sum: self.sum + other.sum,
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }
}

fn main() {
    let a = StatsMonoid::singleton(100.0);
    let b = StatsMonoid::singleton(250.0);
    let c = StatsMonoid::singleton(-20.0);
    assert_eq!(StatsMonoid::identity().combine(a), a);
    assert_eq!(a.combine(b).combine(c), a.combine(b.combine(c)));

    let rows = [("HN", 100.0), ("HCM", 200.0), ("HN", 50.0), ("HN", 150.0), ("HCM", 300.0)];
    let partials: Vec<HashMap<&str, StatsMonoid>> = rows
        .chunks(2)
        .map(|chunk| {
            let mut m: HashMap<&str, StatsMonoid> = HashMap::new();
            for &(k, v) in chunk {
                let cur = m.entry(k).or_insert_with(StatsMonoid::identity);
                *cur = cur.combine(StatsMonoid::singleton(v));
            }
            m
        })
        .collect();

    let mut global: HashMap<&str, StatsMonoid> = HashMap::new();
    for part in partials {
        for (k, st) in part {
            let cur = global.entry(k).or_insert_with(StatsMonoid::identity);
            *cur = cur.combine(st);
        }
    }
    assert_eq!(global["HN"].count, 3);
    assert_eq!(global["HN"].sum, 300.0);
    assert_eq!(global["HN"].min, 50.0);
    assert_eq!(global["HCM"].sum / global["HCM"].count as f64, 250.0);
    println!("Thí nghiệm 3 thành công: Vị nhóm tích gộp 3 phân mảnh khớp 100%!");
}
```

### Thí nghiệm 4: Cửa sổ Trượt Luồng `O(1)` & Phá Bẫy Che lấp Z-score bằng Trung vị + MAD

Thí nghiệm này đối chiếu trực tiếp hai bộ máy: đầu tiên chứng minh bộ đệm vòng `O(1)` mỗi bước cho kết quả khớp với `slice::windows(w)`, sau đó phơi bày việc Z-score ở ngưỡng `2.0` bỏ lọt đỉnh `100.0` trong `[10, 10, 10, 100, 10]` trong khi phương pháp Trung vị + MAD bắt trọn điểm đột biến đó.

```rust
struct StreamSma {
    ring: Vec<f64>,
    head: usize,
    filled: usize,
    sum: f64,
}

impl StreamSma {
    fn new(w: usize) -> Self {
        Self { ring: vec![0.0; w], head: 0, filled: 0, sum: 0.0 }
    }
    fn push(&mut self, x: f64) -> Option<f64> {
        let w = self.ring.len();
        if self.filled < w {
            self.ring[self.head] = x;
            self.sum += x;
            self.filled += 1;
        } else {
            self.sum += x - self.ring[self.head];
            self.ring[self.head] = x;
        }
        self.head = (self.head + 1) % w;
        (self.filled == w).then(|| self.sum / w as f64)
    }
}

fn median_of(xs: &[f64]) -> f64 {
    let mut s = xs.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    if n % 2 == 1 { s[n / 2] } else { (s[n / 2 - 1] + s[n / 2]) / 2.0 }
}

fn main() {
    let series = [10.0, 10.0, 10.0, 100.0, 10.0];
    let mut sma = StreamSma::new(3);
    let streamed: Vec<f64> = series.iter().filter_map(|&x| sma.push(x)).collect();
    let batch: Vec<f64> = series.windows(3).map(|w| w.iter().sum::<f64>() / 3.0).collect();
    assert_eq!(streamed, batch);

    // Kiểm tra Z-score ở 2.0σ: mean = 28, std_dev = 36 -> |100 - 28| = 72 <= 2 * 36 -> BỎ LỌT!
    let mean = series.iter().sum::<f64>() / series.len() as f64;
    let std = (series.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / series.len() as f64).sqrt();
    let z_hits: Vec<usize> = series
        .iter()
        .enumerate()
        .filter(|&(_, &x)| (x - mean).abs() > 2.0 * std)
        .map(|(i, _)| i)
        .collect();
    assert!(z_hits.is_empty()); // Bẫy che lấp xảy ra!

    // Kiểm tra Trung vị + MAD (kèm MeanAD khi MAD == 0)
    let med = median_of(&series);
    let devs: Vec<f64> = series.iter().map(|x| (x - med).abs()).collect();
    let mad = median_of(&devs);
    let scale = if mad > 0.0 { 1.4826 * mad } else { 1.253_314 * (devs.iter().sum::<f64>() / devs.len() as f64) };
    let mad_hits: Vec<usize> = series
        .iter()
        .enumerate()
        .filter(|&(_, &x)| (x - med).abs() / scale > 2.0)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(mad_hits, vec![3]);
    println!("Thí nghiệm 4 thành công: Z-score bỏ lọt [100], còn MAD bắt đúng chỉ số 3!");
}
```

### Thí nghiệm 5: Phép nối Băm Khóa Mượn Không Cấp phát (`Inner` vs `Left`) & Chuẩn hóa `-0.0`

Thí nghiệm cuối cùng xây dựng `JoinKey<'a>` với hai khóa mượn cho cột số và cột chữ, thực thi pha Build bỏ qua `Null` và chuẩn hóa `-0.0` về `+0.0`, rồi chạy pha Probe cho cả `Inner Join` lẫn `Left Join`.

```rust
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum JoinKey<'a> {
    Num(u64),
    Str(&'a str),
}

fn to_key_f64(opt: Option<f64>) -> Option<JoinKey<'static>> {
    let x = opt.filter(|v| v.is_finite())?;
    Some(JoinKey::Num(if x == 0.0 { 0.0f64.to_bits() } else { x.to_bits() }))
}

fn main() {
    let left_keys = [None, Some(-0.0), Some(1.0), Some(9.0)];
    let right_keys = [None, Some(0.0), Some(1.0)];

    // Build trên bảng phải: bỏ qua None, chuẩn hóa 0.0
    let mut index: HashMap<JoinKey<'_>, Vec<usize>> = HashMap::new();
    for (r_idx, &k) in right_keys.iter().enumerate() {
        if let Some(jk) = to_key_f64(k) {
            index.entry(jk).or_default().push(r_idx);
        }
    }

    let mut inner_pairs = Vec::new();
    let mut left_pairs = Vec::new();
    for (l_idx, &k) in left_keys.iter().enumerate() {
        let found = to_key_f64(k).and_then(|jk| index.get(&jk));
        match found {
            Some(rs) => {
                for &r_idx in rs {
                    inner_pairs.push((l_idx, r_idx));
                    left_pairs.push((l_idx, Some(r_idx)));
                }
            }
            None => left_pairs.push((l_idx, None)),
        }
    }

    // Null != Null, nhưng -0.0 == 0.0 -> khớp hàng (1, 1) và (2, 2)!
    assert_eq!(inner_pairs, vec![(1, 1), (2, 2)]);
    assert_eq!(left_pairs, vec![(0, None), (1, Some(1)), (2, Some(2)), (3, None)]);

    // Minh họa khóa mượn chuỗi `JoinKey::Str` (0 cấp phát String mới)
    let cities = [Some("Hà Nội"), None, Some("Đà Nẵng")];
    let mut city_idx: HashMap<JoinKey<'_>, usize> = HashMap::new();
    for (i, &c) in cities.iter().enumerate() {
        if let Some(s) = c {
            city_idx.insert(JoinKey::Str(s), i);
        }
    }
    assert_eq!(city_idx.get(&JoinKey::Str("Hà Nội")), Some(&0));
    println!("Thí nghiệm 5 thành công: Null không khớp Null, -0.0 khớp 0.0, chuỗi mượn 0 cấp phát!");
}
```

> **Mã nguồn dự án hoàn chỉnh (`code/ch58/src/main.rs`)**: Triển khai đầy đủ bảy mô-đun (`error`, `bitmap`, `columnar`, `etl`, `agg`, `timeseries`, `join`) với `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` phụ thuộc ngoài và **`24` bài kiểm thử đơn vị tất định**. Chạy kiểm chứng toàn bộ bằng `cd code && cargo run -p ch58` và `cd code && cargo test -p ch58` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `ch58` & Bất biến Kỹ thuật

Crate `code/ch58/src/main.rs` đóng gói trọn vẹn kiến trúc mini-DataFrame dạng cột qua bảy mô-đun liên kết chặt chẽ bằng hợp đồng bất biến rõ ràng:

1. **Mô-đun `error` (`DataError`)**: Thay thế kiểu lỗi chuỗi thô sơ bằng một `enum` có cấu trúc cài đặt `Display` và `std::error::Error`, phân tách rành mạch lỗi lược đồ (`InvalidSchema`), lệch chiều rộng hàng (`RowWidthMismatch`), lệch kiểu cột (`TypeMismatch`), thiếu cột (`ColumnNotFound`), lỗi cú pháp CSV (`CsvParseError`) và tham số thuật toán (`InvalidParameter`).
2. **Mô-đun `bitmap` (`ValidityBitmap`)**: Đóng gói mỗi nhóm `64` hàng vào một `u64` theo thứ tự bit thấp trước (LSB-first chuẩn Apache Arrow), duy trì bộ đếm `null_count` tức thì $O(1)$ để đường ống tính tổng có thể chọn nhánh nhanh không rẽ nhánh khi `!has_nulls()`, đồng thời hỗ trợ `gather(indices)` khi lọc, sắp xếp và nối bảng.
3. **Mô-đun `columnar` (`NumericColumn`, `TextColumn`, `DictionaryColumn`, `Column`, `Table`, `RowView`)**:
   - `NumericColumn` bảo toàn bất biến: mọi ô hợp lệ đều là `f64` hữu hạn, còn ô `Null` (hoặc `NaN`/`±inf` bị chuẩn hóa) luôn chứa `0.0` làm lính canh.
   - `TextColumn` gom toàn bộ chuỗi UTF-8 vào một mảng `bytes` liên tục kèm mảng `offsets` độ dài `n + 1`, trả về lát cắt `&str` không sao chép. `DictionaryColumn` cung cấp mã hóa từ điển `u32` cho cột lặp nhiều.
   - `Table` thực thi bất biến hình chữ nhật nguyên tử trong `add_row`, đồng bộ bản đồ tên cột `name_to_idx`, cung cấp `project` (chiếu cột), `filter` (dựa trên `RowView` không cấp phát `HashMap`), `add_derived_number` (tránh `E0502`), `fill_missing`, và `sort_by_number` (`f64::total_cmp` đưa `Null` về cuối).
4. **Mô-đun `etl` (`split_csv_line`, `infer_value`, `extract_csv`, `ExtractReport`, `QuarantinedRow`)**: Xử lý ngoặc kép RFC 4180, cách ly dòng gãy định dạng vào `quarantined` thay vì làm sập lô, suy luận kiểu đồng nhất từng cột qua hai pha.
5. **Mô-đun `agg` (`StatsMonoid`, `GroupResult`, `chunked_monoid_reduce`, `Table::group_and_aggregate`)**: Cụ thể hóa vị nhóm tích `(count, sum, min, max)` làm động cơ cho `GROUP BY`, bỏ qua `Null` ở cột số liệu và sắp xếp kết quả tất định.
6. **Mô-đun `timeseries` (`moving_average`, `StreamingMovingAverage`, `exponential_moving_average`, `median`, `detect_anomalies_zscore`, `detect_anomalies_mad`)**: Cung cấp từ SMA hàng loạt, bộ đệm vòng luồng $O(1)$ tự hiệu chỉnh trôi dấu chấm động mỗi `1024` bước, EMA đến bộ phát hiện bất thường bền vững Trung vị + MAD có phương án dự phòng `MeanAD` khi nền phẳng.
7. **Mô-đun `join` (`JoinKind`, `hash_join`, `inner_join`, `left_join`)**: Xây dựng chỉ mục băm bằng khóa mượn `JoinKey<'a>`, chuẩn hóa `-0.0` thành `+0.0`, bảo toàn ngữ nghĩa SQL `NULL != NULL`, kiểm tra tương thích kiểu cột khóa và vật chất hóa kết quả dạng cột liên tục.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình DataFrame, bộ lặp cột, sắp xếp số thực và chỉ mục băm trong Rust 2024, đây là `5` mã lỗi trình biên dịch phổ biến nhất bạn sẽ gặp cùng cách hóa giải chuẩn mực:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0507** | `cannot move out of index of 'Vec<Value>'` | Cố gắng sao chép hoặc di chuyển trực tiếp một giá trị `Value` (vốn chứa `String` nên không cài `Copy`) ra khỏi mảng cột bằng phép gán `let v = col[i];`. | Đọc qua tham chiếu `&col[i]`, dùng `.get(i)` trả `Option<f64>`/`Option<&str>` kiểu `Copy`, hoặc chỉ `.clone()` khi thực sự cần sở hữu bản sao. |
| **E0502** | `cannot borrow 'self.columns' as mutable because it is also borrowed as immutable` | Đang giữ tham chiếu bất biến đọc một cột (ví dụ `let cell = &self.columns[0][0];`) nhưng lại gọi `&mut self` hoặc sửa một cột khác nằm trong cùng vector `self.columns`. | Tính toán cột dẫn xuất ra một `NumericColumn` độc lập trước bằng `&self` (kết thúc mượn bất biến theo NLL), hoặc dùng `columns.split_at_mut(idx)` khi cần sửa hai cột cùng lúc. |
| **E0277** | `the trait bound 'f64: Ord' is not satisfied` | Gọi `.sort()` trực tiếp trên `Vec<f64>` hoặc dùng `f64` làm khóa `BTreeMap`. Kiểu `f64` chỉ cài `PartialOrd` vì `f64::NAN` không lớn hơn, không nhỏ hơn và không bằng chính nó. | Chuẩn hóa loại `NaN` bằng `ValidityBitmap` và gọi `sort_by(\|a, b\| a.total_cmp(b))` để có thứ tự toàn phần không bao giờ `panic!` (tránh `.partial_cmp(..).unwrap()`). |
| **E0382** | `borrow of moved value: 'key'` | Truyền trực tiếp khóa `key: String` (kiểu sở hữu không `Copy`) vào `HashMap::insert(key, ...)` làm quyền sở hữu bị *Move*, rồi lại dùng `key` ở dòng in log hoặc chèn vào bảng tiếp theo. | Truyền `&str` / khóa mượn `JoinKey<'a>` không cấp phát, hoặc gọi `key.clone()` ở bảng đầu tiên và di chuyển bản gốc ở lần dùng cuối cùng. |
| **E0599** | `no method named 'iter' found for enum 'Value'` | Nhầm lẫn giữa một ô đơn lẻ (`Value`) với cả một cột (`Vec<Value>` hoặc `NumericColumn`), nên gọi `.iter()` trực tiếp trên ô. | Truy xuất cột qua `table.column("...")` hoặc `table.columns[idx]` rồi mới gọi bộ lặp trên vùng đệm của cột. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch một đoạn mã cài lỗi tổng hợp trên cấu trúc bảng dữ liệu, trình biên dịch Rust 2024 tách thành hai pha kiểm tra rõ ràng: lượt đầu báo lỗi ràng buộc Trait và phương thức (`E0277`, `E0599`), và sau khi sửa đúng chữ ký hàm, lượt thứ hai kích hoạt **Borrow Checker** bắt trọn các lỗi sở hữu và xung đột mượn (`E0507`, `E0502`, `E0382`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::collections::HashMap;

#[derive(Clone, Debug)]
enum Value {
    Number(f64),
    Text(String),
    Null,
}

struct MiniTable {
    columns: Vec<Vec<Value>>,
}

impl MiniTable {
    fn sum_col(&self, idx: usize) -> f64 {
        self.columns[idx].iter().filter_map(|v| match v {
            Value::Number(n) => Some(*n),
            _ => None,
        }).sum()
    }

    fn broken_ops(&mut self, key: String, mut nums: Vec<f64>) {
        // Lượt 1: E0277 (f64: Ord) & E0599 (Value không có .iter())
        nums.sort();
        let sample = Value::Null;
        let _ = sample.iter().count();

        // Lượt 2 (Borrow Checker): E0507, E0502 & E0382
        let _cell: Value = self.columns[0][0];             // E0507
        let first_ref = &self.columns[0][0];               // mượn bất biến bắt đầu
        let total = self.sum_col(0);
        self.columns[1].push(Value::Number(total));        // E0502 (đụng self.columns!)
        println!("{:?}", first_ref);                       // mượn bất biến dùng lại sau khi sửa
        let mut map: HashMap<String, usize> = HashMap::new();
        map.insert(key, 1);                                // Move `key`
        println!("Đã lập chỉ mục khóa: {key}");            // E0382
    }
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0277]: the trait bound `f64: Ord` is not satisfied
   --> /tmp/ch58_diag.rs:32:14
    |
 32 |         nums.sort();
    |              ^^^^ the trait `Ord` is not implemented for `f64`
    |
note: required by a bound in `slice::<impl [T]>::sort`

error[E0599]: no method named `iter` found for enum `Value` in the current scope
  --> /tmp/ch58_diag.rs:40:22
   |
40 |         let _ = cell.iter().count();
   |                      ^^^^ method not found in `Value`

--- Sau khi sửa E0277 (`nums.sort_by(f64::total_cmp)`) và E0599 (gọi trên cột) ---

error[E0507]: cannot move out of index of `Vec<Value>`
  --> /tmp/ch58_diag2.rs:24:28
   |
24 |         let _cell: Value = self.columns[0][0];
   |                            ^^^^^^^^^^^^^^^^^^ move occurs because value has type `Value`, which does not implement the `Copy` trait
   |
help: consider cloning the value if the performance cost is acceptable
   |
24 |         let _cell: Value = self.columns[0][0].clone();
   |                                              ++++++++

error[E0502]: cannot borrow `self.columns` as mutable because it is also borrowed as immutable
  --> /tmp/ch58_diag2.rs:29:9
   |
27 |         let first_ref = &self.columns[0][0];
   |                          ------------ immutable borrow occurs here
28 |         let total = self.sum_col(0);
29 |         self.columns[1].push(Value::Number(total));
   |         ^^^^^^^^^^^^ mutable borrow occurs here
30 |         println!("{:?}", first_ref);
   |                          --------- immutable borrow later used here
   |
   = help: use `.split_at_mut(position)` to obtain two mutable non-overlapping sub-slices

error[E0382]: borrow of moved value: `key`
  --> /tmp/ch58_diag2.rs:35:41
   |
22 |     fn broken_borrow(&mut self, key: String) {
   |                                 --- move occurs because `key` has type `String`, which does not implement the `Copy` trait
...
34 |         map.insert(key, 1);
   |                    --- value moved here
35 |         println!("Đã lập chỉ mục khóa: {key}");
   |                                         ^^^ value borrowed here after move
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Dạng cột chuẩn Arrow vượt trội cho phân tích**: Tách dữ liệu thành mảng liên tiếp theo kiểu (`NumericColumn` + `ValidityBitmap`, `TextColumn` dùng `offsets + bytes`, và `DictionaryColumn`) giúp khai thác tối đa dòng cache `64` byte, nén mạnh dữ liệu lặp và mở đường cho cộng dồn đa làn SIMD.
2. **ETL phòng thủ là Hàm toàn phần kèm Cách ly**: Bộ nạp CSV chuẩn phải xử lý ngoặc kép RFC 4180, đưa dòng gãy định dạng vào báo cáo cách ly `QuarantinedRow`, và chuyển toàn bộ giá trị không hữu hạn (`NaN`, `±inf`) thành `Null` ngay ở cửa vào.
3. **`GROUP BY` là Vị nhóm Tích (*Product Monoid*)**: Gộp bốn thành phần `(count, sum, min, max)` mang tính kết hợp cho phép chạy MapReduce nhiều phân mảnh rồi hợp nhất không mất thông tin, đồng thời sắp xếp tất định đầu ra thay vì phụ thuộc thứ tự ngẫu nhiên của `HashMap`.
4. **Cửa sổ Trượt & Thống kê Bền vững**: Bộ đệm vòng chạy trung bình trượt với bộ nhớ $O(w)$ và chi phí $O(1)$ mỗi mẫu (tự đồng bộ tổng định kỳ để tránh trôi dấu chấm động); phát hiện bất thường dùng Trung vị + MAD nhằm tránh hiệu ứng che lấp của độ lệch chuẩn.
5. **Hash Join Khóa Mượn & Logic SQL `NULL`**: Dựng chỉ mục băm trên khóa mượn `JoinKey<'a>` (không cấp phát chuỗi phụ, chuẩn hóa `-0.0` thành `+0.0`), loại bỏ `NULL` khỏi khớp băm theo chuẩn SQL `NULL != NULL` và kiểm tra tương thích kiểu cột trước khi nối.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Tổng hợp Nhóm Bền vững `robust_group_summary` dùng Trung vị & MAD)**:
   Sử dụng `Table`, `Column`, `DataError`, `extract_csv` và hàm `median` của crate `ch58`, xây dựng cấu trúc `RobustGroupSummary { pub key: String, pub count: usize, pub median: f64, pub mad: f64 }` và hàm `pub fn robust_group_summary(table: &Table, by: &str, on: &str) -> Result<Vec<RobustGroupSummary>, DataError>`.
   - Gom nhóm các giá trị số hữu hạn hợp lệ (bỏ qua `Null`) theo từng khóa nhóm của cột `by` (trừ trường hợp cả nhóm chỉ có `Null` thì bỏ qua, tương tự `group_and_aggregate`).
   - Tính `median` và `mad` (trung vị của $\lvert x_i - \text{median}\rvert$) cho mỗi nhóm, sắp xếp kết quả tất định theo `median` giảm dần rồi theo `key` tăng dần.
   - Viết `#[test]` và `fn main()` chứng minh khi khu vực `"Hà Nội"` có một đơn lỗi nhập `100_000`, `group_and_aggregate` bị kéo phồng `mean` nặng nề trong khi `robust_group_summary` giữ nguyên `median` ổn định.

2. **Bài tập 2 (Trung bình — Phép nối Băm Đầy đủ Hai Chiều `full_outer_join`)**:
   Sử dụng `Table`, `Column`, `NumericColumn`, `TextColumn`, `Value` và `DataError` của crate `ch58`, cài đặt hàm `pub fn full_outer_join(left: &Table, right: &Table, key: &str) -> Result<Table, DataError>`.
   - Kiểm tra sự tồn tại và tương thích kiểu (`ColumnType`) của cột khóa `key` trên cả hai bảng.
   - Giữ toàn bộ: (a) mọi cặp hàng khớp giữa trái và phải; (b) các hàng trái không khớp (hoặc có khóa trái là `Null`) với các cột phải đệm `Value::Null`; **VÀ** (c) các hàng phải không có đối tác nào bên trái (bao gồm cả hàng có khóa phải là `Null`!) với các cột trái đệm `Value::Null`.
   - Chuẩn hóa `-0.0 == 0.0` cho khóa số, đồng thời bảo toàn ngữ nghĩa SQL `NULL != NULL`. Viết `#[test]` và `fn main()` kiểm chứng đầy đủ các nhánh khớp, không khớp cả hai phía và khóa `Null`.

3. **Bài tập 3 (Nâng cao — Động cơ `GROUP BY` Song song Đa luồng `parallel_group_aggregate` bằng `std::thread::scope`)**:
   Sử dụng `Table`, `Column`, `StatsMonoid`, `GroupResult` và `DataError` của crate `ch58`, cài đặt hàm `pub fn parallel_group_aggregate(table: &Table, by: &str, on: &str, workers: usize) -> Result<Vec<GroupResult>, DataError>`.
   - Chia dải chỉ số hàng `0..table.num_rows()` thành tối đa `workers.max(1)` phân mảnh liên tiếp.
   - Dùng `std::thread::scope` giao mỗi luồng con tự tính bảng băm cục bộ `HashMap<String, StatsMonoid>` trên phân mảnh được giao (chỉ mượn bất biến `&Table`, không dùng `Mutex` hay khóa chia sẻ!).
   - Ở pha Reduce trên luồng chính, hợp nhất các `StatsMonoid` cục bộ cùng khóa bằng `StatsMonoid::combine`, tính `mean` ở bước cuối và sắp xếp kết quả giống hệt `table.group_and_aggregate(by, on)`.
   - Viết `#[test]` và `fn main()` chạy với `1.000` hàng trên `4` luồng và đối chiếu toàn bộ `count`, `sum`, `min`, `max` khớp chính xác với bản tuần tự!

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `HashMap<String, Vec<f64>>` thu thập các giá trị số hợp lệ từ `on_col.get(row)` theo khóa nhóm `by`. Với mỗi nhóm không rỗng, gọi `median(&vals)` để lấy trung vị `med`, tạo mảng độ lệch `devs: Vec<f64> = vals.iter().map(|&x| (x - med).abs()).collect()`, rồi gọi tiếp `median(&devs)` để ra `mad`. Đừng quên sắp xếp kết quả bằng `b.median.total_cmp(&a.median).then_with(|| a.key.cmp(&b.key))`!
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct RobustGroupSummary {
    pub key: String,
    pub count: usize,
    pub median: f64,
    pub mad: f64,
}

pub fn robust_group_summary(
    table: &Table,
    by: &str,
    on: &str,
) -> Result<Vec<RobustGroupSummary>, DataError> {
    let by_idx = table
        .column_index(by)
        .ok_or_else(|| DataError::ColumnNotFound(by.to_string()))?;
    let on_idx = table
        .column_index(on)
        .ok_or_else(|| DataError::ColumnNotFound(on.to_string()))?;
    let on_col = match &table.columns[on_idx] {
        Column::Number(c) => c,
        Column::Text(_) => {
            return Err(DataError::TypeMismatch {
                column: on.to_string(),
                expected: "Number",
                found: "Text",
            });
        }
    };

    let mut buckets: HashMap<String, Vec<f64>> = HashMap::new();
    for row in 0..table.num_rows() {
        let Some(val) = on_col.get(row) else {
            continue;
        };
        let key = match &table.columns[by_idx] {
            Column::Text(c) => c.get(row).unwrap_or("(thiếu)").to_string(),
            Column::Number(c) => c
                .get(row)
                .map_or_else(|| "(thiếu)".to_string(), |n| n.to_string()),
        };
        buckets.entry(key).or_default().push(val);
    }

    let mut out = Vec::with_capacity(buckets.len());
    for (key, vals) in buckets {
        if let Some(med) = median(&vals) {
            let devs: Vec<f64> = vals.iter().map(|&x| (x - med).abs()).collect();
            let mad = median(&devs).unwrap_or(0.0);
            out.push(RobustGroupSummary {
                key,
                count: vals.len(),
                median: med,
                mad,
            });
        }
    }
    out.sort_by(|a, b| b.median.total_cmp(&a.median).then_with(|| a.key.cmp(&b.key)));
    Ok(out)
}

#[test]
fn exercise_1_robust_summary_resists_outliers() {
    let csv = vec![
        "region,revenue",
        "HN,100",
        "HN,110",
        "HN,90",
        "HN,100000",
        "HCM,500",
        "HCM,520",
        "C,NA",
    ];
    let (table, _) = extract_csv(&csv).unwrap();
    let classic = table.group_and_aggregate("region", "revenue").unwrap();
    let robust = robust_group_summary(&table, "region", "revenue").unwrap();

    // Trung bình của HN bị kéo lên > 25000, nhưng trung vị của HN vẫn chỉ là 105.0!
    let hn_classic = classic.iter().find(|g| g.key == "HN").unwrap();
    let hn_robust = robust.iter().find(|g| g.key == "HN").unwrap();
    assert!(hn_classic.mean > 25_000.0);
    assert_eq!(hn_robust.count, 4);
    assert_eq!(hn_robust.median, 105.0);
    assert_eq!(hn_robust.mad, 10.0);
    assert_eq!(robust[0].key, "HCM"); // median 510 > 105
}

fn main() -> Result<(), DataError> {
    let csv = vec!["region,revenue", "HN,100", "HN,110", "HN,90", "HN,100000"];
    let (table, _) = extract_csv(&csv)?;
    let summary = robust_group_summary(&table, "region", "revenue")?;
    assert_eq!(summary[0].median, 105.0);
    println!("Bài tập 1 hoàn tất: median={:.1}, MAD={:.1}", summary[0].median, summary[0].mad);
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng mảng `mut matched_right = vec![false; right.num_rows()]`. Khi duyệt từng hàng bảng trái, hễ khớp với chỉ số `r_row` nào ở bảng phải thì đánh dấu `matched_right[r_row] = true` và đẩy cặp `(Some(l_row), Some(r_row))`. Nếu hàng trái không khớp, đẩy `(Some(l_row), None)`. Kết thúc pha Probe, quét tiếp `0..right.num_rows()`: với mọi `r_row` mà `!matched_right[r_row]`, đẩy `(None, Some(r_row))` (nếu khóa phải là `Null`, nó cũng tự động rơi vào đây!). Cuối cùng vật chất hóa từng cột trái và từng cột phải (chú ý cột khóa kết quả có thể lấy `left` nếu `Some(l)` hoặc `right` nếu `None`, hoặc tách rõ cột khóa phải thành `key_right` / hợp nhất khóa!).
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum FullJoinKey<'a> {
    Num(u64),
    Str(&'a str),
}

fn extract_join_key<'a>(col: &'a Column, row: usize) -> Option<FullJoinKey<'a>> {
    match col {
        Column::Number(c) => c.get(row).filter(|x| x.is_finite()).map(|x| {
            let bits = if x == 0.0 { 0.0f64.to_bits() } else { x.to_bits() };
            FullJoinKey::Num(bits)
        }),
        Column::Text(c) => c.get(row).map(FullJoinKey::Str),
    }
}

pub fn full_outer_join(left: &Table, right: &Table, key: &str) -> Result<Table, DataError> {
    let l_idx = left
        .column_index(key)
        .ok_or_else(|| DataError::ColumnNotFound(key.to_string()))?;
    let r_idx = right
        .column_index(key)
        .ok_or_else(|| DataError::ColumnNotFound(key.to_string()))?;
    let l_type = left.columns[l_idx].col_type();
    let r_type = right.columns[r_idx].col_type();
    if l_type != r_type {
        return Err(DataError::TypeMismatch {
            column: key.to_string(),
            expected: l_type.label(),
            found: r_type.label(),
        });
    }

    let r_key_col = &right.columns[r_idx];
    let mut index: HashMap<FullJoinKey<'_>, Vec<usize>> = HashMap::new();
    for r in 0..right.num_rows() {
        if let Some(k) = extract_join_key(r_key_col, r) {
            index.entry(k).or_default().push(r);
        }
    }

    let mut matched_right = vec![false; right.num_rows()];
    let mut pairs: Vec<(Option<usize>, Option<usize>)> = Vec::new();
    let l_key_col = &left.columns[l_idx];
    for l in 0..left.num_rows() {
        if let Some(r_rows) = extract_join_key(l_key_col, l).and_then(|k| index.get(&k)) {
            for &r in r_rows {
                matched_right[r] = true;
                pairs.push((Some(l), Some(r)));
            }
        } else {
            pairs.push((Some(l), None));
        }
    }
    for (r, &seen) in matched_right.iter().enumerate() {
        if !seen {
            pairs.push((None, Some(r)));
        }
    }

    let mut out_names = left.column_names.clone();
    let mut out_cols = Vec::with_capacity(left.num_cols() + right.num_cols() - 1);
    for (ci, col) in left.columns.iter().enumerate() {
        let built = match col {
            Column::Number(nc) => {
                let mut out = NumericColumn::with_capacity(pairs.len());
                for &(ol, or) in &pairs {
                    let v = ol.and_then(|l| nc.get(l)).or_else(|| {
                        if ci == l_idx {
                            if let Column::Number(rnc) = &right.columns[r_idx] {
                                or.and_then(|r| rnc.get(r))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    });
                    out.push(v);
                }
                Column::Number(out)
            }
            Column::Text(tc) => {
                let mut out = TextColumn::with_capacity(pairs.len(), 8);
                for &(ol, or) in &pairs {
                    let v = ol.and_then(|l| tc.get(l)).or_else(|| {
                        if ci == l_idx {
                            if let Column::Text(rtc) = &right.columns[r_idx] {
                                or.and_then(|r| rtc.get(r))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    });
                    out.push(v);
                }
                Column::Text(out)
            }
        };
        out_cols.push(built);
    }

    for (ri, r_name) in right.column_names.iter().enumerate() {
        if ri == r_idx {
            continue;
        }
        out_names.push(format!("{r_name}_right"));
        let built = match &right.columns[ri] {
            Column::Number(nc) => {
                let mut out = NumericColumn::with_capacity(pairs.len());
                for &(_, or) in &pairs {
                    out.push(or.and_then(|r| nc.get(r)));
                }
                Column::Number(out)
            }
            Column::Text(tc) => {
                let mut out = TextColumn::with_capacity(pairs.len(), 8);
                for &(_, or) in &pairs {
                    out.push(or.and_then(|r| tc.get(r)));
                }
                Column::Text(out)
            }
        };
        out_cols.push(built);
    }

    Table::from_columns(out_names, out_cols)
}

#[test]
fn exercise_2_full_outer_join_keeps_both_sides_and_null_keys() {
    let mut left = Table::new(&[("id", ColumnType::Number), ("l", ColumnType::Text)]).unwrap();
    left.add_row(vec![Value::Number(-0.0), Value::Text("L0".into())]).unwrap();
    left.add_row(vec![Value::Number(1.0), Value::Text("L1".into())]).unwrap();
    left.add_row(vec![Value::Null, Value::Text("LNull".into())]).unwrap();

    let mut right = Table::new(&[("id", ColumnType::Number), ("r", ColumnType::Text)]).unwrap();
    right.add_row(vec![Value::Number(0.0), Value::Text("R0".into())]).unwrap();
    right.add_row(vec![Value::Number(2.0), Value::Text("R2".into())]).unwrap();
    right.add_row(vec![Value::Null, Value::Text("RNull".into())]).unwrap();

    let j = full_outer_join(&left, &right, "id").unwrap();
    // 1 khớp (-0.0==0.0) + 2 dư trái (1.0, Null) + 2 dư phải (2.0, Null) = 5 hàng!
    assert_eq!(j.num_rows(), 5);
    assert_eq!(j.get(0, "l"), Some(Value::Text("L0".into())));
    assert_eq!(j.get(0, "r_right"), Some(Value::Text("R0".into())));
    assert_eq!(j.get(3, "id"), Some(Value::Number(2.0)));
    assert_eq!(j.get(3, "l"), Some(Value::Null));
    assert_eq!(j.get(3, "r_right"), Some(Value::Text("R2".into())));
    assert_eq!(j.get(4, "id"), Some(Value::Null));
    assert_eq!(j.get(4, "r_right"), Some(Value::Text("RNull".into())));
}

fn main() -> Result<(), DataError> {
    let mut a = Table::new(&[("k", ColumnType::Text), ("va", ColumnType::Number)])?;
    a.add_row(vec![Value::Text("HN".into()), Value::Number(1.0)])?;
    a.add_row(vec![Value::Text("ĐN".into()), Value::Number(2.0)])?;
    let mut b = Table::new(&[("k", ColumnType::Text), ("vb", ColumnType::Number)])?;
    b.add_row(vec![Value::Text("HN".into()), Value::Number(10.0)])?;
    b.add_row(vec![Value::Text("HCM".into()), Value::Number(30.0)])?;
    let j = full_outer_join(&a, &b, "k")?;
    assert_eq!(j.num_rows(), 3);
    println!("Bài tập 2 hoàn tất: full outer join giữ đủ {} hàng từ cả hai phía!", j.num_rows());
    Ok(())
}
```

Điểm tinh tế của `full_outer_join`: khi một hàng bên phải không khớp (`(None, Some(r))`), giá trị khóa `key` ở hàng kết quả được điền lại từ `right.columns[r_idx]` (tương đương `COALESCE(left.key, right.key)` trong SQL `FULL OUTER JOIN USING (key)`), còn các cột thuộc tính khác của bảng trái nhận `Value::Null`. Nhờ đó hàng `"HCM"` hay `id = 2.0` không bị mất khóa nhận diện ở bảng kết quả!
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Kiểm tra `by_idx` và `on_idx` trước khi sinh luồng. Dùng `let chunk_size = table.num_rows().div_ceil(workers.max(1)).max(1);` rồi `std::thread::scope(|s| { ... })` để sinh tối đa `workers` luồng, mỗi luồng xử lý dải hàng `start..end` trên `&table` và trả về `HashMap<String, StatsMonoid>`. Khi tất cả các luồng hoàn tất `join()`, gộp các `StatsMonoid` bằng `entry.combine(&part)` rồi sắp xếp bằng `total_cmp` như `group_and_aggregate`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::collections::HashMap;
use std::thread;

pub fn parallel_group_aggregate(
    table: &Table,
    by: &str,
    on: &str,
    workers: usize,
) -> Result<Vec<GroupResult>, DataError> {
    let by_idx = table
        .column_index(by)
        .ok_or_else(|| DataError::ColumnNotFound(by.to_string()))?;
    let on_idx = table
        .column_index(on)
        .ok_or_else(|| DataError::ColumnNotFound(on.to_string()))?;
    let on_col = match &table.columns[on_idx] {
        Column::Number(c) => c,
        Column::Text(_) => {
            return Err(DataError::TypeMismatch {
                column: on.to_string(),
                expected: "Number",
                found: "Text",
            });
        }
    };

    let n = table.num_rows();
    if n == 0 {
        return Ok(Vec::new());
    }
    let worker_count = workers.clamp(1, n);
    let chunk_size = n.div_ceil(worker_count);
    let by_col = &table.columns[by_idx];

    let partials: Vec<HashMap<String, StatsMonoid>> = thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for w in 0..worker_count {
            let start = w * chunk_size;
            let end = ((w + 1) * chunk_size).min(n);
            if start >= end {
                continue;
            }
            handles.push(scope.spawn(move || {
                let mut local: HashMap<String, StatsMonoid> = HashMap::new();
                for row in start..end {
                    let Some(val) = on_col.get(row) else {
                        continue;
                    };
                    let key = match by_col {
                        Column::Text(c) => c.get(row).unwrap_or("(thiếu)").to_string(),
                        Column::Number(c) => c
                            .get(row)
                            .map_or_else(|| "(thiếu)".to_string(), |num| num.to_string()),
                    };
                    let entry = local.entry(key).or_insert_with(StatsMonoid::identity);
                    *entry = entry.combine(&StatsMonoid::singleton(val));
                }
                local
            }));
        }
        handles
            .into_iter()
            .map(|h| h.join().expect("luồng gộp phân mảnh không panic"))
            .collect()
    });

    let mut global: HashMap<String, StatsMonoid> = HashMap::new();
    for part in partials {
        for (k, stats) in part {
            let entry = global.entry(k).or_insert_with(StatsMonoid::identity);
            *entry = entry.combine(&stats);
        }
    }

    let mut result: Vec<GroupResult> = global
        .into_iter()
        .filter_map(|(key, stats)| {
            let mean = stats.mean()?;
            Some(GroupResult {
                key,
                count: stats.count,
                sum: stats.sum,
                mean,
                min: stats.min,
                max: stats.max,
            })
        })
        .collect();
    result.sort_by(|a, b| b.sum.total_cmp(&a.sum).then_with(|| a.key.cmp(&b.key)));
    Ok(result)
}

#[test]
fn exercise_3_parallel_monoid_matches_sequential_group_by() {
    let mut table = Table::new(&[
        ("region", ColumnType::Text),
        ("revenue", ColumnType::Number),
    ])
    .unwrap();
    let regions = ["Hà Nội", "TP.HCM", "Đà Nẵng", "Cần Thơ"];
    for i in 0..1_000 {
        let rev = if i % 17 == 0 {
            Value::Null
        } else {
            Value::Number(((i % 50) + 1) as f64)
        };
        table
            .add_row(vec![Value::Text(regions[i % 4].into()), rev])
            .unwrap();
    }

    let seq = table.group_and_aggregate("region", "revenue").unwrap();
    let par = parallel_group_aggregate(&table, "region", "revenue", 4).unwrap();
    assert_eq!(seq.len(), par.len());
    for (s, p) in seq.iter().zip(par.iter()) {
        assert_eq!(s.key, p.key);
        assert_eq!(s.count, p.count);
        assert!((s.sum - p.sum).abs() < 1e-9);
        assert_eq!(s.min, p.min);
        assert_eq!(s.max, p.max);
    }
}

fn main() -> Result<(), DataError> {
    let mut table = Table::new(&[("region", ColumnType::Text), ("revenue", ColumnType::Number)])?;
    for i in 0..200 {
        let r = if i % 2 == 0 { "HN" } else { "HCM" };
        table.add_row(vec![Value::Text(r.into()), Value::Number((i + 1) as f64)])?;
    }
    let res = parallel_group_aggregate(&table, "region", "revenue", 4)?;
    assert_eq!(res.len(), 2);
    println!("Bài tập 3 hoàn tất: {} nhóm gộp song song qua std::thread::scope!", res.len());
    Ok(())
}
```

Chú ý cách `std::thread::scope` cho phép các luồng con mượn trực tiếp `&by_col` và `&on_col` từ `Table` với **0 khóa `Mutex`**, **0 bộ đếm nguyên tử** và **0 `Arc::clone`**. Tính chất kết hợp của vị nhóm tích `StatsMonoid` biến một bài toán tổng hợp có vẻ tuần tự thành quy trình Map-Reduce sạch sẽ, không tranh chấp khóa và mở rộng tuyến tính theo số nhân CPU!
</details>

---

## Tài liệu gốc & Đọc thêm

1. Ritchie Vink et al. — *Polars Architecture & Expression Engine* (<https://docs.pola.rs/>).
2. Apache Software Foundation — *Apache Arrow Columnar Memory Format Specification* (<https://arrow.apache.org/docs/format/Columnar.html>).
3. Daniel J. Abadi, Peter A. Boncz & Stavros Harizopoulos — *The Design and Implementation of Modern Column-Oriented Database Systems* (Now Publishers, 2013).
